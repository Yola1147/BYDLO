//! Desktop diagnostics accept only structured events and typed engine errors.
use super::Session;
use crate::{
    components::{Id, Package},
    engines::Error,
};
use bydlo_core::redaction::Event;
use std::{collections::VecDeque, fmt::Write};
use tokio::sync::broadcast::error::TryRecvError;

const LIMIT: usize = 32;

#[derive(Debug, Default)]
pub struct Diagnostics {
    events: VecDeque<Event>,
    last_failure: Option<Error>,
}

impl Diagnostics {
    fn push(&mut self, event: Event) {
        if self.events.len() == LIMIT {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub fn collect(&mut self, session: &mut Session) {
        // Bound work per UI tick even when an engine is flooding its log channel.
        for _ in 0..=128 {
            match session.events.try_recv() {
                Ok(event) => self.push(event),
                Err(TryRecvError::Lagged(_)) => continue,
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
    }

    pub fn failure(&mut self, error: Error) {
        self.last_failure = Some(error);
    }

    pub fn report(&self, device: bool, mock: bool, safe_dev: bool) -> String {
        let mode = if device { "tun" } else { "proxy" };
        let mut text = format!(
            "BYDLO {}\nos={} arch={}\nmode={mode} mock={mock} safe_dev={safe_dev}\n",
            crate::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        let helper = crate::engines::helper::verified_version();
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        let helper: Option<&str> = None;
        let _ = writeln!(
            text,
            "helper.last_verified={} expected={} ipc={}",
            helper.unwrap_or("unknown"),
            crate::VERSION,
            bydlo_ipc::PROTOCOL_VERSION
        );
        for id in [
            Id::SingBox,
            Id::Xray,
            Id::AmneziaWg,
            Id::OpenVpn,
            Id::Zapret2,
            Id::FlowsealZapret,
        ] {
            if let Ok(package) = Package::current(id) {
                let _ = writeln!(text, "catalog.{}={}", id.as_str(), package.version());
            }
        }
        let _ = writeln!(text, "last_error={:?}", self.last_failure);
        text.push_str("events:");
        for event in &self.events {
            let _ = write!(text, " {event:?}");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bydlo_core::{profile::Secret, redaction::engine_event};

    #[test]
    fn report_only_keeps_recent_event_codes() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.push(Event::Connected);
        for _ in 0..LIMIT {
            diagnostics.push(engine_event(
                "ERROR server.example.org /home/test/config",
                &[],
            ));
        }
        diagnostics.push(engine_event(
            "fake-password 192.0.2.1",
            &[Secret::new("fake-password".into())],
        ));
        diagnostics.failure(Error::StartTimeout);
        let text = diagnostics.report(true, true, false);
        assert!(text.contains("StartTimeout") && text.contains("mode=tun"));
        assert!(text.ends_with("Redacted"));
        assert_eq!(text.matches(" Error").count(), LIMIT - 1);
        for excluded in [
            "Connected",
            "server.example.org",
            "/home/test",
            "fake-password",
            "192.0.2.1",
        ] {
            assert!(!text.contains(excluded));
        }
    }
}
