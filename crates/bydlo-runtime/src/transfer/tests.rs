use super::*;
use crate::{
    profiles::ProfileEdit,
    storage::Loaded,
    vault::{Vault, VaultError},
};
use bydlo_core::import::parse_subscription;
use bydlo_platform::KeyringUnavailable;
use std::cell::RefCell;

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

const PASSWORD: &str = "transfer-password-1";
const SECRET: &str = "private-password";

fn password(text: &str) -> Secret<String> {
    Secret::new(text.into())
}

fn device(links: &str) -> (tempfile::TempDir, Store, Keys, Profiles) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().into());
    let keys = Keys::default();
    let empty = Profiles::load_with(&store, &keys).unwrap();
    let profiles = if links.is_empty() {
        empty
    } else {
        empty
            .import_with(&store, &keys, parse_subscription(links).unwrap(), None)
            .unwrap()
            .0
    };
    (dir, store, keys, profiles)
}

#[test]
fn edit_roundtrip_preserves_active_profile_and_exports_new_name() {
    let (dir, store, keys, original) = device(
        "socks://alice:private-password@example.org:1080#Home\nsocks://example.net:1080#Work",
    );
    let Loaded::Current(state) = store.load().unwrap() else {
        panic!()
    };
    let vault = Vault::new(&store, &keys);
    let encrypted = std::fs::read(dir.path().join("secrets.bin")).unwrap();
    let edit = |index, action| original.edit_with(Some(&store), &keys, index, action, Some(1));
    assert!(matches!(
        edit(1, ProfileEdit::Delete),
        Err(ProfileError::Active)
    ));
    for name in ["  ", "two\nlines", &"a".repeat(81)] {
        assert!(matches!(
            edit(0, ProfileEdit::Rename(name.into())),
            Err(ProfileError::InvalidName)
        ));
    }
    let renamed = edit(1, ProfileEdit::Rename("  Офис  ".into()))
        .unwrap()
        .profiles;
    assert_eq!(
        std::fs::read(dir.path().join("secrets.bin")).unwrap(),
        encrypted
    );
    assert!(matches!(
        edit(0, ProfileEdit::Delete),
        Err(ProfileError::Changed)
    ));
    let edited = renamed
        .edit_with(Some(&store), &keys, 0, ProfileEdit::Delete, Some(1))
        .unwrap();
    assert!(!edited.cleanup_pending);
    let loaded = Profiles::load_with(&store, &keys).unwrap();
    assert!(loaded.items().eq(edited.profiles.items()));
    assert_eq!(loaded.labels().len(), 1);
    assert!(matches!(
        vault.unlock_profile(&state.profiles[0]),
        Err(VaultError::Invalid)
    ));
    assert!(vault.unlock_profile(&state.profiles[1]).is_ok());
    let file = dir.path().join("renamed.bydlo");
    export_with(&store, &keys, &file, &password(PASSWORD), false).unwrap();
    let contents = open(&file, &password(PASSWORD)).unwrap();
    assert_eq!(contents.profiles.len(), 1);
    assert_eq!(contents.profiles[0].profile.name.as_deref(), Some("Офис"));
}

#[test]
fn interrupted_delete_follows_the_committed_state_and_repairs_backup() {
    let (dir, store, keys, _) = device("socks://alice:private-password@example.org:1080#Home");
    let Loaded::Current(mut state) = store.load().unwrap() else {
        panic!()
    };
    let removed = state.profiles.remove(0);
    let pending = dir.path().join("profile-delete.pending");
    let vault = Vault::new(&store, &keys);
    // Crash before the public commit: the credential must still work.
    std::fs::write(&pending, &removed.id).unwrap();
    assert_eq!(
        Profiles::load_with(&store, &keys).unwrap().labels().len(),
        1
    );
    assert!(vault.unlock_profile(&removed).is_ok());
    assert!(!pending.exists());

    // Crash after the public commit, before either backup or vault cleanup.
    std::fs::write(&pending, &removed.id).unwrap();
    store.save(&state).unwrap();
    assert!(vault.unlock_profile(&removed).is_ok());
    assert_eq!(
        Profiles::load_with(&store, &keys).unwrap().labels().len(),
        0
    );
    assert!(matches!(
        vault.unlock_profile(&removed),
        Err(VaultError::Invalid)
    ));
    assert!(!pending.exists());
    std::fs::write(dir.path().join("state.json"), b"broken").unwrap();
    store.restore_backup().unwrap();
    assert_eq!(
        Profiles::load_with(&store, &keys).unwrap().labels().len(),
        0
    );
}

#[test]
fn export_then_import_adds_profiles_once_on_another_device() {
    let (dir, store, keys, _) = device(&format!(
        "socks://alice:{SECRET}@example.org:1080#Home\ntrojan://{SECRET}@example.net:443#Work"
    ));
    let file = dir.path().join("all.bydlo");
    assert_eq!(
        export_with(&store, &keys, &file, &password(PASSWORD), true).unwrap(),
        2
    );
    let bytes = std::fs::read(&file).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains(SECRET) && !text.contains(PASSWORD) && !text.contains("alice"));

    // The second device already has one identical profile and one of its own.
    let (_other, store2, keys2, current) = device(&format!(
        "trojan://{SECRET}@example.net:443#Work\nsocks://example.com:1080#Mine"
    ));
    let contents = open(&file, &password(PASSWORD)).unwrap();
    let preview = contents.preview();
    assert_eq!(preview.profiles.len(), 2);
    assert!(preview.appearance);
    assert!(!format!("{preview:?}").contains(SECRET));
    let applied = apply_with(&store2, &keys2, &current, contents, None).unwrap();
    assert_eq!((applied.first, applied.added), (2, 1));
    let labels: Vec<_> = applied.profiles.labels().map(|(name, _)| name).collect();
    assert_eq!(labels, ["Work", "Mine", "Home"]);
    // Importing the same file again changes nothing.
    let again = open(&file, &password(PASSWORD)).unwrap();
    let applied = apply_with(&store2, &keys2, &applied.profiles, again, None).unwrap();
    assert_eq!(applied.added, 0);
    assert_eq!(
        Profiles::load_with(&store2, &keys2)
            .unwrap()
            .labels()
            .count(),
        3
    );
}

#[test]
fn wrong_password_or_damage_changes_nothing() {
    let (dir, store, keys, _) = device("socks://example.org:1080#Home");
    let file = dir.path().join("all.bydlo");
    export_with(&store, &keys, &file, &password(PASSWORD), false).unwrap();
    let error = open(&file, &password("wrong password")).err().unwrap();
    assert!(matches!(error, Error::Format(FormatError::Password)));
    assert!(!error.to_string().contains(PASSWORD));
    let mut bytes = std::fs::read(&file).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&file, &bytes).unwrap();
    assert!(open(&file, &password(PASSWORD)).is_err());
    assert!(matches!(
        open(&dir.path().join("missing.bydlo"), &password(PASSWORD)),
        Err(Error::File)
    ));
}

#[test]
fn unreadable_secrets_abort_the_export_and_keep_the_old_file() {
    let (dir, store, keys, _) = device("socks://example.org:1080#Home");
    let file = dir.path().join("all.bydlo");
    std::fs::write(&file, b"previous export").unwrap();
    let key = keys.0.take();
    assert!(matches!(
        export_with(&store, &keys, &file, &password(PASSWORD), false),
        Err(Error::Profiles(_))
    ));
    keys.0.replace(key);
    assert!(matches!(
        export_with(&store, &keys, &file, &password("short"), false),
        Err(Error::Format(FormatError::WeakPassword))
    ));
    assert_eq!(std::fs::read(&file).unwrap(), b"previous export");
}

#[test]
fn appearance_round_trips_into_settings() {
    let settings = Settings {
        theme: Theme::Dark,
        accent: Accent::JADE,
        tinted: true,
        ..Settings::default()
    };
    let mut target = Settings::default();
    apply_appearance(&mut target, &appearance(&settings));
    assert_eq!(
        (target.theme, target.accent, target.tinted),
        (Theme::Dark, Accent::JADE, true)
    );
}
