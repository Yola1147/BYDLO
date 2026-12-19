//! Saved settings. Slint has no change event for all of them, so a timer compares.
use super::{
    generated::{Desktop, Notice},
    transfer::background,
};
use bydlo_runtime::storage::{Settings, Store};
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

pub(crate) struct Saver {
    store: Arc<Store>,
    _timer: slint::Timer,
}

/// Show the saved settings and keep later changes.
pub(crate) fn bind(ui: &Desktop, store: Arc<Store>) -> Saver {
    let shown = match ui.read_settings(&store) {
        Some(settings) => {
            if ui.show_settings(&settings).is_err() {
                ui.set_notice(Notice::LanguageSwitchFailed);
            }
            Some(ui.prefs())
        }
        None => None,
    };
    let last = RefCell::new(shown);
    let busy = Rc::new(std::cell::Cell::new(false));
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let data = store.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(500),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let current = ui.prefs();
            if busy.get()
                || ui.get_storage_state() != super::generated::StorageState::Ready
                || last.borrow().as_ref() == Some(&current)
            {
                return;
            }
            *last.borrow_mut() = Some(current.clone());
            busy.set(true);
            let (store, busy) = (data.clone(), busy.clone());
            background(
                &ui,
                move || store.save_desktop(current),
                move |ui, result| {
                    busy.set(false);
                    if result.is_err() {
                        ui.set_notice(Notice::PreferencesSaveFailed);
                    }
                },
            );
        },
    );
    Saver {
        store,
        _timer: timer,
    }
}

impl Saver {
    /// Write the last changes before the window closes. An equal file is not written again.
    pub(crate) fn finish(self, ui: &Desktop) {
        if ui.get_storage_state() == super::generated::StorageState::Ready {
            let _ = self.store.save_desktop(ui.prefs());
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use bydlo_runtime::storage::{Language, Theme};

    // Called from the crate's only Slint test.
    pub(crate) fn changes_are_saved_and_restored() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::at(dir.path().to_owned()));
        let ui = Desktop::new().unwrap();
        ui.set_android(true);
        let saver = bind(&ui, store.clone());
        assert!(ui.get_device_mode());
        ui.set_device_mode(false);
        ui.set_sing_enabled(false);
        ui.set_excluded_apps("org.example.reader".into());
        ui.set_theme(2);
        ui.set_except_ru(true);
        ui.invoke_select_language(super::super::generated::Language::En);
        saver.finish(&ui);
        let saved = store.settings().unwrap();
        assert!(saved.bypass && !saved.device_mode);
        assert_eq!(
            (saved.theme, saved.language),
            (Theme::Dark, Some(Language::En))
        );
        let ui = Desktop::new().unwrap();
        ui.set_android(true);
        let _saver = bind(&ui, store);
        assert_eq!(ui.prefs(), saved);
        assert!(!ui.get_sing_enabled() && ui.get_xray_enabled() && ui.get_awg_enabled());
        assert_eq!(ui.get_excluded_apps(), "org.example.reader");
        // A valid backup is offered but never published before confirmation.
        let store = Arc::new(Store::at(dir.path().to_owned()));
        store.save_desktop(Settings::default()).unwrap();
        let path = dir.path().join("state.json");
        std::fs::write(&path, b"broken").unwrap();
        let ui = Desktop::new().unwrap();
        ui.set_android(true);
        let saver = bind(&ui, store.clone());
        ui.bind_restore(store.clone(), |_| {});
        assert_eq!(
            ui.get_storage_state(),
            crate::generated::StorageState::Backup
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        store.restore_backup().unwrap();
        assert!(ui.show_restored_settings(&store.settings().unwrap()));
        assert_eq!(ui.prefs(), saved);
        ui.set_theme(1);
        saver.finish(&ui);
        assert_eq!(store.settings().unwrap().theme, Theme::Light);
        let future = br#"{"version":999,"state":{}}"#;
        std::fs::write(&path, future).unwrap();
        let ui = Desktop::new().unwrap();
        ui.set_android(true);
        let saver = bind(&ui, store.clone());
        assert_eq!(
            ui.get_storage_state(),
            crate::generated::StorageState::Newer
        );
        ui.bind_restore(store.clone(), |_| {});
        ui.invoke_restore_state();
        saver.finish(&ui);
        assert_eq!(std::fs::read(&path).unwrap(), future);
        // A damaged file is reported and stays as it is.
        let damaged = tempfile::tempdir().unwrap();
        let file = damaged.path().join("state.json");
        std::fs::write(&file, b"bad").unwrap();
        let ui = Desktop::new().unwrap();
        ui.set_android(true);
        bind(&ui, Arc::new(Store::at(damaged.path().to_owned()))).finish(&ui);
        assert_eq!(
            ui.get_storage_state(),
            crate::generated::StorageState::Damaged
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"bad");
    }
}
