# Contributing to hakimi-pet

Thank you for contributing to `hakimi-pet`! This guide keeps the codebase lightweight, cross-platform, secure, and consistent across Linux (Wayland/Niri) and Windows (Win32).

## 1. Local Environment & Build Requirements

- **Rust toolchain**: Rust `>= 1.88` (edition 2021; see `Cargo.toml` and `Cargo.lock`).
- **Linux runtime & optional tools**:
  - Wayland compositor with `zwlr_layer_shell_v1` (e.g. Niri, Sway, Hyprland)
  - Optional: `zwlr_foreign_toplevel_manager_v1` (fullscreen auto-hide), `zwp_relative_pointer_v1` (smooth dragging)
  - Optional: D-Bus session bus (MPRIS), `pactl` / `pw-dump` (PipeWire/PulseAudio media detection)
  - Optional: `wl-copy` / `wl-paste` (or `xclip` / `xsel`) for clipboard actions
  - CJK + Latin fonts (e.g. Noto Sans, Noto Sans CJK, Noto Color Emoji)
- **Windows build & runtime**:
  - MSVC toolchain (or `x86_64-pc-windows-gnu` for cross-checking from Linux)
  - Windows 10/11 desktop (`UpdateLayeredWindow`, Named Pipes, Registry `Run` autostart, WinRT SMTC / WASAPI)

### Common Commands

```bash
cargo build                     # Debug build
cargo build --release           # Optimized release build
cargo test --locked             # Run unit tests with locked dependencies
cargo check --target x86_64-pc-windows-gnu --all-targets  # Cross-check Windows target from Linux
```

## 2. Directory Layout

- `src/main.rs`: CLI entry point (`clap`) and daemon launcher (`run`).
- `src/cli/`: CLI subcommands (`ai_cmd.rs`, `config_cmd.rs`).
- `src/core/`: OS-independent core logic:
  - `pet/`: state machine, drag/interaction flows, layout, IPC dispatch, unit tests.
  - `ai/`: multi-protocol client, memory persistence & compaction, prompt formatting.
  - `update/`: GitHub release checking, SHA-256 verification, safe `.tar.gz`/`.zip` extraction, atomic replacement & rollback helper.
  - `config.rs`, `i18n.rs`, `ipc.rs`, `mood.rs`, `quips.rs`.
- `src/render/`: `tiny-skia` + `cosmic-text` 2D software renderer (`sprites.rs`, `theme.rs`, `text/`).
- `src/platform/linux/`: Wayland Layer-Shell, Unix socket IPC, XDG `.desktop` autostart, MPRIS/PipeWire media watcher, NVML/hwmon/procfs sysmon.
- `src/platform/windows/`: Win32 layered window & tray icon, Named Pipe IPC, Registry `Run` autostart, WinRT SMTC/WASAPI media watcher, NVML/power sysmon.
- `packs/hakimi/sprites/`: Final transparent RGBA PNG sprites embedded into the binary (losslessly compressed via `oxipng -o 4 --strip safe`; optionally overridden at runtime).
- `android/`: Kotlin + Jetpack Compose floating overlay shell (`dev.cplus.hakimi.pet`).
- `docs/`: Chinese guides (`docs/en/` contains matching English guides).
- `assets/raw/`: Local raw artwork staging directory (**gitignored — never commit**).
- `scripts/`: Sprite processing script (`generate_sprites.py`).
- `zsh/`, `powershell/`: Read-only terminal error-roast and long-command hooks.

## 3. Quality Gates & Commit Workflow

Run these checks before opening a PR:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked

# If touching Windows code (when cross-target is installed):
cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings

# If touching shell or Python scripts:
zsh -n zsh/*.zsh
python3 -m py_compile scripts/generate_sprites.py

# If touching Android code (requires JDK 21, Android SDK/NDK, aarch64-linux-android target):
cargo build --target aarch64-linux-android --release --lib
cd android && ./gradlew --no-daemon assembleDebug lintDebug assembleRelease
```

### Repository Invariants (Do Not Violate)

- **Do not re-add `!app.moved_too_far`** to `can_enter_long_press_drag` in `src/core/pet/actions.rs`.
- **Do not set `panic = "abort"` globally** in `Cargo.toml` (Android JNI relies on `std::panic::catch_unwind`).
- **Do not use lossy `pngquant`** on `packs/hakimi/sprites/*.png` — only lossless `oxipng -o 4 --strip safe`.

- Keep PRs focused on a single feature or bug fix.
- Prefer small, atomic commits with clear Conventional Commit-style messages (e.g., `fix(...)`, `feat(...)`, `docs:...`).
- Describe behavioral changes, invariants preserved, and verification performed.

## 4. Sprite Contribution Guidelines

- Export transparent **260×260 RGBA PNG** sprites matching the existing character palette, proportions, and bottom baseline (`sprites/wink.png`, `sprites/drag.png`, `sprites/think.png`).
- Remove outer backgrounds cleanly and defringe edges to avoid white halos on dark desktops or dark halos on light desktops.
- Preserve cat-ear fluff, white eye sclera, and sleeve cuffs.
- **Never** commit raw source images under `assets/raw/` or third-party artwork without permission.

## 5. Security & Privacy Baseline

- Never commit real API keys, tokens, credentials embedded in URLs, personal chat histories, or local absolute home paths in code, tests, logs, issues, or PRs.
- Always redact URL secrets via `redact_url_secrets` before displaying or logging URLs.
- Keep user-private files (`config.toml`, AI memory/generation files) at mode `0600` on Unix with `O_NOFOLLOW` and atomic temp + `sync_all` + `rename` writes.
- Do not silently swallow I/O, IPC security descriptor, autostart, or update verification errors.
- Changes touching security, IPC, permissions, autostart, memory persistence, or the auto-updater must include focused regression tests and note any platform-specific risks.
