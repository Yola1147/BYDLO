//! Standalone themes only contain appearance settings. Never serialize the entire state.
use crate::storage::{Accent, Settings, Theme};
use serde::{Deserialize, Serialize};
use std::io::{self, Read};

pub const MAX_BYTES: usize = 4096;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    version: u8,
    theme: Theme,
    accent: Accent,
    tinted: bool,
}

pub fn encode(settings: &Settings) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec_pretty(&ThemeFile {
        version: 1,
        theme: settings.theme,
        accent: settings.accent,
        tinted: settings.tinted,
    })
}

pub fn read(reader: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Validate the complete file before changing any setting.
pub fn apply(settings: &mut Settings, bytes: &[u8]) -> Result<(), io::ErrorKind> {
    if bytes.len() > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData);
    }
    let file: ThemeFile = serde_json::from_slice(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    if file.version != 1 {
        return Err(io::ErrorKind::InvalidData);
    }
    settings.theme = file.theme;
    settings.accent = file.accent;
    settings.tinted = file.tinted;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_appearance_roundtrips() {
        let source = Settings {
            theme: Theme::Dark,
            accent: Accent::JADE,
            tinted: true,
            retry: true,
            ..Settings::default()
        };
        let bytes = encode(&source).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 4);
        let mut target = Settings {
            tray: true,
            ..Settings::default()
        };
        apply(&mut target, &bytes).unwrap();
        assert_eq!(
            target,
            Settings {
                tray: true,
                retry: false,
                ..source
            }
        );
    }

    #[test]
    fn malformed_or_oversized_themes_do_not_change_settings() {
        let mut target = Settings::default();
        let valid = r##"{"version":1,"theme":"dark","accent":"#abc","tinted":true}"##;
        for input in [
            valid.replace("dark", "night"),
            valid.replace("#abc", "invalid"),
            valid.replace(":1", ":2"),
            valid.replace('}', ",\"tray\":true}"),
            valid.replace("true", "1"),
            valid.to_owned() + &" ".repeat(MAX_BYTES),
            "{".into(),
        ] {
            let bytes = read(input.as_bytes()).unwrap();
            assert!(bytes.len() <= MAX_BYTES + 1);
            assert!(apply(&mut target, &bytes).is_err());
            assert_eq!(target, Settings::default());
        }
    }
}
