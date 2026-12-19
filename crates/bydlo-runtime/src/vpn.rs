//! The VPN connection on Android (ADR-0012, ADR-0016). One value lives as long as the process,
//! so the connection survives the window. The window asks for a connection, `TunnelService`
//! brings the interface and this module runs the engine.
//!
//! The configuration stays in Rust: the service receives only [`generate::ANDROID_VPN`].
use crate::{
    engines::{
        self, State,
        library::{LibraryEngine, LibraryKind, Native},
    },
    safety::{GuardedAction, SafetyPolicy},
};
use bydlo_core::{
    engine::Engine,
    generate::{self, Mode, Routing},
    profile::{ImportedProfile, Protocol, Secret},
};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};
use thiserror::Error;
use tokio::sync::broadcast::error::RecvError;

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum Error {
    #[error(transparent)]
    Engine(#[from] engines::Error),
    #[error("the user did not allow the VPN connection")]
    Permission,
    #[error("Android did not create the VPN interface")]
    Interface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Connecting,
    Connected { since: Instant },
    Stopping,
    Failed(Error),
}

struct Shared {
    status: Status,
    /// The configuration of a connection that waits for the interface.
    config: Option<Secret<String>>,
}

/// Lock order: `engine`, then `shared`. The window reads only `shared`, so a starting or
/// stopping engine never blocks it.
struct Tunnel<N> {
    policy: SafetyPolicy,
    engine: Mutex<LibraryEngine<N>>,
    shared: Mutex<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<N: Native> Tunnel<N> {
    fn new(policy: SafetyPolicy, engine: LibraryEngine<N>) -> Self {
        Self {
            policy,
            engine: Mutex::new(engine),
            shared: Mutex::new(Shared {
                status: Status::Idle,
                config: None,
            }),
        }
    }

    fn status(&self) -> Status {
        lock(&self.shared).status
    }

    fn prepare(&self, profile: &ImportedProfile, routing: Routing<'_>) -> Result<(), Error> {
        let config = self.config(profile, routing);
        let mut shared = lock(&self.shared);
        if !matches!(shared.status, Status::Idle | Status::Failed(_)) {
            return Err(engines::Error::Busy.into());
        }
        match config {
            Ok(config) => {
                shared.config = Some(config);
                shared.status = Status::Connecting;
                Ok(())
            }
            Err(error) => {
                shared.status = Status::Failed(error.into());
                Err(error.into())
            }
        }
    }

    fn config(
        &self,
        profile: &ImportedProfile,
        routing: Routing<'_>,
    ) -> Result<Secret<String>, engines::Error> {
        self.policy.ensure_allowed(GuardedAction::StartEngine)?;
        self.policy
            .ensure_allowed(GuardedAction::PrivilegedOperation)?;
        if profile.profile.protocol == Protocol::OpenVpn {
            return Ok(generate::android_openvpn(profile, routing)?);
        }
        let input = generate::generate(Engine::SingBox, profile, Mode::Tun, routing)?;
        Ok(generate::android_tun(input.expose())?)
    }

    /// Interface settings, only while a connection waits for them.
    fn begin(&self) -> Option<&'static str> {
        let allowed = self
            .policy
            .ensure_allowed(GuardedAction::PrivilegedOperation)
            .is_ok();
        (allowed && lock(&self.shared).config.is_some()).then_some(generate::ANDROID_VPN)
    }

    /// Starts the engine on the interface. Blocks until it is ready or has failed.
    fn run(&self, tun: i32) -> bool {
        let mut engine = lock(&self.engine);
        let Some(config) = lock(&self.shared).config.take() else {
            return false;
        };
        let result = engine.start(LibraryKind::SingBox, &config, Some(tun));
        let mut shared = lock(&self.shared);
        // After a cancellation `end` waits for the engine and stops it.
        if shared.status == Status::Connecting {
            shared.status = match result {
                Ok(()) => Status::Connected {
                    since: Instant::now(),
                },
                Err(error) => Status::Failed(error.into()),
            };
        }
        result.is_ok()
    }

    /// Blocks until the engine no longer runs.
    fn watch(&self) {
        // Subscribe before the first look at the state, so no stop is missed.
        let (mut logs, state) = {
            let engine = lock(&self.engine);
            (engine.logs(), engine.state())
        };
        while *state.borrow() == State::Running {
            if logs.blocking_recv() == Err(RecvError::Closed) {
                break;
            }
        }
        let state = *state.borrow();
        let mut shared = lock(&self.shared);
        if let (Status::Connected { .. }, State::Failed(error)) = (shared.status, state) {
            shared.status = Status::Failed(error.into());
        }
    }

    /// Shows the disconnection at once; [`Self::end`] then does it.
    fn cancel(&self) -> bool {
        let mut shared = lock(&self.shared);
        let active = matches!(shared.status, Status::Connecting | Status::Connected { .. });
        if active {
            shared.config = None;
            shared.status = Status::Stopping;
        }
        active
    }

    /// Ends the connection. Blocks until the engine has stopped. Without a connection it
    /// changes nothing.
    fn end(&self, error: Option<Error>) {
        self.cancel();
        let mut engine = lock(&self.engine);
        if self.status() != Status::Stopping {
            return;
        }
        let stopped = engine.stop().err().map(Error::Engine);
        lock(&self.shared).status = error.or(stopped).map_or(Status::Idle, Status::Failed);
    }
}

#[cfg(target_os = "android")]
pub(crate) use process::profile_removed;
#[cfg(target_os = "android")]
pub use process::{active, begin, connect, disconnect, end, run, status, watch};

#[cfg(target_os = "android")]
mod process {
    use super::*;
    use crate::profiles::Profiles;
    use bydlo_platform::android::{engines::EngineLibrary, request_vpn};
    use std::sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering::Relaxed},
    };

    static SELECTED: AtomicUsize = AtomicUsize::new(0);

    fn tunnel() -> &'static Tunnel<&'static EngineLibrary> {
        static TUNNEL: OnceLock<Tunnel<&'static EngineLibrary>> = OnceLock::new();
        TUNNEL.get_or_init(|| {
            let policy = SafetyPolicy::from_process();
            Tunnel::new(policy, LibraryEngine::new(policy))
        })
    }

    pub fn status() -> Status {
        tunnel().status()
    }

    /// Prepares the connection and asks the activity to start the service. The result appears
    /// in [`status`].
    pub fn connect(profiles: &Profiles, index: usize, routing: Routing<'_>) {
        let Some(profile) = profiles.items().nth(index) else {
            return;
        };
        if tunnel().prepare(profile, routing).is_ok() {
            SELECTED.store(index, Relaxed);
            if request_vpn().is_err() {
                tunnel().end(Some(Error::Interface));
            }
        }
    }

    pub(crate) fn profile_removed(index: usize) {
        let _ = SELECTED.fetch_update(Relaxed, Relaxed, |selected| {
            (selected > index).then(|| selected - 1)
        });
    }

    /// The profile of the current connection, for a window that opens later.
    pub fn active() -> Option<usize> {
        (!matches!(status(), Status::Idle | Status::Failed(_))).then(|| SELECTED.load(Relaxed))
    }

    /// Stops without blocking. The service sees that the engine has stopped and ends itself.
    pub fn disconnect() {
        if tunnel().cancel() {
            let spawned = std::thread::Builder::new()
                .name("bydlo-disconnect".into())
                .spawn(|| end(None));
            if spawned.is_err() {
                end(None);
            }
        }
    }

    /// For the service, see `Native.kt`.
    pub fn begin() -> Option<&'static str> {
        tunnel().begin()
    }
    pub fn run(tun: i32) -> bool {
        tunnel().run(tun)
    }
    pub fn watch() {
        tunnel().watch();
    }
    pub fn end(error: Option<Error>) {
        tunnel().end(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::library::Sink;
    use std::{
        ffi::OsString,
        sync::{
            Arc,
            atomic::{AtomicI32, AtomicU32, Ordering::SeqCst},
        },
        time::Duration,
    };

    /// The library of one test. `load` is a plain function, so it finds the fake here.
    #[derive(Default)]
    struct Library {
        code: AtomicI32,
        starts: AtomicU32,
        sink: Mutex<Option<Sink>>,
    }
    impl Native for Arc<Library> {
        fn start(&self, engine: i32, config: &str, tun: i32, sink: Sink) -> Option<i32> {
            assert_eq!((engine, tun), (LibraryKind::SingBox as i32, 7));
            assert!(config.contains("example.org"));
            self.starts.fetch_add(1, SeqCst);
            *lock(&self.sink) = Some(sink);
            Some(self.code.load(SeqCst))
        }
        fn stop(&self) -> i32 {
            0
        }
    }

    thread_local! {
        static LIBRARY: Arc<Library> = Arc::default();
    }
    fn load() -> Option<Arc<Library>> {
        Some(LIBRARY.with(Arc::clone))
    }
    /// A policy without the lock is safe here: the fake library starts nothing.
    fn tunnel(variable: &'static str) -> Tunnel<Arc<Library>> {
        let policy = SafetyPolicy::from_sources(
            |name| (name == variable).then(|| OsString::from("1")),
            std::iter::empty::<OsString>(),
        );
        Tunnel::new(policy, LibraryEngine::with_loader(policy, load))
    }
    fn prepare(tunnel: &Tunnel<Arc<Library>>, link: &str) -> Result<(), Error> {
        let profile = bydlo_core::import::parse_link(link).unwrap();
        tunnel.prepare(&profile, Routing::EXCEPT_RUSSIAN)
    }
    const LINK: &str = "https://user:fake-secret@example.org:443";

    #[test]
    fn safety_lock_and_mock_mode_refuse_before_the_service_starts() {
        for variable in [crate::safety::SAFE_DEV_VAR, crate::safety::MOCK_VAR] {
            let tunnel = tunnel(variable);
            let error = prepare(&tunnel, LINK).unwrap_err();
            assert!(matches!(error, Error::Engine(engines::Error::Safety(_))));
            assert_eq!(tunnel.status(), Status::Failed(error));
            assert_eq!(tunnel.begin(), None);
            assert!(!tunnel.run(7));
        }
        assert_eq!(LIBRARY.with(|l| l.starts.load(SeqCst)), 0);
    }

    #[test]
    fn openvpn_runs_in_sing_box() {
        let text = "client\ndev tun\nremote vpn.example.org 1194\n\
                    <ca>\n-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----\n</ca>\n\
                    <auth-user-pass>\nuser\nfake-secret\n</auth-user-pass>\n";
        let config = bydlo_core::openvpn::parse(text).unwrap();
        let profile = config.into_profile(None).unwrap();
        let tunnel = tunnel("");
        tunnel.prepare(&profile, Routing::All).unwrap();
        assert!(tunnel.run(7));
        assert!(matches!(tunnel.status(), Status::Connected { .. }));
        tunnel.end(None);
    }

    #[test]
    fn connects_once_and_ends() {
        let tunnel = tunnel("");
        assert_eq!(tunnel.begin(), None);
        assert!(!tunnel.run(7));
        prepare(&tunnel, LINK).unwrap();
        assert_eq!(tunnel.status(), Status::Connecting);
        let busy = Err(Error::Engine(engines::Error::Busy));
        assert_eq!(prepare(&tunnel, LINK), busy);
        assert_eq!(tunnel.begin(), Some(generate::ANDROID_VPN));
        assert!(tunnel.run(7));
        assert!(matches!(tunnel.status(), Status::Connected { .. }));
        assert_eq!(tunnel.begin(), None);
        assert_eq!(prepare(&tunnel, LINK), busy);
        tunnel.end(None);
        assert_eq!(tunnel.status(), Status::Idle);
        // A late report changes nothing.
        tunnel.end(Some(Error::Interface));
        assert_eq!(tunnel.status(), Status::Idle);
    }

    #[test]
    fn refusals_and_failed_starts_are_shown() {
        let tunnel = tunnel("");
        for error in [Error::Permission, Error::Interface] {
            prepare(&tunnel, LINK).unwrap();
            tunnel.end(Some(error));
            assert_eq!(tunnel.status(), Status::Failed(error));
            assert_eq!(tunnel.begin(), None);
        }
        LIBRARY.with(|l| l.code.store(3, SeqCst));
        prepare(&tunnel, LINK).unwrap();
        assert!(!tunnel.run(7));
        let failed = Status::Failed(engines::Error::Process.into());
        assert_eq!(tunnel.status(), failed);
    }

    #[test]
    fn cancellation_before_the_interface_starts_nothing() {
        let tunnel = tunnel("");
        prepare(&tunnel, LINK).unwrap();
        assert!(tunnel.cancel());
        assert_eq!(tunnel.status(), Status::Stopping);
        assert!(!tunnel.run(7));
        tunnel.end(None);
        assert_eq!(tunnel.status(), Status::Idle);
        assert!(!tunnel.cancel());
        assert_eq!(LIBRARY.with(|l| l.starts.load(SeqCst)), 0);
    }

    #[test]
    fn watch_returns_after_a_stop_and_reports_a_crash() {
        let tunnel = tunnel("");
        let library = LIBRARY.with(Arc::clone);
        for crash in [true, false] {
            prepare(&tunnel, LINK).unwrap();
            assert!(tunnel.run(7));
            std::thread::scope(|scope| {
                let watcher = scope.spawn(|| tunnel.watch());
                std::thread::sleep(Duration::from_millis(50));
                assert!(!watcher.is_finished());
                if crash {
                    lock(&library.sink).as_ref().unwrap()("stopped");
                } else {
                    tunnel.end(None);
                }
                watcher.join().unwrap();
            });
            let expected = if crash {
                Status::Failed(engines::Error::Exited.into())
            } else {
                Status::Idle
            };
            assert_eq!(tunnel.status(), expected);
        }
    }
}
