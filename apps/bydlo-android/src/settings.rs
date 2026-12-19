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
    /// `None` after a failed read: never overwrite settings that could not be read.
    saved: Rc<RefCell<Option<Settings>>>,
    _timer: slint::Timer,
}

/// Show the saved settings and keep later changes.
pub(crate) fn bind(ui: &Desktop, store: Arc<Store>) -> Saver {
    let shown = match store.settings() {
        Ok(settings) => {
            if ui.show_settings(&settings).is_err() {
                ui.set_notice(Notice::LanguageSwitchFailed);
            }
            // The only mode on Android so far (#676).
            ui.set_device_mode(true);
            Some(ui.prefs())
        }
        Err(_) => {
            ui.set_notice(Notice::PreferencesSaveFailed);
            None
        }
    };
    let saved = Rc::new(RefCell::new(shown));
    let busy = Rc::new(std::cell::Cell::new(false));
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let (data, last) = (store.clone(), saved.clone());
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(500),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let current = ui.prefs();
            if busy.get() || last.borrow().as_ref().is_none_or(|last| *last == current) {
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
        saved,
        _timer: timer,
    }
}

impl Saver {
    /// Write the last changes before the window closes. An equal file is not written again.
    pub(crate) fn finish(self, ui: &Desktop) {
        if self.saved.borrow().is_some() {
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
        let saver = bind(&ui, store.clone());
        assert!(ui.get_device_mode());
        ui.set_theme(2);
        ui.set_except_ru(true);
        ui.invoke_select_language(super::super::generated::Language::En);
        saver.finish(&ui);
        let saved = store.settings().unwrap();
        assert!(saved.bypass && saved.device_mode);
        assert_eq!(
            (saved.theme, saved.language),
            (Theme::Dark, Some(Language::En))
        );
        let ui = Desktop::new().unwrap();
        let _saver = bind(&ui, store);
        assert_eq!(ui.prefs(), saved);
        // A damaged file is reported and stays as it is.
        let damaged = tempfile::tempdir().unwrap();
        let file = damaged.path().join("state.json");
        std::fs::write(&file, b"bad").unwrap();
        let ui = Desktop::new().unwrap();
        bind(&ui, Arc::new(Store::at(damaged.path().to_owned()))).finish(&ui);
        assert_eq!(ui.get_notice(), Notice::PreferencesSaveFailed);
        assert_eq!(std::fs::read(&file).unwrap(), b"bad");
    }
}
