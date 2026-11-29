# CLAUDE.md

## Product

**Dhamma Echo** is a cross-platform native desktop library and player for Myanmar Dhamma talks, built in pure Rust with **GPUI Kit (`gpui-kit 0.11.0` / `gpui-pre 0.3.14`)** for macOS, Linux, and Windows using the **Bagan Manuscript (Monastic Lacquer & Raw Cotton)** design system.

## Commands

| Task | Command |
|---|---|
| Run app | `make dev` (`cargo run --locked -p dhamma-echo-native`) |
| Full verify | `make verify` (`cargo fmt --all -- --check`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, `cargo test --workspace --locked`, `--self-test`) |
| Build release | `make build` (`cargo build --release --locked -p dhamma-echo-native`) |
| Package macOS | `make package-macos` (`bash scripts/package-macos.sh`) |
| Package Linux | `make package-linux` (`bash scripts/package-linux.sh`) |
| Package Windows | `pwsh -File scripts/package-windows.ps1` |
| Self-test | `cargo run --locked -p dhamma-echo-native -- --self-test` |

## Workspace Architecture

- `crates/catalogue` — strictly read-only SQLite catalogue (`resources/dhamma.db`, `PRAGMA query_only = true`), Myanmar/ASCII natural sorting, full-catalogue search, featured teachers, and HTTPS host validation.
- `crates/library_state` — per-user `state.sqlite` (favorites, history, resume positions, queue, downloads, settings, UI state) + read-only snapshot migration from legacy Tauri `user.db`.
- `crates/downloads` — host-allowlisted HTTPS downloader (MP3 & PDF), atomic `.part` rename, cancellation, and safe removal.
- `crates/i18n` — bilingual `en-US` / `my-MM` typed copy, Myanmar numerals, and localized duration/byte formatting.
- `crates/playback` — native media engine: macOS `AVFoundation` + `AVPlayerItemVideoOutput` (`CFRetained<CVBuffer>` → `gpui_kit::surface`), portable Windows/Linux `rodio` + `symphonia-mp3`.
- `crates/theme` — Bagan Manuscript light/dark `Theme` tokens, bundled Source Serif 4 font registration, and composite `DhammaAssets` (`gpui_kit::assets::Assets` + embedded app icons/teacher portraits).
- `crates/app` (`dhamma-echo-native`) — GPUI Kit 0.11 desktop shell (`base::Root`, `InputState`, `v_virtual_list`, `Slider`, `Sheet` queue, `Dialog` command palette & shortcuts, OS/in-app `Notification`, `#[gpui_kit::test]` headless UI suite).

## Non-Negotiable Constraints

- Keep `resources/dhamma.db` strictly read-only (`PRAGMA query_only = true`); never write to it and never interpolate SQL strings.
- Restrict all remote media/downloads to HTTPS on approved hosts (`dhammadownload.com`, `www.dhammadownload.com`, `www.abhidhammafoundation.org`).
- Keep legacy Tauri migration strictly read-only via temporary snapshot copies.
- Commit `Cargo.lock` and verify with `--locked`.
