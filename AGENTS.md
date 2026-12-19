# AGENTS.md — hakimi-pet

Project brief and context for AI agents working on or refactoring `hakimi-pet` (`~/code/hakimi-pet/`). Refactor freely (module structure, language/toolkit, or IPC mechanism)—just preserve the core user experience and environment compatibility below.

## 1. Project Goals & UX Expectations

- **Wayland / Niri Transparent Desktop Pet**: Floating, borderless, truly transparent character overlay that never steals keyboard focus from active windows or fullscreen apps.
- **12 Unified-Style Poses (`sprites/`)**: `wink`, `stare`, `angry`, `sweat`, `sparkle`, `sleepy`, `peace`, `shock`, `paw`, `drag`, `laugh`, `music`. Keep consistent cel-shaded anime art style, clean transparent edges (no white die-cut rim), and uniform head/bust scale across poses.
- **Interactions**:
  - **Left short-click**: Random playful Hakimi quip + live GPU temp / RAM summary.
  - **Left long-press drag**: Smooth drag anywhere on screen with persisted position; uses `drag` pose while moving in normal mode.
  - **Right-click (normal mode)**: Translucent context menu (transparent sleep mode, random pose, reset position, quit).
  - **Transparent sleep mode (~0.36 opacity)**: Locked to `sleepy` pose, completely silent (no bubbles, no open-eye wakeups from clicks/IPC/idle/media). Only supports long-press drag (staying `sleepy` without text) and right-click to wake back to normal mode.
  - **Edge-aware bubbles**: Avoid clipping against Waybar/top edge or left screen edge.
  - **Autonomous behavior**: Gentle low-CPU idle motion, natural pose variation, drifts to `sleepy` after a few minutes idle, and automatically switches to `music` pose when media is playing (MPRIS / `playerctl`).
- **Zsh Terminal Fail-Roast Linkage**: Lightweight, zero-latency Zsh hook that gives context-aware roasts on failed commands (ignoring Ctrl-C / Ctrl-Z / SIGPIPE), syncs expression + bubble to the pet if running, and praises on subsequent fix.

## 2. Current Layout & Integration Points

- `pet.py`: Current Python + GTK4 + `Gtk4LayerShell` implementation.
- `bin/hakimi-pet`: CLI entrypoint (`start|stop|restart|toggle|status|reset|mood|say`), symlinked at `~/.local/bin/hakimi-pet`.
- `zsh/hakimi-roast.zsh`: Zsh hook, symlinked at `~/.config/zsh/functions/hakimi-roast.zsh` (auto-loaded via `ZDOTDIR=~/.config/zsh`).
- `scripts/generate_sprites.py`: Rebuilds `sprites/*.png` from locally archived high-res sources in `assets/raw/` (gitignored).
- Runtime state: `/tmp/hakimi_pet_${UID}.{pid,sock,log}`, `~/.local/state/hakimi-pet-pos.json`, `~/.local/state/hakimi-roast.off`.

*(If you refactor the entrypoint, socket/IPC, or shell hook paths, update the two symlinks above accordingly.)*

## 3. Environment Notes & Known Pitfalls (Arch / Niri)

- **Host environment**: Arch Linux (CachyOS), `niri` Wayland compositor, `2560x1600 @ 180Hz` (scale `1.6`), NVIDIA RTX 5060 Laptop GPU, `playerctl` available for MPRIS.
- **GTK4 Layer-Shell preload**: If staying on GTK4 + `libgtk4-layer-shell.so.0`, preload it before GTK/Wayland init (`LD_PRELOAD=/usr/lib/libgtk4-layer-shell.so.0`).
- **GTK4 theme background override**: `~/.config/gtk-4.0/gtk.css` defines `#24283b` at user priority (`800`); any GTK4 window needs higher-priority transparent CSS so an opaque box doesn't appear behind the sprite.
- **180Hz CPU cost**: Continuous CSS `@keyframes` repaints at 180Hz (~3% CPU). Throttling/gating repaints keeps steady-state CPU under `0.5%`.
- **Wayland Layer-Shell dragging**: Updating margins without syncing to compositor frames causes pointer-offset feedback jitter; hiding bubbles during drag prevents surface-height jumps.
- **Zsh TTY safety**: Avoid wrapping/piping arbitrary user commands' stdout/stderr so interactive tools and TTY colors remain intact.
