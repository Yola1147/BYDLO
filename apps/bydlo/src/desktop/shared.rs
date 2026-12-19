//! Window code of the desktop app and Android: saved settings, profile rows and errors.
//! `apps/bydlo-android` includes this file; only the generated window type differs.
use super::generated::{AccentPreset, Desktop, Language, Notice, ProfileRow};
use bydlo_runtime::{
    color::{self, Rgb},
    profiles::{ProfileError, Profiles},
    storage::{Accent, Language as AppLanguage, Settings, Theme},
};
use slint::ComponentHandle;
use std::rc::Rc;

impl Desktop {
    pub(super) fn prefs(&self) -> Settings {
        Settings {
            language: Some(match self.get_language() {
                Language::Ru => AppLanguage::Ru,
                Language::En => AppLanguage::En,
            }),
            theme: match self.get_theme() {
                1 => Theme::Light,
                2 => Theme::Dark,
                _ => Theme::System,
            },
            accent: Rgb::parse(&self.get_accent_hex())
                .map(Accent)
                .unwrap_or_default(),
            tinted: self.get_tinted(),
            reduce_motion: self.get_reduce_motion(),
            tray: self.get_minimize(),
            retry: self.get_retry(),
            bypass: self.get_except_ru(),
            system_proxy: self.get_system_proxy(),
            device_mode: self.get_device_mode(),
            ..Settings::default()
        }
    }

    /// Show `p` and react to language and accent changes.
    pub(super) fn show_settings(
        &self,
        p: &Settings,
    ) -> Result<(), slint::SelectBundledTranslationError> {
        self.apply_language(match p.language.unwrap_or_default() {
            AppLanguage::Ru => Language::Ru,
            AppLanguage::En => Language::En,
        })?;
        let weak = self.as_weak();
        self.on_select_language(move |language| {
            if let Some(ui) = weak.upgrade()
                && ui.apply_language(language).is_err()
            {
                ui.set_notice(Notice::LanguageSwitchFailed);
            }
        });
        self.set_theme(p.theme as i32);
        self.set_accent_presets(
            Rc::new(slint::VecModel::from(
                color::PRESETS
                    .iter()
                    .map(|&(seed, dark)| AccentPreset {
                        hex: seed.to_string().into(),
                        light: slint_color(seed),
                        dark: slint_color(dark),
                    })
                    .collect::<Vec<_>>(),
            ))
            .into(),
        );
        self.apply_accent(p.accent);
        let weak = self.as_weak();
        self.on_pick_accent(move |text, typed| {
            let Some(ui) = weak.upgrade() else {
                return false;
            };
            // While typing, wait for all six digits instead of flashing #RGB colours.
            let digits = text.trim().trim_start_matches('#').len();
            match Rgb::parse(&text) {
                Some(seed) if !typed || digits == 6 => {
                    ui.apply_accent(Accent(seed));
                    true
                }
                _ => false,
            }
        });
        self.set_reduce_motion(p.reduce_motion);
        self.set_tinted(p.tinted);
        self.set_minimize(p.tray);
        self.set_retry(p.retry);
        self.set_except_ru(p.bypass);
        self.set_system_proxy(p.system_proxy);
        self.set_device_mode(p.device_mode);
        Ok(())
    }

    pub(super) fn import_theme_file(&self, bytes: &[u8]) {
        let mut settings = self.prefs();
        if bydlo_runtime::theme::apply(&mut settings, bytes).is_err() {
            self.set_notice(Notice::ThemeInvalid);
            return;
        }
        self.set_theme(settings.theme as i32);
        self.apply_accent(settings.accent);
        self.set_tinted(settings.tinted);
        self.set_accent_invalid(false);
        self.set_notice(Notice::ThemeImported);
    }

    fn apply_accent(&self, accent: Accent) {
        let palette = color::palette(accent.0);
        self.set_accent_hex(accent.0.to_string().into());
        self.set_accent_light(slint_color(palette.light));
        self.set_accent_dark(slint_color(palette.dark));
    }

    pub(super) fn apply_language(
        &self,
        language: Language,
    ) -> Result<(), slint::SelectBundledTranslationError> {
        slint::select_bundled_translation(match language {
            Language::Ru => "ru",
            Language::En => "en",
        })?;
        self.set_language(language);
        Ok(())
    }

    pub(super) fn show_profiles(&self, profiles: &Profiles, index: usize) {
        let rows = profiles
            .labels()
            .map(|(name, protocol)| ProfileRow {
                name: name.into(),
                protocol: protocol.into(),
            })
            .collect::<Vec<_>>();
        self.set_profiles(Rc::new(slint::VecModel::from(rows)).into());
        self.set_selected(index as i32);
    }
}

fn slint_color(Rgb(r, g, b): Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(r, g, b)
}

pub(super) fn profile_error(error: ProfileError) -> Notice {
    match error {
        ProfileError::Limit => Notice::ProfileLimit,
        ProfileError::Duplicate => Notice::DuplicateProfiles,
        ProfileError::Changed => Notice::ProfilesChanged,
        ProfileError::Vault(_) => Notice::VaultLocked,
        ProfileError::Recovery => Notice::ProfileRecoveryRequired,
        ProfileError::Store(_) => Notice::ProfileStorageFailed,
    }
}
