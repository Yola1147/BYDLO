//! Only explicit user actions. No state writer lock during HTTP.
use super::{MAX_PROFILES, ProfileError, Profiles, Source, additions};
use crate::{
    IMPORT_BYTES,
    import::{Parsed, parse_text},
    network::{Client, Purpose, Transport, Trigger},
    storage::{Loaded, Store, StoreError, writer_lock},
    vault::Vault,
};
use bydlo_core::{config_import::Warning, profile::Secret};
use bydlo_platform::{KeyStore, OsKeyring};
use std::{collections::HashSet, sync::Arc};
use zeroize::Zeroizing;

#[allow(missing_debug_implementations)]
pub enum Change {
    Add(String, Secret<Zeroizing<String>>),
    Refresh(usize),
    Remove(usize),
}

impl Change {
    pub fn add(name: &str, address: &str) -> Self {
        Self::Add(
            name.trim().into(),
            Secret::new(Zeroizing::new(address.trim().into())),
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid subscription or download failed")]
    Invalid,
    #[error(transparent)]
    Storage(#[from] ProfileError),
}

impl Profiles {
    pub fn change_subscription<T: Transport>(
        &self,
        store: &Store,
        client: Option<&mut Client<T>>,
        change: Change,
    ) -> Result<(Self, usize), Error> {
        self.change_with(store, OsKeyring, client, change)
    }

    fn change_with<T: Transport>(
        &self,
        store: &Store,
        keys: impl KeyStore,
        client: Option<&mut Client<T>>,
        change: Change,
    ) -> Result<(Self, usize), Error> {
        let Loaded::Current(snapshot) = store.load().map_err(ProfileError::from)? else {
            return Err(ProfileError::Recovery.into());
        };
        #[cfg(target_os = "linux")]
        let keys = super::key_file::select(store, keys, snapshot.settings.linux_key_file);
        let vault = Vault::new(store, keys);
        let remove = matches!(change, Change::Remove(_));
        let (name, old, address) = match change {
            Change::Add(name, address) => {
                if name.is_empty()
                    || name.chars().count() > 80
                    || name.chars().any(char::is_control)
                    || name.contains("://")
                    || self.subscription_names().any(|n| n == name)
                    || address.expose().len() > 8192
                {
                    return Err(Error::Invalid);
                }
                (name, Vec::new(), Some(address))
            }
            Change::Refresh(i) | Change::Remove(i) => {
                let source = self.1.get(i).ok_or(ProfileError::Changed)?;
                let id = source.members.first().ok_or(ProfileError::Changed)?;
                if !snapshot.profiles.iter().any(|p| p.id == *id) {
                    return Err(ProfileError::Changed.into());
                }
                let address = if remove {
                    None
                } else {
                    Some(vault.feed_address(id).map_err(ProfileError::from)?)
                };
                (source.name.clone(), source.members.clone(), address)
            }
        };
        let batch = if let Some(url) = &address {
            if !url
                .expose()
                .get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
                || url.expose().chars().any(char::is_whitespace)
            {
                return Err(Error::Invalid);
            }
            let bytes = client
                .ok_or(Error::Invalid)?
                .request(
                    Trigger::User(Purpose::Subscription),
                    &snapshot.settings,
                    url.expose(),
                    IMPORT_BYTES,
                )
                .map_err(|_| Error::Invalid)?;
            if bytes.expose().len() > IMPORT_BYTES {
                return Err(Error::Invalid);
            }
            let text = std::str::from_utf8(bytes.expose()).map_err(|_| Error::Invalid)?;
            let Ok(Parsed::Ready(data)) = parse_text(text, None) else {
                return Err(Error::Invalid);
            };
            if data.profiles.is_empty()
                || !data.skipped.is_empty()
                || data
                    .clash_warnings
                    .iter()
                    .any(|w| matches!(w, Warning::Skipped(_)))
            {
                return Err(Error::Invalid);
            }
            additions(std::iter::empty(), data)?
        } else {
            Vec::new()
        };

        let _guard = writer_lock(store.directory())
            .map_err(StoreError::Io)
            .map_err(ProfileError::from)?;
        let Loaded::Current(mut state) = store.load_locked().map_err(ProfileError::from)? else {
            return Err(ProfileError::Recovery.into());
        };
        let mut feeds = Vec::new();
        let items = vault
            .unlock_all(&state.profiles, &mut feeds)
            .map_err(ProfileError::from)?;
        if state.profiles != snapshot.profiles || feeds != self.1 || !items.iter().eq(self.items())
        {
            return Err(ProfileError::Changed.into());
        }
        let mut live: HashSet<_> = state.profiles.iter().map(|p| p.id.clone()).collect();
        let obsolete: HashSet<_> = old.into_iter().collect();
        feeds.retain(|source| source.name != name);
        let mut updated: Vec<_> = state
            .profiles
            .iter()
            .zip(&self.0)
            .filter(|(p, _)| !obsolete.contains(&p.id))
            .map(|(_, item)| item.clone())
            .collect();
        state.profiles.retain(|p| !obsolete.contains(&p.id));
        let index = updated.len();
        if index + batch.len() > MAX_PROFILES {
            return Err(ProfileError::Limit.into());
        }
        if let Some(url) = address {
            let saved = vault.append_batch(&batch, Some((&name, url.expose())));
            #[cfg(target_os = "linux")]
            if matches!(saved, Err(crate::vault::VaultError::Keyring))
                && !state.settings.linux_key_file
                && snapshot.profiles.is_empty()
                && super::key_file::can_initialize(store)
            {
                return Err(ProfileError::OfferKeyFile.into());
            }
            let saved = saved.map_err(ProfileError::from)?;
            feeds.push(Source {
                name,
                members: saved.iter().map(|p| p.id.clone()).collect(),
            });
            live.extend(saved.iter().map(|p| p.id.clone()));
            state.profiles.extend(saved);
            updated.extend(batch.into_iter().map(Arc::new));
        }
        store.save_locked(&state).map_err(ProfileError::from)?;
        // The commit succeeded. Retry optional cleanup on the next change.
        let _ = vault.compact_feeds(&live);
        Ok((Self(updated, feeds), if remove { 0 } else { index }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{import::parse_subscription, network::RequestError};
    use bydlo_platform::KeyringUnavailable;
    use std::{cell::RefCell, fs};

    #[derive(Default)]
    struct Keys(RefCell<Option<Vec<u8>>>);
    impl KeyStore for &Keys {
        fn load(&self) -> Result<Option<Vec<u8>>, KeyringUnavailable> {
            Ok(self.0.borrow().clone())
        }
        fn save(&self, key: &[u8]) -> Result<(), KeyringUnavailable> {
            self.0.replace(Some(key.to_vec()));
            Ok(())
        }
    }

    const TOKEN: &str = "private-feed-token";
    const URL: &str = "https://example.org/list?key=private-feed-token";
    const MANUAL: &str = "socks://example.org:1080#Manual";
    const NEW: &str = "socks://example.net:1080#New";

    struct Fake(Option<&'static str>);
    impl Transport for Fake {
        fn get(&mut self, url: &url::Url, limit: usize) -> Result<Vec<u8>, RequestError> {
            assert_eq!(limit, IMPORT_BYTES);
            assert_eq!(url.as_str(), URL);
            self.0
                .map(|s| s.as_bytes().to_vec())
                .ok_or(RequestError::Failed)
        }
    }

    #[test]
    fn deleting_one_member_keeps_the_rest_refreshable() {
        use crate::profiles::ProfileEdit;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().into());
        let keys = Keys::default();
        let mut client = Client::new(Fake(Some(
            "socks://example.org:1080#One\nsocks://example.net:1080#Two",
        )));
        let (original, _) = Profiles::default()
            .change_with(&store, &keys, Some(&mut client), Change::add("A", URL))
            .unwrap();
        let remaining = original
            .edit_with(Some(&store), &keys, 0, ProfileEdit::Delete, None)
            .unwrap()
            .profiles;
        let loaded = Profiles::load_with(&store, &keys).unwrap();
        assert!(loaded.items().eq(remaining.items()));
        assert_eq!(loaded.labels().len(), 1);
        assert_eq!(loaded.subscription_names().next(), Some("A"));
        let mut refresh = Client::new(Fake(Some(NEW)));
        let (updated, _) = remaining
            .change_with(&store, &keys, Some(&mut refresh), Change::Refresh(0))
            .unwrap();
        updated
            .edit_with(Some(&store), &keys, 0, ProfileEdit::Delete, None)
            .unwrap();
        let empty = Profiles::load_with(&store, &keys).unwrap();
        assert_eq!(empty.subscription_names().next(), None);
        assert_eq!(empty.labels().len(), 0);
    }

    #[test]
    fn revisions_are_isolated_and_survive_restart_and_backup_restore() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().into());
        let keys = Keys::default();
        let (manual, _) = Profiles::default()
            .import_with(&store, &keys, parse_subscription(MANUAL).unwrap(), None)
            .unwrap();
        let mut client = Client::new(Fake(Some(MANUAL)));
        let (first, _) = manual
            .change_with(&store, &keys, Some(&mut client), Change::add("A", URL))
            .unwrap();
        first
            .change_with(&store, &keys, Some(&mut client), Change::add("B", URL))
            .unwrap();
        let loaded = Profiles::load_with(&store, &keys).unwrap();
        assert_eq!(loaded.subscription_names().collect::<Vec<_>>(), ["A", "B"]);
        let mut refresh = Client::new(Fake(Some(NEW)));
        let (updated, index) = loaded
            .change_with(&store, &keys, Some(&mut refresh), Change::Refresh(0))
            .unwrap();
        assert_eq!(index, 2);
        assert_eq!(
            updated.labels().map(|(n, _)| n).collect::<Vec<_>>(),
            ["Manual", "Manual", "New"]
        );
        let (remaining, _) = updated
            .change_with(&store, &keys, None::<&mut Client<Fake>>, Change::Remove(1))
            .unwrap();
        assert_eq!(remaining.subscription_names().collect::<Vec<_>>(), ["B"]);
        assert_eq!(remaining.labels().len(), 2);
        let journal = refresh.journal();
        assert_eq!(journal.len(), 1);
        assert_eq!(journal[0].purpose, Purpose::Subscription);
        assert_eq!(journal[0].host, "example.org");
        assert!(!format!("{journal:?}").contains(TOKEN));
        for file in ["state.json", "state.bak", "secrets.bin"] {
            assert!(
                !String::from_utf8_lossy(&fs::read(dir.path().join(file)).unwrap()).contains(TOKEN)
            );
        }
        fs::write(dir.path().join("state.json"), b"broken").unwrap();
        store.restore_backup().unwrap();
        let restored = Profiles::load_with(&store, &keys).unwrap();
        assert!(restored.items().eq(updated.items()));
        assert_eq!(
            restored.subscription_names().collect::<Vec<_>>(),
            ["B", "A"]
        );
    }

    #[test]
    fn failed_refresh_preserves_both_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().into());
        let keys = Keys::default();
        let mut client = Client::new(Fake(Some(MANUAL)));
        for url in [
            "http://example.org/list",
            "https://user:private-feed-token@example.org/",
        ] {
            let result = Profiles::default().change_with(
                &store,
                &keys,
                Some(&mut client),
                Change::add("A", url),
            );
            assert!(matches!(result, Err(Error::Invalid)));
        }
        assert!(client.journal().is_empty());
        let (saved, _) = Profiles::default()
            .change_with(&store, &keys, Some(&mut client), Change::add("A", URL))
            .unwrap();
        let files =
            || ["state.json", "secrets.bin"].map(|file| fs::read(dir.path().join(file)).unwrap());
        let before = files();
        for body in [
            None,
            Some(""),
            Some("invalid"),
            Some("socks://example.net:1080\ninvalid"),
        ] {
            let result = saved.change_with(
                &store,
                &keys,
                Some(&mut Client::new(Fake(body))),
                Change::Refresh(0),
            );
            let Err(error) = result else {
                panic!("unexpected replacement");
            };
            assert!(!format!("{error} {error:?}").contains(TOKEN));
            assert_eq!(files(), before);
        }
    }
}
