//! One import path for text from the clipboard, files, QR images and other apps. Shared by the
//! desktop app and Android.
use crate::{
    profiles::{ProfileError, Profiles},
    storage::Store,
};
pub use bydlo_core::{
    generate::Error as ConfigError,
    import::{ImportError, Subscription, parse_qr_image, parse_subscription},
    openvpn,
};
use bydlo_core::{
    generate::amneziawg_conf,
    profile::{Credentials, ImportedProfile, Profile, Protocol, Secret},
    tunnel_import::{Invalid, wireguard},
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum Error {
    #[error("no supported links or subscription")]
    Links,
    #[error("unsupported profile options")]
    UnsupportedOptions,
    #[error("invalid or unsupported AmneziaWG configuration")]
    AmneziaWg,
    #[error("OpenVPN file refused")]
    OpenVpn,
}

#[allow(missing_debug_implementations)] // Holds credentials (ADR-0005).
pub enum Parsed {
    Ready(Subscription),
    /// An OpenVPN file that still needs a login, with its profile name.
    Login(Box<openvpn::Config>, Option<String>),
}

pub fn unsupported_options(error: &ImportError) -> bool {
    matches!(error, ImportError::UnsupportedOptions)
        || matches!(error, ImportError::Line { source, .. } if **source == ImportError::UnsupportedOptions)
}

/// Recognize tunnel files before link parsing. `name` is the file name without extension.
pub fn parse_text(text: &str, name: Option<String>) -> Result<Parsed, Error> {
    let config = text.trim_start_matches('\u{feff}');
    if config.lines().any(|line| {
        line.split('#')
            .next()
            .is_some_and(|s| s.trim() == "[Interface]")
    }) {
        return amneziawg_import(config, name)
            .map(Parsed::Ready)
            .map_err(|_| Error::AmneziaWg);
    }
    if !is_openvpn(config) {
        return parse_subscription(text)
            .map(Parsed::Ready)
            .map_err(|error| {
                if unsupported_options(&error) {
                    Error::UnsupportedOptions
                } else {
                    Error::Links
                }
            });
    }
    let config = openvpn::parse(config).map_err(|_| Error::OpenVpn)?;
    if config.needs_credentials() {
        return Ok(Parsed::Login(Box::new(config), name));
    }
    openvpn_import(config, name)
        .map(Parsed::Ready)
        .map_err(|_| Error::OpenVpn)
}

/// Outcome of [`add`].
#[allow(missing_debug_implementations)]
pub struct Added {
    pub profiles: Profiles,
    /// The profile to select: the first new one, or `active`.
    pub index: usize,
    /// Invalid or duplicate entries were left out.
    pub skipped: bool,
}

/// Add `data` to `profiles`, in memory only without a `store`. `active` keeps the selected
/// profile of a running connection.
pub fn add(
    mut profiles: Profiles,
    store: Option<&Store>,
    data: Subscription,
    active: Option<usize>,
) -> Result<Added, ProfileError> {
    let invalid = !data.skipped.is_empty();
    let count = data.profiles.len();
    let first = if let Some(store) = store {
        let (saved, index) = profiles.import(store, data, active)?;
        profiles = saved;
        index
    } else {
        profiles.append(data)?
    };
    Ok(Added {
        skipped: invalid || profiles.labels().len() - first < count,
        index: active.unwrap_or(first),
        profiles,
    })
}

/// Import a device profile without resolving peer names or exposing keys in metadata.
pub fn amneziawg_import(text: &str, name: Option<String>) -> Result<Subscription, Invalid> {
    let wg = wireguard(text)?;
    let (host, port) = wg.peers.first().ok_or(Invalid(1))?.endpoint.clone();
    Ok(Subscription {
        profiles: vec![ImportedProfile {
            profile: Profile {
                name,
                host,
                port,
                protocol: Protocol::AmneziaWg,
                transport: None,
                security: None,
                server_name: None,
            },
            credentials: Credentials::AmneziaWg(amneziawg_conf(&wg)),
            options: Secret::new(Vec::new()),
        }],
        skipped: Vec::new(),
    })
}

/// True when the text looks like an OpenVPN file rather than links or a subscription.
fn is_openvpn(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        line == "client" || line == "tls-client" || line.starts_with("remote ")
    })
}

/// One OpenVPN profile as an import batch. The caller attaches a login first if needed.
pub fn openvpn_import(
    config: openvpn::Config,
    name: Option<String>,
) -> Result<Subscription, openvpn::Error> {
    if config.needs_credentials() {
        return Err(openvpn::Error::Missing("login"));
    }
    Ok(Subscription {
        profiles: vec![config.into_profile(name)?],
        skipped: Vec::new(),
    })
}
