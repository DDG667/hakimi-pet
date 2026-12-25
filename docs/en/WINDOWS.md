# Windows Guide (Win32)

[简体中文](../WINDOWS.md) | **English**

Back to [Project Home](../../README.en.md) · [Linux Guide](LINUX.md) · [Android Guide](ANDROID.md) · [Custom Packs Guide](CUSTOM_PACKS.md)

---

## Compatibility

- Supports **Windows 10 / 11** (`x86_64`).
- Per-Monitor V2 DPI awareness, truly transparent `UpdateLayeredWindow` rendering, and `WS_EX_NOACTIVATE` focus-safe overlay.
- Built-in system tray icon, Named Pipe IPC, and current-user Registry autostart.

---

## Install & Update

### Option 1: Prebuilt Release

Download `hakimi-pet-windows-x86_64.zip` (and `SHA256SUMS`) from [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest), extract it, add to `PATH` or run directly:

```powershell
.\hakimi-pet.exe start
.\hakimi-pet.exe autostart enable   # Adds current-user Registry Run entry
.\hakimi-pet.exe update             # SHA-256 verified self-update (--check to check only)
```

### Option 2: Build from Source

```powershell
git clone https://github.com/DDG667/hakimi-pet.git
cd hakimi-pet
cargo build --release
.\target\release\hakimi-pet.exe start
```

---

## Interactions

| Action | Normal Mode | Stealth (Sleep) Mode |
| :--- | :--- | :--- |
| **Left short-click** | Poke combo with live GPU/CPU temp, RAM, active track, and boosted AI reaction chance | Silently ignored |
| **Left long-press (≥ 220ms)** | Switches to `drag` pose with velocity tilt, drags smoothly, and saves position | Stays translucent `sleepy` (`0.36` default) and drags silently |
| **Right-click** | Opens the Material 3 two-page control center (Quick Actions / Settings) | Immediately wakes from stealth mode |
| **`Ctrl + Wheel` on avatar** | Adjusts overall pet scale (`0.6x–1.8x`) | — |
| **Slider hover / drag** | Left-drag or scroll to adjust scale and opacity; persists on release | — |

---

## Media Sync, Hardware Monitoring & Performance

- **SMTC + WASAPI**: Combines **WinRT SMTC** and **WASAPI** active audio session monitoring (filtered by media player / browser allowlist) so non-SMTC players still trigger the `music` pose.
- **Hardware monitoring & DLL hardening**: Reads RAM via `GlobalMemoryStatusEx` and NVIDIA temperatures via `cfgmgr32.dll` / `nvml.dll`. Starting in `v0.6.2`, both DLLs are loaded strictly with `LOAD_LIBRARY_SEARCH_SYSTEM32` to prevent DLL search-order hijacking in portable directories, with automatic retry after transient NVML initialization failures.
- **Rendering optimization**: `WinApp` caches and reuses its GDI memory DC and `DIBSection` (recreating only when window dimensions change), eliminating per-frame kernel object allocation and page faults.

---

## PowerShell Terminal Hook

Dot-source [powershell/hakimi-roast.ps1](../../powershell/hakimi-roast.ps1) in your `$PROFILE`:

```powershell
. "C:\path\to\hakimi-pet\powershell\hakimi-roast.ps1"
```

The hook only reads exit codes and command history and never wraps stdout/stderr:
- `hakimi-roast off` / `on` / `status`
- `hakimi-fix` (`hfix`) and `hakimi-ask` (`hask`) for on-demand AI troubleshooting (supports pipes and clicking error bubbles to open the Markdown dialog)
- Environment variables: `HAKIMI_LANG`, `HAKIMI_LONG_CMD_SEC`, `HAKIMI_ROAST_IGNORE`, `HAKIMI_AI_API_KEY`
- `v0.6.2` fix: pressing Enter on an empty prompt no longer re-triggers the previous error roast or increments fail streaks (`$isNewCmd` guard).

---

## CLI & Configuration

- **Config file**: `%LOCALAPPDATA%\hakimi-pet\config.toml` (schema and defaults match the [Linux Guide](LINUX.md#example-configtoml)).
- **External packs directory**: `%APPDATA%\hakimi-pet\packs\` (falls back to `config_dir()`).
- **CLI**: Same commands as the [Linux Guide](LINUX.md#cli--configuration) via `.\hakimi-pet.exe`.
- **Security note**: `hakimi-pet.exe config show` redacts `[ai].api_key` and URL secrets, and diagnostic prompts scrub common credentials before calling an LLM.
