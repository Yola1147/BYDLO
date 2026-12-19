//! OpenVPN client endpoint of sing-box, the OpenVPN engine on Android (ADR-0015).
use super::{Block, Config, Error, Proto};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr};

/// Our engine cannot follow this directive. The parsed options no longer have line numbers.
const UNSUPPORTED: Error = Error::Unsupported(0);

fn network(proto: Proto) -> &'static str {
    let name = proto.as_str();
    name.strip_suffix("-client").unwrap_or(name)
}

fn number(value: &str) -> Result<u64, Error> {
    value.parse().map_err(|_| UNSUPPORTED)
}
/// Sets `field` to `value` seconds, or the `disabled` flag for zero.
fn seconds(out: &mut Value, field: &str, disabled: &str, value: &str) -> Result<(), Error> {
    match number(value)? {
        0 if disabled.is_empty() => {}
        0 => out[disabled] = json!(true),
        n => out[field] = json!(format!("{n}s")),
    }
    Ok(())
}
fn prefix(net: &str, mask: &str) -> Result<String, Error> {
    let net: Ipv4Addr = net.parse().map_err(|_| UNSUPPORTED)?;
    let mask: Ipv4Addr = mask.parse().map_err(|_| UNSUPPORTED)?;
    let bits = u32::from(mask).leading_ones();
    if u32::from(mask).count_ones() != bits {
        return Err(UNSUPPORTED);
    }
    Ok(format!("{net}/{bits}"))
}

fn route(out: &mut Value, route: String) -> Result<(), Error> {
    if out.get("routes").is_none() {
        out["routes"] = json!([]);
    }
    let routes = out["routes"].as_array_mut().ok_or(UNSUPPORTED)?;
    routes.push(json!(route));
    Ok(())
}

impl Config {
    fn material(&self, block: Block) -> Option<&str> {
        self.blocks
            .iter()
            .find(|(b, _)| *b == block)
            .map(|(_, body)| body.expose().as_str())
    }

    /// The first DNS server named in the file itself.
    pub(crate) fn dns(&self) -> Option<IpAddr> {
        self.options.iter().find_map(|option| {
            let value = option
                .strip_prefix("dhcp-option DNS ")
                .or_else(|| option.strip_prefix("dhcp-option DNS6 "))?;
            value.parse().ok()
        })
    }

    /// The endpoint object with `tag`. It contains secrets. A directive that sing-box cannot
    /// follow and that changes routing or security is an error, never ignored.
    pub(crate) fn sing_box_endpoint(&self, tag: &str) -> Result<Value, Error> {
        if self.needs_credentials() {
            return Err(Error::Missing("login"));
        }
        let mut out = json!({
            "type": "openvpn-client",
            "tag": tag,
            "network": network(self.proto),
            "remote_random": self.remote_random,
            "servers": self.remotes.iter().map(|remote| json!({
                "server": remote.host,
                "server_port": remote.port,
                "network": network(remote.proto.unwrap_or(self.proto)),
            })).collect::<Vec<_>>(),
            // OpenVPN checks the purpose of the certificate only on request; sing-box by default.
            "tls": {"certificate": self.material(Block::Ca), "remote_certificate_tls": "none"},
        });
        if let Some((user, password)) = &self.credentials {
            out["username"] = json!(user.expose());
            out["password"] = json!(password.expose());
        }
        if let (Some(cert), Some(key)) = (self.material(Block::Cert), self.material(Block::Key)) {
            let chain = self.material(Block::ExtraCerts).unwrap_or_default();
            out["tls"]["client_certificate"] = json!(format!("{cert}{chain}"));
            out["tls"]["client_key"] = json!(key);
        }
        for (block, kind) in [
            (Block::TlsAuth, "tls_auth"),
            (Block::TlsCrypt, "tls_crypt"),
            (Block::TlsCryptV2, "tls_crypt_v2"),
        ] {
            if let Some(key) = self.material(block) {
                out["tls"]["control_wrap"] = json!({"type": kind, "key": key});
            }
        }
        for option in &self.options {
            let args: Vec<&str> = option.split(' ').collect();
            self.apply(&args, &mut out)?;
        }
        // OpenVPN accepts compressed packets when the file asks for compression.
        let compressed = out.get("compression_lzo").is_some_and(|v| v != "no")
            || out
                .get("compression")
                .is_some_and(|v| v != "stub" && v != "stub-v2");
        if compressed && out.get("allow_compression").is_none() {
            out["allow_compression"] = json!("asym");
        }
        Ok(out)
    }

    fn apply(&self, args: &[&str], out: &mut Value) -> Result<(), Error> {
        match *args {
            // Sockets, retries and the interface belong to Android and sing-box. The whole
            // device goes through the tunnel, so a redirected gateway changes nothing.
            [
                "persist-key"
                | "persist-tun"
                | "nobind"
                | "float"
                | "auth-nocache"
                | "pull"
                | "tls-client"
                | "mute-replay-warnings"
                | "block-outside-dns"
                | "push-peer-info"
                | "allow-recursive-routing"
                | "resolv-retry"
                | "connect-retry"
                | "connect-retry-max"
                | "connect-timeout"
                | "server-poll-timeout"
                | "tran-window"
                | "route-delay"
                | "route-metric"
                | "sndbuf"
                | "rcvbuf"
                | "txqueuelen"
                | "dhcp-option",
                ..,
            ] => {}
            ["redirect-gateway" | "redirect-private", ref flags @ ..]
                if !flags.contains(&"block-local") => {}
            ["explicit-exit-notify"] => out["explicit_exit_notify"] = json!(1),
            ["explicit-exit-notify", n] => out["explicit_exit_notify"] = json!(number(n)?),
            ["ping", n] => seconds(out, "ping_interval", "", n)?,
            ["ping-restart", n] => seconds(out, "ping_restart", "ping_restart_disabled", n)?,
            ["keepalive", ping, restart] => {
                seconds(out, "ping_interval", "", ping)?;
                seconds(out, "ping_restart", "ping_restart_disabled", restart)?;
            }
            ["reneg-sec", n] => seconds(out, "renegotiate_interval", "renegotiate_disabled", n)?,
            ["reneg-bytes", n] => out["renegotiate_bytes"] = json!(number(n)?),
            ["reneg-pkts", n] => out["renegotiate_packets"] = json!(number(n)?),
            ["hand-window", n] => seconds(out, "handshake_window", "", n)?,
            ["tls-timeout", n] => seconds(out, "tls_timeout", "", n)?,
            ["tun-mtu", n] => out["mtu"] = json!(number(n)?),
            ["mssfix"] => {}
            ["mssfix", "0", ..] => out["mss_fix_disabled"] = json!(true),
            ["mssfix", n, ref mode @ ..] => {
                out["mss_fix"] = json!(number(n)?);
                if let [mode] = mode {
                    out["mss_fix_mode"] = json!(mode);
                }
            }
            // Only tls-auth has a direction; OpenVPN ignores it for the other wrappers.
            ["key-direction", n] if self.has(Block::TlsAuth) => {
                out["tls"]["control_wrap"]["direction"] =
                    json!(if n == "0" { "server" } else { "client" });
            }
            ["key-direction", _] => {}
            ["remote-cert-tls", _] => out["tls"]["remote_certificate_tls"] = json!("server"),
            ["remote-cert-eku", v] => {
                out["tls"]["remote_certificate_eku"] = json!(v);
                if let Some(tls) = out["tls"].as_object_mut() {
                    tls.remove("remote_certificate_tls");
                }
            }
            ["remote-cert-ku", ref values @ ..] => {
                out["tls"]["remote_certificate_ku"] = json!(values);
            }
            ["verify-x509-name", name, ref kind @ ..] => {
                out["tls"]["server_name"] = json!(name);
                out["tls"]["server_name_type"] = json!(kind.first().unwrap_or(&"subject"));
            }
            ["tls-version-min", v, ..] => out["tls"]["version_min"] = json!(v),
            ["tls-version-max", v] => out["tls"]["version_max"] = json!(v),
            ["tls-cipher", v] => out["tls"]["cipher"] = json!(v),
            ["tls-groups" | "ecdh-curve", v] => out["tls"]["groups"] = json!(v),
            // Servers without cipher negotiation use the cipher named in the file.
            ["cipher", v] if out.get("data_ciphers_fallback").is_none() => {
                out["data_ciphers_fallback"] = json!(v);
            }
            ["cipher", _] => {}
            ["data-ciphers-fallback", v] => out["data_ciphers_fallback"] = json!(v),
            ["data-ciphers", list] => {
                out["data_ciphers"] = json!(list.split(':').collect::<Vec<_>>());
            }
            ["auth", v] => out["auth"] = json!(v),
            ["comp-lzo"] => out["compression_lzo"] = json!("adaptive"),
            ["comp-lzo", v] => out["compression_lzo"] = json!(v),
            ["compress"] => out["compression"] = json!("stub"),
            ["compress", "lzo"] => out["compression_lzo"] = json!("yes"),
            ["compress", v] => out["compression"] = json!(v),
            ["allow-compression", v] => out["allow_compression"] = json!(v),
            ["route", net] => route(out, prefix(net, "255.255.255.255")?)?,
            ["route", net, mask] | ["route", net, mask, "vpn_gateway" | "default", ..] => {
                route(out, prefix(net, mask)?)?;
            }
            ["route-ipv6", net, ..] => {
                let bits = if net.contains('/') { "" } else { "/128" };
                route(out, format!("{net}{bits}"))?;
            }
            // route-nopull, exceptions from the tunnel, block-local, tls-ciphersuites.
            _ => return Err(UNSUPPORTED),
        }
        Ok(())
    }
}
