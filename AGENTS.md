# AGENTS.md — hakimi-pet

AI agent engineering handbook for `hakimi-pet` (`~/code/hakimi-pet/`). Read this before modifying sprites, GTK4/Layer-Shell rendering, IPC, or Zsh hooks.

---

## 1. Architecture & Target Environment

- **OS / Compositor**: Arch Linux (CachyOS), Wayland (`niri`), `2560x1600 @ 180Hz` (logical `1600x1000`, scale `1.6`).
- **GUI Stack**: Python 3 + PyGObject (`gi`), **GTK4** (`Gtk 4.0`), **`Gtk4LayerShell 1.0`** (`/usr/lib/libgtk4-layer-shell.so.0`).
- **Shell**: Zsh with `ZDOTDIR=/home/CPlus/.config/zsh` (auto-sources `$ZDOTDIR/functions/*.zsh`).
- **Media / HW Detection**: `playerctl -a status` (MPRIS), `nvidia-smi`, `/proc/meminfo`.

---

## 2. File & Symlink Contract

| Path | Role | Tracked in Git |
| :--- | :--- | :--- |
| `pet.py` | Main GTK4 + Gtk4LayerShell desktop pet app | Yes |
| `bin/hakimi-pet` | CLI controller (`start\|stop\|restart\|toggle\|status\|reset\|mood\|say`) | Yes |
| `zsh/hakimi-roast.zsh` | Zsh `preexec`/`precmd` context-aware error roast hook | Yes |
| `scripts/generate_sprites.py` | Reproducible 2x-supersampled sprite builder (`520 -> 260px`) | Yes |
| `sprites/*.png` | 12 runtime transparent PNG sprites (`260x260`) | Yes |
| `assets/raw/*.png` | Local 2048px raw source portraits (decoupled from `~/Downloads`) | **No** (`.gitignore`) |

### Active System Symlinks
- `~/.local/bin/hakimi-pet` -> `/home/CPlus/code/hakimi-pet/bin/hakimi-pet`
- `~/.config/zsh/functions/hakimi-roast.zsh` -> `/home/CPlus/code/hakimi-pet/zsh/hakimi-roast.zsh`

### Runtime Ephemeral & State Files
- `/tmp/hakimi_pet_${UID}.pid` — active process PID
- `/tmp/hakimi_pet_${UID}.sock` — `AF_UNIX` `SOCK_STREAM` IPC socket (`0600`)
- `/tmp/hakimi_pet_${UID}.log` — stdout/stderr log
- `~/.local/state/hakimi-pet-pos.json` — persisted `{"right": int, "bottom": int}` margins
- `~/.local/state/hakimi-roast.off` — presence disables Zsh roast hook (`hakimi-roast off`)

---

## 3. Hard Invariants (Do Not Regress)

1. **`LD_PRELOAD` for Layer-Shell**: `bin/hakimi-pet` MUST launch `pet.py` with `LD_PRELOAD=/usr/lib/libgtk4-layer-shell.so.0` (with `ctypes.CDLL` fallback in `pet.py`) so `libgtk4-layer-shell` interposes Wayland symbols before GTK4 initializes.
2. **True Transparency Over User GTK4 Theme**: The user's `~/.config/gtk-4.0/gtk.css` defines `@define-color window_bg_color #24283b;` at `GTK_STYLE_PROVIDER_PRIORITY_USER` (`800`). `pet.py` MUST keep:
   - CSS class `.hakimi-window` on `Gtk.ApplicationWindow`
   - `@define-color window_bg_color rgba(0, 0, 0, 0);` and `background-color: transparent; background: none;`
   - Provider registered at `Gtk.STYLE_PROVIDER_PRIORITY_USER + 10`
3. **Never Steal Focus**: Keep `Gtk4LayerShell.set_keyboard_mode(win, Gtk4LayerShell.KeyboardMode.NONE)` and `Layer.TOP`.
4. **Low CPU on 180Hz Display**: Do **NOT** use GTK4 CSS `@keyframes` for continuous idle animation (repaints at native 180Hz -> ~3% CPU). Keep `GLib.timeout_add(16, self.float_tick)` with integer-pixel change gating (`if px != self.last_float_px`), which holds steady-state CPU around `~0.4%`.
5. **Jitter-Free Wayland Layer-Shell Drag**:
   - Left-button unified `Gtk.GestureDrag`: short click `< 220ms` = poke; long press `>= 220ms` = drag.
   - Hide `self.bubble` on drag start so surface height never shifts mid-drag.
   - Gate margin updates to 1 commit per compositor frame via `self.drag_wait_frame` + `self.win.add_tick_callback(...)` to prevent Wayland surface-local offset feedback oscillation.
   - Always call `self._update_bubble_layout()` on startup, drag end, and reset (flips bubble below avatar near top edge, left-aligns near left edge).
6. **Silent Transparent Sleep Mode (`self.stealth == True`)**:
   - `.pet-stealth` opacity is `0.36`.
   - Locked to `sleepy` sprite with zero speech bubbles.
   - MUST ignore left short-click, IPC `say`/`mood`, hardware alerts, media changes, and idle transitions.
   - Left long-press drag MUST remain enabled and stay `sleepy` with zero text during and after drop.
   - Right-click immediately exits stealth mode (`exit_stealth()`), without opening the popover menu.
7. **Zsh Hook Safety & Zero Prompt Latency**:
   - Never wrap or pipe user commands' stdout/stderr (breaks TTY colors and interactive apps).
   - Use pure Zsh lexical splitting (`${(z)cmd}`) and real filesystem/git/flag checks (`-f /var/lib/pacman/db.lck`, `git rev-parse`, etc.).
   - Ignore exit codes `130` (Ctrl-C), `148` (Ctrl-Z), `141` (SIGPIPE), and empty commands.
   - Poke `/tmp/hakimi_pet_${UID}.sock` asynchronously in a detached subshell (`&!`) only when the socket exists.

---

## 4. IPC & Sprite Contracts

### IPC Socket JSON Payloads (`/tmp/hakimi_pet_${UID}.sock`)
- Show bubble + mood: `{"text": "消息", "mood": "laugh", "duration": 6}`
- Switch mood only: `{"cmd": "mood", "mood": "peace"}`
- Reset to bottom-right: `{"cmd": "reset_pos"}`
- Clean shutdown: `{"cmd": "quit"}`

### Valid Moods (12)
`wink`, `stare`, `angry`, `sweat`, `sparkle`, `sleepy`, `peace`, `shock`, `paw`, `drag`, `laugh`, `music`

### Adding a New Pose
1. Place transparent high-res source PNG in `assets/raw/<name>.png` (cel-shaded style matching `stare.png`, no white die-cut outline).
2. Register it in `scripts/generate_sprites.py` with `crop_bottom_ratio=0.82` (or `0.88` if hands/props extend above the head) so head size matches all existing sprites.
3. Run `python3 scripts/generate_sprites.py` and visually verify `/tmp/hakimi_sprites_qc.png`.
4. Add `<name>` to `MOODS` in `pet.py` and usage help in `bin/hakimi-pet`.

---

## 5. Verification Checklist

Run after any edit before committing:

```bash
# 1. Syntax & build checks
python3 -m py_compile ~/code/hakimi-pet/pet.py ~/code/hakimi-pet/scripts/generate_sprites.py
zsh -n ~/code/hakimi-pet/zsh/hakimi-roast.zsh

# 2. Restart & verify process health
hakimi-pet restart && sleep 0.6 && hakimi-pet status
tail -n 20 /tmp/hakimi_pet_$(id -u).log

# 3. Smoke-test IPC & moods
hakimi-pet say "smoke test" peace 3
hakimi-pet mood music

# 4. Verify steady-state CPU stays < 1%
PID=$(cat /tmp/hakimi_pet_$(id -u).pid)
python3 -c '
import os, time
pid = "'"$PID"'"
hz = os.sysconf(os.sysconf_names["SC_CLK_TCK"])
rd = lambda: sum(int(x) for x in open(f"/proc/{pid}/stat").read().rsplit(")",1)[1].split()[11:13])
t0, c0 = time.monotonic(), rd(); time.sleep(2.0); t1, c1 = time.monotonic(), rd()
print(f"CPU: {((c1-c0)/hz)/(t1-t0)*100:.2f}%")
'
```
