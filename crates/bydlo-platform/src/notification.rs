//! Best-effort desktop notifications. Only localized text, never a profile or server address.
pub fn show(message: &str) {
    #[cfg(windows)]
    let _ = toast(message);
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("notify-send")
        .args(["--app-name=BYDLO", "--", "BYDLO", message])
        .output();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 1 of argv) with title \"BYDLO\"",
            "-e",
            "end run",
            message,
        ])
        .output();
}

#[cfg(windows)]
fn toast(message: &str) -> windows::core::Result<()> {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        core::HSTRING,
    };
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(r#"<toast><visual><binding template="ToastGeneric"><text>BYDLO</text><text/></binding></visual></toast>"#))?;
    xml.GetElementsByTagName(&HSTRING::from("text"))?
        .Item(1)?
        .SetInnerText(&HSTRING::from(message))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(super::DESKTOP_ID))?
        .Show(&toast)
}
