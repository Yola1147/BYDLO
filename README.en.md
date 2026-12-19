<p align="center"><a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.fr.md">Français</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ui/assets/tray-white.png">
    <img src="ui/assets/tray-black.png" width="96" alt="BYDLO logo">
  </picture>
</p>

<h1 align="center">BYDLO</h1>
<p align="center"><b>B</b>ypass <b>Y</b>our <b>D</b>igital <b>L</b>imitations <b>O</b>nline<br>
<i>One app. Every protocol.</i></p>

BYDLO is a free, open-source graphical client for VPNs, proxies and tools that help people
access the open internet. It brings established engines (sing-box, Xray-core, AmneziaWG and OpenVPN)
together in one interface with [Zapret](https://github.com/Flowseal/zapret-discord-youtube), a tool
for bypassing deep packet inspection (DPI), and [tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy),
a proxy that carries Telegram traffic over WebSockets.

<p align="center">
  <img src="docs/images/en/desktop-6.png" width="265" alt="VPN tab in the dark theme with an active simulated connection and two fictional profiles">
  <img src="docs/images/en/desktop-7.png" width="265" alt="Tools tab in the light theme with TgWsProxy and simulated Zapret">
  <img src="docs/images/en/desktop-8.png" width="265" alt="Settings tab in the light theme with language, theme and accent options">
</p>

<p align="center"><sub>BYDLO 0.9, in development. Screenshots taken in Mock Mode with simulated connections and fictional profiles.</sub></p>

## Project status

> **BYDLO 0.9 is under development in Rust on `main`. It is not ready to use.**
> The current working release is **0.4.4**. [Download it](https://github.com/endercodezz/BYDLO/releases)
> or browse the source and documentation on [`legacy/0.4`](https://github.com/endercodezz/BYDLO/tree/legacy/0.4) (in Russian).

We built 0.9 from scratch and deliberately narrowed its scope.

- **Minimal interface** with three tabs (VPN, Tools and Settings).
- **Privacy by design, local first.** No telemetry or background requests. BYDLO logs all external
  requests and encrypts secrets with a key from the system key store.
- **All engines included.** Each platform gets one archive. BYDLO verifies each engine’s SHA-256
  checksum before its first launch and downloads nothing from GitHub ([ADR-0013](docs/adr/0013-bundled-engines.md) (in Russian)).
- **Windows, Linux, macOS and Android** ([ADR-0012](docs/adr/0012-android.md) (in Russian)).

[ADR-0006](docs/adr/0006-scope-0.9.md) (in Russian) explains the scope of 0.9.
The [architecture decision records](docs/adr/README.md) (in Russian) document the decisions.
See the [roadmap](docs/ROADMAP.md) (in Russian) and [the 0.9.0 milestone](https://github.com/endercodezz/BYDLO/milestone/10) (in Russian) for development tasks.
We plan to release a public `0.9.0-beta`, followed by stable `0.9.0` after a week of testing without critical issues.

### For 0.4 users

- Until 0.9.0 ships, 0.4.x will receive critical fixes only.
- Get installers, `.deb` packages, AppImages, Arch packages and the NixOS flake from
  [releases](https://github.com/endercodezz/BYDLO/releases) or the `legacy/0.4` branch
  (Nix users can run `nix run "github:endercodezz/BYDLO?ref=legacy/0.4"`).
- On NixOS, run 0.9 with `nix run github:endercodezz/BYDLO`. To install it, import
  `bydlo.nixosModules.default` and set `programs.bydlo.enable = true;`.
  See [module and helper owner configuration](docs/NIXOS.md) (in Russian).
- Installed copies of 0.4 read `notice.json` and `themes/` from `main`, so both remain there.

## Installation

There are no 0.9 release builds yet. Each platform will have an archive for manual extraction and
installation options listed below. Replace `<версия>` with the release version.

| System | File |
|---|---|
| Windows x64 | `bydlo-<версия>-windows-x86_64-setup.exe`, includes the helper service |
| Debian 13, Ubuntu 24.04 and later | `bydlo-<версия>-linux-x86_64.deb` |
| Fedora, openSUSE | `bydlo-<версия>-linux-x86_64.rpm` |
| Arch Linux | `bydlo-<версия>-linux-x86_64.pkg.tar.zst` |
| Other Linux distributions | `bydlo-<версия>-linux-x86_64.AppImage`, install the helper service from Settings |
| NixOS | [flake](docs/NIXOS.md) (in Russian) |
| macOS, Apple Silicon | `bydlo-<версия>-macos-aarch64.pkg`, includes the helper service |

On Linux, [enable the helper service with one command](docs/DESKTOP.md#установка-helper-на-linux) (in Russian)
for whole-device mode. The builds lack developer signatures, so Windows and macOS will warn you about
an unknown publisher. See [docs/VERIFY.md](docs/VERIFY.md) (in Russian) to verify the build attestation
and `SHA256SUMS` and open the app.

## Building from source

```bash
source scripts/env.sh   # PowerShell: . ./scripts/env.ps1
./scripts/check.sh      # fmt, clippy and tests without starting engines
```

See [docs/BUILD.md](docs/BUILD.md) (in Russian) for details.

## Documentation

- [Scope of 0.9](docs/adr/0006-scope-0.9.md) (in Russian)
- [Architecture decision records (ADRs)](docs/adr/README.md) (in Russian)
- [Roadmap](docs/ROADMAP.md) (in Russian)
- [Building](docs/BUILD.md) (in Russian) · [Testing](docs/TESTING.md) (in Russian) · [Compatibility](docs/COMPATIBILITY.md) (in Russian)
- [Git and review](docs/GIT-WORKFLOW.md) (in Russian) · [Contributing](CONTRIBUTING.en.md)
- [Release history for 0.1–0.4](docs/RELEASE_NOTES.md) (in Russian)
- [Third-party components and licenses](THIRD_PARTY_NOTICES.md) (in Russian)
- [Instructions for AI agents](AGENTS.md)

## Contributing

Issues and pull requests in English are welcome.
Start with [CONTRIBUTING.en.md](CONTRIBUTING.en.md) for build instructions, network safety rules
and the issue → branch → pull request workflow. See [the 0.9.0 milestone](https://github.com/endercodezz/BYDLO/milestone/10) (in Russian) for 0.9 tasks.

## Support the project

To support BYDLO development, send **Tether (USDT)** on the **TRON (TRC-20)** network to either address below.

- `TJQ3sBdoZFnT1Zvsgb4DwtibqU2uuHZSdh`
- `THJR1m7gu37LWtz5VqrSjU4jd9xFZ9mCgF`

## Acknowledgments

BYDLO builds on the work of
[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube),
[bol-van/zapret](https://github.com/bol-van/zapret),
[Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy),
[SagerNet/sing-box](https://github.com/SagerNet/sing-box),
[XTLS/Xray-core](https://github.com/XTLS/Xray-core),
[WireGuard](https://www.wireguard.com),
[AmneziaWG](https://github.com/amnezia-vpn),
[OpenVPN](https://github.com/OpenVPN/openvpn)
and the other projects listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (in Russian). Thank you all.

Special thanks to [@yawaflua](https://github.com/yawaflua) for hosting our repository, issues and CI
on his Gitea instance and runners when GitHub temporarily suspended the project account.

## Contributors

Thank you to everyone who helps develop BYDLO ❤️

[![Contributors](https://contrib.rocks/image?repo=endercodezz/BYDLO&max=100&columns=12)](https://github.com/endercodezz/BYDLO/graphs/contributors)

## License

BYDLO — Bypass Your Digital Limitations Online<br>
Copyright (C) 2026 endercodezz and BYDLO contributors

BYDLO is available under the [GNU General Public License v3.0 or later](LICENSE).
Third-party components retain their own licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (in Russian).

Follow the laws of your country and use BYDLO only with networks and servers you are authorized to access.
