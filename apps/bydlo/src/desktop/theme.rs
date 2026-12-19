//! Native theme picker. Keep file I/O off the event loop, including for network drives.
use super::{Desktop, Notice};
use bydlo_runtime::{storage, theme};
use slint::ComponentHandle;

pub(super) fn bind(ui: &Desktop) {
    let weak = ui.as_weak();
    ui.on_theme_file(move |export| {
        let Some(ui) = weak.upgrade() else { return };
        let picker = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        let Some(path) = (if export {
            picker.set_file_name("theme.json").save_file()
        } else {
            picker.pick_file()
        }) else {
            return;
        };
        let prefs = ui.prefs();
        ui.set_loading(true);
        let work = tokio::task::spawn_blocking(move || {
            if export {
                let bytes = theme::encode(&prefs).map_err(|_| Notice::TransferWriteFailed)?;
                storage::atomic(&path, &bytes).map_err(|_| Notice::TransferWriteFailed)?;
                Ok(None)
            } else {
                std::fs::File::open(path)
                    .and_then(theme::read)
                    .map(Some)
                    .map_err(|_| Notice::ReadFailed)
            }
        });
        let weak = ui.as_weak();
        let failure = if export {
            Notice::TransferWriteFailed
        } else {
            Notice::ReadFailed
        };
        if slint::spawn_local(async move {
            let result = work.await.unwrap_or(Err(failure));
            let Some(ui) = weak.upgrade() else { return };
            ui.set_loading(false);
            match result {
                Ok(Some(bytes)) => ui.import_theme_file(&bytes),
                Ok(None) => ui.set_notice(Notice::ThemeExported),
                Err(notice) => ui.set_notice(notice),
            }
        })
        .is_err()
        {
            ui.set_loading(false);
            ui.set_notice(failure);
        }
    });
}
