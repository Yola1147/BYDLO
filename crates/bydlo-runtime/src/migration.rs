//! One-time copy of BYDLO 0.4 profiles into 0.9 (#575). 0.4 files and vault entries are
//! only read. A marker in the 0.9 data directory stops later runs, so profiles the user
//! deletes in 0.9 do not come back.
use crate::{
    storage::{Language, Loaded, Store, StoreError, atomic, writer_lock},
    vault::{Vault, VaultError},
};
use bydlo_core::legacy04::{self, DocumentError, SkipReason};
use bydlo_platform::{
    KeyStore,
    legacy04::{LegacySecretError, LegacySecrets},
};
use std::{fs, io, path::Path};
use thiserror::Error;

const MARKER: &str = "migrated-0.4";

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("no BYDLO 0.4 data found")]
    NoLegacyData,
    #[error("0.4 data was already migrated")]
    AlreadyDone,
    #[error("0.4 profiles come from a newer version")]
    NewerVersion,
    #[error("0.4 profiles file is damaged")]
    Damaged,
    #[error("0.9 data needs recovery first")]
    StateRecovered,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("cannot read 0.4 data")]
    Io,
}

/// Why one profile stayed behind.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NotMigrated {
    #[error(transparent)]
    Profile(#[from] SkipReason),
    #[error("system vault is locked or unavailable; unlock it and retry")]
    VaultLocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The 0.4 profile name; it was public data in 0.4 as well.
    pub name: String,
    pub reason: NotMigrated,
}

/// What the user sees after the migration.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub migrated: usize,
    pub already_present: usize,
    pub skipped: Vec<Skipped>,
    pub damaged_profiles: usize,
    /// The migration does not recreate subscriptions or chains. It copies their profiles
    /// as standalone profiles.
    pub subscriptions: usize,
    pub chains: usize,
    pub language: Option<String>,
}

impl Report {
    /// A locked vault can be retried; the marker is written only when it is not needed.
    pub fn retry_possible(&self) -> bool {
        self.skipped
            .iter()
            .any(|s| s.reason == NotMigrated::VaultLocked)
    }
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, MigrationError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(MigrationError::Io),
    }
}

/// Whether the one-time migration may still run.
pub fn pending(store: &Store, legacy: &Path) -> bool {
    !store.directory().join(MARKER).exists() && legacy.join("profiles.json").exists()
}

/// Inspect the default installation without accessing either keyring.
pub fn local(confirm: bool) -> Result<Option<Report>, MigrationError> {
    let store = Store::local()?;
    let dir = bydlo_platform::legacy04::data_directory().ok_or(MigrationError::NoLegacyData)?;
    if !pending(&store, &dir) {
        return Err(if store.directory().join(MARKER).exists() {
            MigrationError::AlreadyDone
        } else {
            MigrationError::NoLegacyData
        });
    }
    if !confirm {
        return Ok(None);
    }
    let secrets = bydlo_platform::legacy04::secrets(dir.clone());
    migrate(&store, bydlo_platform::OsKeyring, &dir, &secrets).map(Some)
}

/// Copy 0.4 profiles from `legacy` into `store`.
pub fn migrate<K: KeyStore>(
    store: &Store,
    keys: K,
    legacy: &Path,
    secrets: &impl LegacySecrets,
) -> Result<Report, MigrationError> {
    if store.directory().join(MARKER).exists() {
        return Err(MigrationError::AlreadyDone);
    }
    let bytes =
        read_optional(&legacy.join("profiles.json"))?.ok_or(MigrationError::NoLegacyData)?;
    let document = legacy04::parse_document(&bytes).map_err(|e| match e {
        DocumentError::NewerVersion => MigrationError::NewerVersion,
        DocumentError::Damaged => MigrationError::Damaged,
    })?;
    let mut inputs = Vec::new();
    let mut report = Report {
        damaged_profiles: document.damaged_profiles,
        subscriptions: document.subscriptions,
        chains: document.chains,
        ..Report::default()
    };
    for legacy_profile in &document.profiles {
        let id = legacy_profile.id.to_string();

        let skip = |reason: NotMigrated| Skipped {
            name: legacy_profile.name.clone(),
            reason,
        };
        let values = match secrets.load(&id) {
            Ok(values) => values.unwrap_or_default(),
            Err(LegacySecretError::Unavailable) => {
                report.skipped.push(skip(NotMigrated::VaultLocked));
                continue;
            }
            Err(LegacySecretError::Damaged) => {
                report.skipped.push(skip(SkipReason::Secrets.into()));
                continue;
            }
        };
        match legacy_profile.convert(&values) {
            Ok(imported) => inputs.push((id, imported)),
            Err(reason) => report.skipped.push(skip(reason.into())),
        }
    }
    let _guard = writer_lock(store.directory()).map_err(StoreError::Io)?;
    if store
        .directory()
        .join(MARKER)
        .try_exists()
        .map_err(StoreError::Io)?
    {
        return Err(MigrationError::AlreadyDone);
    }
    let Loaded::Current(mut state) = store.load_locked()? else {
        return Err(MigrationError::StateRecovered);
    };
    #[cfg(target_os = "linux")]
    let keys = crate::profiles::key_file::select(store, keys, state.settings.linux_key_file);
    let vault = Vault::new(store, keys);
    if state.settings.language.is_none()
        && let Some(settings) = read_optional(&legacy.join("settings.json"))?
    {
        report.language = legacy04::language(&settings);
        state.settings.language = report.language.as_deref().and_then(Language::from_code);
    }
    let total = inputs.len();
    report.migrated = vault.migrate_locked(inputs, &mut state.profiles)?;
    report.already_present = total - report.migrated;
    store.save_locked(&state)?;
    if !report.retry_possible() {
        atomic(&store.directory().join(MARKER), b"1\n").map_err(StoreError::from)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests;
