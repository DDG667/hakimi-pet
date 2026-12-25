# Linux Guide (Wayland)

[简体中文](../LINUX.md) | **English**

Back to [Project Home](../../README.en.md) · [Windows Guide](WINDOWS.md) · [Android Guide](ANDROID.md) · [Custom Packs Guide](CUSTOM_PACKS.md)

---

## Compatibility

- Requires a Wayland compositor supporting `zwlr_layer_shell_v1` (tested with **Niri**, **Hyprland**, **Sway**, **River**, and other wlroots / Smithay compositors).
- Fullscreen auto-hide uses `zwlr_foreign_toplevel_manager_v1`.
- **Hybrid GPU dGPU protection**: Before querying NVIDIA temperatures, `/sys/bus/pci/devices/*/power/runtime_status` is checked; if the dGPU is `suspended`, NVML and NVIDIA hwmon queries are skipped so the dGPU is never woken up. Hardware monitoring can also be toggled off in Settings.

---

## Install & Update

### Option 1: Prebuilt Release

Download `hakimi-pet-linux-x86_64.tar.gz` (and `SHA256SUMS`) from [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest):

```bash
tar -xzf hakimi-pet-linux-x86_64.tar.gz -C ~/.local/bin
chmod +x ~/.local/bin/hakimi-pet
hakimi-pet start
hakimi-pet autostart enable   # Optional: writes ~/.config/autostart/hakimi-pet.desktop
hakimi-pet update             # Optional: SHA-256 verified self-update (--check to check only)
```

### Option 2: Build from Source

```bash
git clone https://github.com/DDG667/hakimi-pet.git
cd hakimi-pet
cargo build --release
install -Dm755 target/release/hakimi-pet ~/.local/bin/hakimi-pet
hakimi-pet start
```

### Optional Niri Keybind

Add to `binds { ... }` in `~/.config/niri/config.kdl`:

```kdl
Mod+Alt+H { spawn "hakimi-pet" "toggle"; }
```

---

## Interactions

| Action | Normal Mode | Stealth (Sleep) Mode |
| :--- | :--- | :--- |
| **Left short-click** | Poke combo with live GPU/CPU temp, RAM, active track, and boosted AI reaction chance | Silently ignored |
| **Left long-press (≥ 220ms)** | Switches to `drag` pose with velocity tilt via `zwp_relative_pointer_v1` (180Hz-synced) and saves position | Stays translucent `sleepy` (`0.36` default) and drags silently |
| **Right-click** | Opens the Tokyo Night Storm + Material 3 two-page control center (Quick Actions / Settings) | Immediately wakes from stealth mode |
| **Slider hover / drag** | Left-drag or scroll to adjust scale and opacity; persists on release | — |
| **Mouse wheel** | Passes through to windows below when over the pet/bubble; scrolls menus and AI dialog | — |

---

## Rendering, Media & Security

- **180Hz sub-pixel dragging**: `zwp_relative_pointer_v1` accumulates deltas in `f64` across `wl_surface::frame()` boundaries to avoid coordinate feedback jitter under `wp_viewporter` scaling.
- **Full-stack media detection**: Combines **D-Bus MPRIS** with **PipeWire/PulseAudio** (`pactl subscribe` + `pw-dump` fallback, filtering non-media streams) so `mpv` and non-MPRIS players also trigger the `music` pose.
- **Low footprint**: `tiny-skia` software rendering, lazy sprite decoding, cached bubble measurements, O(1) memory turn counts, Wayland SHM pool shrinking at `>= 4 MiB` back to `1 MiB`, `malloc_trim`, Fat LTO release builds, and lossless `oxipng` sprites (~24 MB RSS idle).
- **IPC & autostart hardening**: Uses Unix Socket + `flock` singleton IPC with `SO_PEERCRED` same-UID verification on every accepted connection. When `XDG_RUNTIME_DIR` is unavailable, runtime files fall back to a private `0700` owner-verified directory rather than shared `/tmp`. Autostart uses XDG `.desktop` entries (with legacy systemd unit cleanup).

---

## Zsh Terminal Hook

The hook is **strictly read-only** with respect to stdout/stderr — it only reads exit codes and command lines without wrapping commands.

Add to `~/.zshrc`:

```zsh
source /path/to/hakimi-pet/zsh/hakimi-roast.zsh
```

Highlights:
- Toggle anytime via `hakimi-roast off` / `on` / `status` (or from the right-click menu).
- Zero-network local rules for common failures (`exit 127` typos, `curl`, `git` conflicts, `pacman`/`paru`/`yay`/`db.lck`, `systemctl`, `docker.sock`, `ssh 255`, crashes, test failures).
- Uses `zsh/stat` mtime caching for zero-fork language reads; ignores benign `exit 1` from `grep`/`rg`/`diff`/`cmp`.
- Explicit `hakimi-fix` (`hfix`) and `hakimi-ask <question>` (`hask`) invoke LLM diagnostics (supports pipes like `cargo build 2>&1 | hakimi-fix` or clicking an error bubble for a multi-turn Markdown dialog).

```bash
export HAKIMI_LANG="en"                 # Optional: zh-CN / zh-TW / en / ja / auto
export HAKIMI_LONG_CMD_SEC=15           # Threshold (seconds) for long-command completion toast
export HAKIMI_ROAST_IGNORE="make foo"   # Space-separated command names to ignore
export HAKIMI_AI_API_KEY="sk-..."       # Highest priority; falls back to provider env vars
```

---

## CLI & Configuration

Config path: `~/.config/hakimi-pet/config.toml` (external packs: `~/.config/hakimi-pet/packs/`). Reload after manual edits with `hakimi-pet config reload`.

```bash
hakimi-pet start | stop | restart | toggle
hakimi-pet status [--json]
hakimi-pet reset
hakimi-pet mood <wink|stare|angry|sweat|sparkle|sleepy|peace|shock|paw|drag|laugh|music|think|shy|cry|yawn|love|coffee|thinking_drag>
hakimi-pet say "Hello!" sparkle 6
hakimi-pet stealth [on|off|toggle]
hakimi-pet pomodoro [start|stop|toggle|status] [minutes]
hakimi-pet autostart [enable|disable|status]
hakimi-pet pack list [--json] | use <id> | validate <path>
hakimi-pet update [--check]
hakimi-pet config [show|path|reset|reload|scale <0.6..1.8>|lang <zh-CN|zh-TW|en|ja|auto>]
hakimi-pet config ai [status|on|off|providers|provider <id>|format <auto|openai|openai-responses|anthropic|gemini|ollama>|model <name>|url <base_url>|key <key>|memory [...]|test]
hakimi-pet ask [--new] [--no-memory] [--no-pet] [--json] "<question>"
hakimi-pet diagnose [--cmd "<cmd>"] [--exit-code 1] [--err "<error>"] [--new] [--no-memory] [--no-pet] [--json] [note]
```

> Security note: `hakimi-pet config show` redacts `[ai].api_key` and URL secrets. Diagnostic prompts automatically scrub `Bearer`/`Basic` headers, URL credentials/query tokens, secret env assignments, and `--token`/`--password`/`--api-key` flags before contacting an LLM. Config and memory files are written with mode `0600` on Unix, and update staging directories are created atomically with `0700`.

### Example `config.toml`

```toml
language = "en"              # zh-CN | zh-TW | en | ja | auto
scale = 1.0                  # 0.6 ~ 1.8
normal_opacity = 1.0         # 0.40 ~ 1.00
stealth_opacity = 0.36       # 0.15 ~ 0.70
idle_sleep_sec = 180         # 30 ~ 3600
gpu_alert_temp = 80          # 55 ~ 105 (°C)
ram_alert_pct = 90           # 50 ~ 99 (%)
pomodoro_mins = 25           # 1 ~ 120
auto_hide_fullscreen = true  # Auto-hide on active fullscreen window
media_toast = true           # Track-change bubble toast
late_night_care = true       # Late-night reminder (00:30–05:00)
animations = true            # Breathing & squash/stretch animations
hw_monitor = true            # Hardware temperature/RAM polling
hw_poll_sec = 20             # 5 ~ 120
hw_alert_cooldown_sec = 600  # 60 ~ 3600
hw_gpu_alert = true
hw_ram_alert = true
custom_quips = []

[ai]
enabled = false
provider = "openai"
api_format = "auto"          # auto | openai | openai-responses | anthropic | gemini | ollama
base_url = "https://api.openai.com/v1"
api_key = ""
model = "gpt-4o-mini"
persona = ""
timeout_ms = 12000
cooldown_sec = 45
poke_chance = 0.35
persist_context = true       # Persist context to disk
memory_turns = 8             # 0 ~ 500
memory_unlimited = false
memory_context_chars = 48000 # 4000 ~ 512000
memory_summary_chars = 1600  # 400 ~ 32000
memory_compact_ratio = 80    # 50 ~ 100 (%)
memory_ttl_mins = 120        # 0 ~ 10080 (0 = never expire)
react_to_poke = true
react_to_media = true
react_to_alerts = true
react_to_pomodoro = true
react_to_late_night = true
```

---

## Troubleshooting

- **Pet not visible**: Ensure your compositor supports `zwlr_layer_shell_v1` and inspect `hakimi-pet status`.
- **Fullscreen behavior**: `auto_hide_fullscreen = true` requires `zwlr_foreign_toplevel_manager_v1`; setting it to `false` switches to `Layer::Overlay` so fullscreen apps do not cover the pet.
- **dGPU waking up**: Check `runtime_status` and `hw_monitor`; toggle off hardware monitoring in Settings if needed.
