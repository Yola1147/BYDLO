//! Desktop lifecycle. The installation lock spans key selection through listener shutdown.
use super::{Config, Error, Secret, TgWsProxy, Zeroizing};
use crate::{
    network::RequestLog,
    safety::{GuardedAction, SafetyPolicy},
    storage::{Loaded, Settings, Store, exclusive_lock, writer_lock},
    vault::Vault,
};
use bydlo_platform::{KeyStore, OsKeyring};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::{sync::oneshot, task::JoinHandle};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ToolError {
    #[error("invalid port")]
    InvalidPort,
    #[error("port in use")]
    InUse,
    #[error("cannot access Telegram settings or vault")]
    Storage,
    #[error("Telegram proxy unavailable")]
    Unavailable,
    #[error("Telegram listener stopped")]
    Stopped,
}

pub fn configured_port(settings: &Settings) -> u16 {
    settings
        .telegram_port
        .unwrap_or_else(|| Config::default().port)
}

fn parse_port(value: &str) -> Result<u16, ToolError> {
    let port = value.parse::<u16>().map_err(|_| ToolError::InvalidPort)?;
    if port == 0 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ToolError::InvalidPort);
    }
    Config {
        port,
        ..Config::default()
    }
    .validate()
    .map_err(|_| ToolError::InvalidPort)?;
    Ok(port)
}

fn installation(store: &Store) -> Result<std::fs::File, ToolError> {
    exclusive_lock(store.directory(), "telegram.lock").map_err(|_| ToolError::Unavailable)
}

pub fn save_port(store: &Store, value: &str) -> Result<u16, ToolError> {
    let port = parse_port(value)?;
    let _installation = installation(store)?;
    let _writer = writer_lock(store.directory()).map_err(|_| ToolError::Storage)?;
    let Loaded::Current(mut state) = store.load_locked().map_err(|_| ToolError::Storage)? else {
        return Err(ToolError::Storage);
    };
    if configured_port(&state.settings) != port {
        state.settings.telegram_port = Some(port);
        store.save_locked(&state).map_err(|_| ToolError::Storage)?;
    }
    Ok(port)
}

fn key(
    store: &Store,
    keys: impl KeyStore,
    rotate: bool,
) -> Result<Secret<Zeroizing<[u8; 16]>>, ToolError> {
    let _writer = writer_lock(store.directory()).map_err(|_| ToolError::Storage)?;
    let Loaded::Current(state) = store.load_locked().map_err(|_| ToolError::Storage)? else {
        return Err(ToolError::Storage);
    };
    #[cfg(target_os = "linux")]
    let keys = crate::profiles::key_file::select(store, keys, state.settings.linux_key_file);
    Vault::new(store, keys)
        .telegram_locked(rotate, !state.profiles.is_empty())
        .map_err(|_| ToolError::Storage)
}

fn allowed(policy: SafetyPolicy) -> Result<(), ToolError> {
    policy
        .with_process()
        .ensure_allowed(GuardedAction::StartEngine)
        .map_err(|_| ToolError::Unavailable)
}

pub fn regenerate(store: &Store, policy: SafetyPolicy) -> Result<(), ToolError> {
    allowed(policy)?;
    let _installation = installation(store)?;
    key(store, OsKeyring, true).map(|_| ())
}

#[allow(missing_debug_implementations)] // Contains the Telegram URI.
pub struct Telegram {
    stop: oneshot::Sender<()>,
    task: JoinHandle<super::Result<()>>,
    link: Secret<Zeroizing<String>>,
    client_error: Arc<AtomicBool>,
}

impl Telegram {
    pub async fn start(
        store: Arc<Store>,
        policy: SafetyPolicy,
        port: String,
        log: RequestLog,
    ) -> Result<Self, ToolError> {
        allowed(policy)?;
        let port = parse_port(&port)?;
        let (lock, secret) = tokio::task::spawn_blocking(move || {
            let lock = installation(&store)?;
            let secret = key(&store, OsKeyring, false)?;
            Ok::<_, ToolError>((lock, secret))
        })
        .await
        .map_err(|_| ToolError::Storage)??;
        let proxy = TgWsProxy::bind(&policy, port, secret)
            .await
            .map_err(start_error)?;
        let link = proxy.link().map_err(start_error)?;
        let (stop, rx) = oneshot::channel();
        let client_error = Arc::new(AtomicBool::new(false));
        let failed = client_error.clone();
        let task = tokio::spawn(async move {
            let _lock = lock;
            proxy
                .serve(
                    async {
                        let _ = rx.await;
                    },
                    move |host| log.telegram(host),
                    move |_| failed.store(true, Ordering::Relaxed),
                )
                .await
        });
        Ok(Self {
            stop,
            task,
            link,
            client_error,
        })
    }

    pub fn link(&self) -> Option<&str> {
        (!self.finished()).then(|| self.link.expose().as_str())
    }

    pub fn finished(&self) -> bool {
        self.task.is_finished()
    }

    pub fn client_failed(&self) -> bool {
        self.client_error.load(Ordering::Relaxed)
    }

    pub async fn finish(self, requested: bool) -> Result<(), ToolError> {
        if requested {
            let _ = self.stop.send(());
        }
        match self.task.await {
            Ok(Ok(())) if requested => Ok(()),
            _ => Err(ToolError::Stopped),
        }
    }
}

fn start_error(error: Error) -> ToolError {
    match error {
        Error::InUse => ToolError::InUse,
        _ => ToolError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tg_ws::{bind_error, telegram_link};
    use bydlo_platform::KeyringUnavailable;
    use std::{cell::Cell, fs};

    // Fail on a selected keyring access, including the second load inside write_locked.
    #[derive(Default)]
    struct Keys(Cell<usize>);
    impl KeyStore for &Keys {
        fn load(&self) -> Result<Option<Vec<u8>>, KeyringUnavailable> {
            let remaining = self.0.get();
            self.0.set(remaining.saturating_sub(1));
            if remaining == 1 {
                Err(KeyringUnavailable)
            } else {
                Ok(Some(vec![7; 32]))
            }
        }
        fn save(&self, _: &[u8]) -> Result<(), KeyringUnavailable> {
            Err(KeyringUnavailable)
        }
    }

    fn link(store: &Store, keys: &Keys) -> Secret<Zeroizing<String>> {
        let secret = key(store, keys, false).unwrap();
        telegram_link(
            &Config::default(),
            configured_port(&store.settings().unwrap()),
            secret.expose(),
        )
    }

    #[test]
    fn stable_link_across_reloads_and_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Store::at(dir.path().into());
        let keys = Keys::default();
        let old = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!old.contains("telegram_port"));
        assert_eq!(
            configured_port(&serde_json::from_str(&old).unwrap()),
            Config::default().port
        );
        save_port(&open(), "23456").unwrap();
        let first = link(&open(), &keys);
        let path = dir.path().join("secrets.bin");
        let before = fs::read(&path).unwrap();
        open().save_desktop(Settings::default()).unwrap();
        assert_eq!(open().settings().unwrap().telegram_port, Some(23456));
        assert!(first.expose().contains("port=23456&"));
        assert!(first.expose() == link(&open(), &keys).expose());
        assert!(before == fs::read(&path).unwrap());

        let secret = first.expose().split_once("secret=dd").unwrap().1;
        let public = fs::read_to_string(dir.path().join("state.json")).unwrap();
        let log = RequestLog::default();
        log.telegram(first.expose());
        for text in [
            public,
            format!("{log:?} {:?} {}", ToolError::Storage, Error::Socket),
        ] {
            assert!(!text.contains(secret) && !text.contains("tg://"));
        }
        let rotated = key(&open(), &keys, true).unwrap();
        let next = telegram_link(&Config::default(), 23456, rotated.expose());
        assert!(first.expose() != next.expose());
        assert!(next.expose() == link(&open(), &keys).expose());
    }

    #[test]
    fn vault_read_and_write_failures_preserve_key() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().into());
        let keys = Keys::default();
        let first = link(&store, &keys);
        let path = dir.path().join("secrets.bin");
        let before = fs::read(&path).unwrap();
        for (nth, rotate) in [(1, false), (1, true), (2, true)] {
            keys.0.set(nth);
            assert!(matches!(
                key(&store, &keys, rotate),
                Err(ToolError::Storage)
            ));
            assert!(before == fs::read(&path).unwrap());
            assert!(first.expose() == link(&store, &keys).expose());
        }
    }

    #[test]
    fn invalid_or_busy_ports_never_fall_back() {
        for value in ["", "0", "1023", "-1", "+1234", "65536", "abc"] {
            assert_eq!(parse_port(value), Err(ToolError::InvalidPort));
        }
        assert_eq!(parse_port("65535"), Ok(65535));
        assert_eq!(
            start_error(bind_error(std::io::ErrorKind::AddrInUse.into())),
            ToolError::InUse
        );
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().into());
        let _running = installation(&store).unwrap();
        assert!(installation(&store).is_err());
        assert_eq!(save_port(&store, "23456"), Err(ToolError::Unavailable));
    }

    fn fake(crash: bool) -> Telegram {
        let (stop, rx) = oneshot::channel();
        Telegram {
            stop,
            task: tokio::spawn(async move {
                if crash {
                    return Err(Error::Socket);
                }
                let _ = rx.await;
                Ok(())
            }),
            link: Secret::new(Zeroizing::new(String::from("fake"))),
            client_error: Arc::new(AtomicBool::new(true)),
        }
    }

    #[tokio::test]
    async fn failure_invalidates_link_and_restart_can_stop_cleanly() {
        let mut slot = Some(fake(true));
        while !slot.as_ref().unwrap().finished() {
            tokio::task::yield_now().await;
        }
        let failed = slot.take_if(|t| t.finished()).unwrap();
        assert!(failed.link().is_none());
        assert_eq!(failed.finish(false).await, Err(ToolError::Stopped));
        assert!(slot.is_none());
        let restarted = fake(false);
        assert!(restarted.client_failed() && restarted.link().is_some());
        assert_eq!(restarted.finish(true).await, Ok(()));
    }
}
