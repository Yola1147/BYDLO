<p align="center"><a href="CONTRIBUTING.md">Русский</a> · <a href="CONTRIBUTING.en.md">English</a> · <a href="CONTRIBUTING.fr.md">Français</a></p>

# Contributing to BYDLO

Thank you for helping! BYDLO is an open-source project licensed under the GPL-3.0. We value every
contribution, from bug fixes, translations and real-world network testing to better documentation and new engines.

Issues and pull requests in English are welcome.

If you’re new here, start with a
[good first issue](https://github.com/endercodezz/BYDLO/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).
These are small tasks that don’t require an understanding of the entire project. We use the
[help wanted](https://github.com/endercodezz/BYDLO/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
label where we especially need help.

## Network safety first

BYDLO manages VPNs, proxies and Zapret. It can change routes, DNS, system proxy settings and firewall rules.
During development, a mistake can cut off your internet connection or remote access to your machine.

- **Source `scripts/env.sh` or `scripts/env.ps1` before building or testing.** Both set `BYDLO_SAFE_DEV=1`.
  This makes the safety policy (`bydlo_runtime::safety`) block real engine launches and privileged
  operations, even if you request them by mistake.
- **Use Mock Mode for UI and workflow checks** (`--mock` or `BYDLO_MOCK=1`). It simulates all engines
  and leaves the network untouched.
- **Local automated tests must never start engines or open network connections.** Use fakes for processes,
  HTTP and OS services. Parsers and generators in `bydlo-core` perform no I/O.
  Only [end-to-end tests on GitHub-hosted runners](docs/adr/0008-ci-e2e.md) may start engines automatically.
- **Test real connections only on a machine where losing connectivity is safe**, such as a virtual machine
  or a separate device. Follow the [testing guide](docs/TESTING.md).

## Building and running

You need Git, [rustup](https://rustup.rs) and Bash or PowerShell. rustup automatically installs the Rust version
pinned in `rust-toolchain.toml`.

```bash
git clone https://github.com/endercodezz/BYDLO.git
cd BYDLO
source scripts/env.sh        # caches in .tmp/, BYDLO_SAFE_DEV=1
./scripts/check.sh           # fmt, clippy -D warnings, tests
cargo run -p bydlo -- --mock
```

PowerShell: `. ./scripts/env.ps1; ./scripts/check.ps1`.

`scripts/env.*` keeps the Cargo cache, temporary files and application data in the repository (`.tmp/`)
without changing system settings. On pull requests, CI checks Windows and Linux, cross-checks macOS,
builds the Android app and runs `cargo deny`. Full macOS checks run nightly and on demand.
See [docs/BUILD.md](docs/BUILD.md) for details.

## Project layout

```
crates/bydlo-core      Pure logic without I/O: models, import, configuration generators and redaction.
crates/bydlo-runtime   Orchestration: engines, supervisor, mock engine, safety policy, storage and network client.
crates/bydlo-platform  OS-specific code: paths, keyring, system proxy and autostart.
crates/bydlo-ipc       Versioned messages between the app and the helper.
apps/bydlo             Desktop application.
apps/bydlo-helper      Privileged helper.
apps/bydlo-android     Android application (Kotlin, Rust and Slint).
ui/                    UI files, icons, themes and translations.
docs/                  Audit, ADRs, roadmap, build and testing guides.
```

Dependencies flow in one direction: `apps → bydlo-runtime → bydlo-platform, bydlo-ipc → bydlo-core`.
The UI always goes through `bydlo-runtime` to start processes or interact with the OS.
See [ADR-0001](docs/adr/0001-rust-workspace.md).

## Coding guidelines

- Store **secrets** (UUIDs, passwords, private keys and WireGuard/OpenVPN configurations) separately from profiles.
  Keep them out of logs, errors and debug output ([ADR-0005](docs/adr/0005-privacy-network-secrets.md)).
- The desktop helper ([ADR-0004](docs/adr/0004-privileges.md)) and Android’s `VpnService` handle
  **privileged operations** (TUN, system proxy, DNS, routes and drivers). Check the safety policy before each operation.
- **No background network requests** without user action. Route every external request through the shared network client.
- **Describe platform support accurately.** Mark unavailable features in the UI and in
  [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md).
- Localize **all UI strings** in both Russian and English from the start.
- Use `thiserror` in libraries, `anyhow` only in binaries and `unwrap()` and `expect()` only in tests.
  Justify any new dependency in the PR.
- Write **code comments and commit messages** in English. Write **user documentation** (README, `docs/` and this
  guide) in Russian and update existing translations in the same PR as the original.
  Keep tool and protocol names, commands and code identifiers unchanged.

## Adding a protocol or engine

[ADR-0006](docs/adr/0006-scope-0.9.md) defines the protocols and engines for 0.9. To propose another,
open an issue answering the five questions in that ADR. BYDLO runs upstream implementations
([ADR-0003](docs/adr/0003-engine-delivery.md)) without rewriting them and credits their authors in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Workflow: issue → branch → PR

> **We’re rewriting BYDLO 0.9 in Rust** with a deliberately smaller feature set. Before proposing changes,
> read the [roadmap](docs/ROADMAP.md) and [architecture decision records](docs/adr/README.md).
> Until 0.9.0 ships, we won’t accept features outside the [scope of 0.9](docs/adr/0006-scope-0.9.md).
> You can still describe your idea in an issue by answering the five questions in that ADR.

`main` is the only development branch. All changes go through pull requests. Direct pushes to `main` are prohibited.
We tag releases on `main`, starting with public `v0.9.0-beta.N` builds, then stable `v0.9.0` after about a week
of testing without critical issues. We accept only critical fixes for 0.4.x, on `legacy/0.4`.
See [ADR-0007](docs/adr/0007-git-and-review.md).

1. **Issue.** Start each task with an issue. If none fits, use the template to describe the problem and
   proposed solution. For large changes, discuss the approach in the issue first.
2. **Branch** from the latest `main`. Include the issue number and describe the task in the branch name,
   for example `fix/51-tgwsproxy-pool-liveness` or `docs/54-contributing`.
3. **Commits.** Write clear messages in English using the imperative, such as `Add subscription traffic parser`
   or `Fix port conflict check for TgWsProxy`.
4. **Checks.** Before opening a PR, run `./scripts/check.sh` (or `check.ps1`) and check for conflicts with
   `main`. Verify UI changes in Mock Mode and attach a screenshot when useful.
5. **PR.** Target `main`, follow the template and include `Closes #<issue number>` in the description.
   Explain what changed, how you verified it and what remains untested (such as real network behavior).
   Fill out the checklist honestly. Knowing what you haven’t verified helps reviewers too.
6. **Review and merge.** Contributors with write access merge after review and successful CI. The maintainer
   uses the same checklist for their own PRs. When possible, a second person reviews changes to the privileged
   helper, secret storage and network client. You may enable GitHub auto-merge to merge once checks pass.
   The maintainer manually verifies real network scenarios following [docs/TESTING.md](docs/TESTING.md).
   Passing CI alone cannot confirm that a feature works in practice.

Keep sensitive data out of logs, bug reports, test fixtures and PR descriptions.
This includes keys, UUIDs, passwords and links to real servers and subscriptions.

## Reporting bugs

Use the bug template («Ошибка»). Include your BYDLO version or commit, OS and architecture, steps to reproduce,
and expected and actual results. For connection issues, include the engine, protocol and mode (local proxy, TUN or Mock).

On desktop, reproduce the problem and open **Settings → Diagnostic report**. Review the text before sharing it.
You can [copy the report](docs/DESKTOP.md#диагностический-отчёт) into the template. Skip this field on Android.
Never post configuration files or secrets.

## AI assistants

[AGENTS.md](AGENTS.md) sets out the same network safety, workflow and documentation requirements for AI agents
in English. People retain authorship of commits and PRs. Do not list AI as a co-author or include agent signatures.

## License

By submitting changes, you agree to license them under the project’s [GPL-3.0-or-later](LICENSE) license.
Third-party code must use a compatible license and include attribution in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
