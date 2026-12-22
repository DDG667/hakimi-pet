# AGENTS.md — hakimi-pet

Project brief and context for AI agents working on `hakimi-pet` (`~/code/hakimi-pet/`). Keep the core user experience, stealth invariants, and cross-platform architecture intact.

## 1. Project Goals & UX Expectations

- **Transparent Desktop Pet (Linux Wayland/Niri & Windows Win32)**: Floating, borderless, truly transparent character overlay that never steals keyboard focus from active windows or fullscreen apps, with click-through outside visible elements.
- **19 Moods / 21 Unified-Style Poses (`sprites/`)**: `wink`, `stare`, `angry`, `sweat` (`sweat` + `sweat_2`), `sparkle` (`sparkle` + `sparkle_2`), `sleepy`, `peace`, `shock`, `paw`, `drag`, `laugh`, `music`, `think`, `shy`, `cry`, `yawn`, `love`, `coffee`, `thinking_drag` (embedded into binary via `include_bytes!`, with runtime override and auto-discovery of external `<mood>_2.png`..`<mood>_8.png` random variants next to the executable/repo).
- **Interactions & Material 3 Settings UI**:
  - **Left short-click**: Escalating poke combo + live GPU/CPU temp, RAM summary, or active track/custom quips.
  - **Left long-press drag (`>= 220ms`)**: Relative-pointer (`zwp_relative_pointer_v1`) frame-synced smooth drag with velocity tilt (`drag` pose in normal mode) and atomic persisted position.
  - **Right-click (normal mode)**: Tokyo Night Storm + Android 15 Material 3 two-page card (`QuickActions`: stealth / random pose / Pomodoro / Settings / roast switch / reset / quit; `Settings`: language switcher (`zh-CN`/`zh-TW`/`en`/`ja`), live sliders for scale, normal opacity, stealth opacity + toggles for fullscreen auto-hide, track toast, late-night care, animations, persisted to `config.toml`).
  - **Transparent sleep mode**: Locked to `sleepy` pose at `config.stealth_opacity`, completely silent (ignores clicks/IPC/idle/media/timers). Only supports long-press drag (staying `sleepy` without text) and right-click to wake.
  - **Fullscreen auto-hide**: Detects active fullscreen windows (`zwlr_foreign_toplevel_manager_v1` on Wayland) and hides completely without altering stealth state; when `auto_hide_fullscreen = false`, uses `Layer::Overlay` (dynamically via `set_layer` when protocol `version >= 2`) so fullscreen windows (`Super+F11`) do not cover the pet.
  - **Autonomous behavior**: Dynamic-wakeup float + squash-and-stretch + music sway; combined MPRIS + PipeWire/PulseAudio (`pactl subscribe` / `pw-dump`) on Linux and SMTC + WASAPI on Windows so `mpv` and non-MPRIS/SMTC players also trigger `music` pose; Pomodoro timer; late-night care (`00:30–05:00`); drifts to `sleepy` after `config.idle_sleep_sec`.
- **Terminal Fail-Roast & Long-Command Linkage**: `zsh/hakimi-roast.zsh` and `powershell/hakimi-roast.ps1` roast failed commands with zero-latency local rules, notify on `>= 15s` non-interactive command completion, praise subsequent fixes, and provide on-demand LLM troubleshooting via `hakimi-fix` (`hfix`) and `hakimi-ask` (`hask`).
- **Multi-Endpoint AI Integration (`src/core/ai/`, `src/core/config.rs`)**: 22 built-in provider presets (including OpenCode Go/Zen with `x-opencode-session` / `x-opencode-request` headers and per-model protocol auto-routing) + 5 native protocols (`openai`, `openai-responses`, `anthropic`, `gemini`, `ollama`, plus Azure `api-key`), continuous multi-turn context memory (`ambient` + `chat` scopes with `0600` Unix persistence, TTL & turn limits), configurable directly inside right-click `Settings -> AI Companion` (`MenuPage::AiSettings` + `AiProviders`/`AiFormats`/`AiModels` picker lists, clipboard Key/URL/model paste, live connection test, memory row + Clear button) and `hakimi-pet config ai ...`. Non-blocking background thread, single in-flight token, cooldown/probability gating, strict stealth/fullscreen suppression, automatic local fallback, plus on-demand `ask`/`diagnose` CLI (`--new` / `--no-memory`).

## 2. Current Layout & Integration Points

- `src/main.rs`: Unified Rust binary serving daemon (`run`) and CLI (`start|stop|restart|toggle|status|reset|mood|say|stealth|pomodoro|autostart|config|ask|diagnose|update`).
- `src/core/`: OS-independent state machine & layout (`pet/`), OpenAI-compatible AI client & memory (`ai/`), `i18n.rs` (`zh-CN`/`zh-TW`/`en`/`ja`/`auto`), `mood.rs`, `config.rs` (`config.toml` + `[ai]`), `ipc.rs`, `quips.rs`.
- `src/render/`: Cross-platform 2D software renderer (`tiny-skia` + minimal-fontdb `cosmic-text`) with `theme.rs` (Tokyo Night Storm / Material 3), `sprites.rs`, `text/` (`bubble`, `menu`, `ai_settings`, `dialog`, `markdown`, `primitives`).
- `src/platform/linux/`: Wayland Layer-Shell (`smithay-client-toolkit` + `calloop` + `wp_fractional_scale_v1` + `wp_viewporter` + `zwp_relative_pointer_v1` + `zwlr_foreign_toplevel_manager_v1`), event-driven MPRIS + metadata (`zbus`), NVML/hwmon/procfs (`libloading`), Unix socket + `flock` IPC + XDG `.desktop` autostart (with legacy systemd cleanup).
- `src/platform/windows/`: Win32 `UpdateLayeredWindow` (`WS_EX_NOACTIVATE`), tray icon, Named Pipe IPC, `GlobalMemoryStatusEx` + `nvml.dll`, WinRT SMTC (`windows::Media::Control`), Registry autostart.
- `.github/workflows/ci.yml`: Linux + Windows CI checks.

## 3. Environment Notes & Known Pitfalls

- **Host environment**: Arch Linux (CachyOS), `niri` Wayland compositor, `2560x1600 @ 180Hz` (scale `1.6`), AMD iGPU + NVIDIA RTX 5060 Laptop dGPU, D-Bus MPRIS.
- **Hybrid GPU power saving**: Always check `/sys/bus/pci/devices/*/power/runtime_status` before calling NVML so a runtime-suspended NVIDIA dGPU is not woken up.
- **Wayland `wp_viewporter` & `zwp_relative_pointer_v1`**: Keep `wl_surface.set_buffer_scale(1)` when using `wp_viewport.set_destination`, report `damage_buffer` in physical coordinates, and accumulate `zwp_relative_pointer_v1` deltas in `f64` across `wl_surface::frame()` boundaries so moving the surface never creates coordinate feedback jitter.
- **Zsh TTY & escape safety**: Never wrap/pipe user commands' stdout/stderr; escape `%` before `print -Pr`, and never use `${~...}` glob expansion on raw command arguments.
