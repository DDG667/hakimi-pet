<div align="center">

# 🐾 hakimi-pet

**Ultra-lightweight cross-platform transparent desktop pet · Native Rust core (Linux Wayland / Windows Win32 / Android)**

[简体中文](README.md) | **English**

[Linux Guide](docs/en/LINUX.md) · [Windows Guide](docs/en/WINDOWS.md) · [Android Guide](docs/en/ANDROID.md) · [Custom Packs Guide](docs/en/CUSTOM_PACKS.md)

<p>
  <a href="https://github.com/DDG667/hakimi-pet/releases/tag/v0.6.2">
    <img src="https://img.shields.io/badge/Release-v0.6.2-7aa2f7?style=for-the-badge" alt="Release v0.6.2" />
  </a>
  <a href="https://github.com/DDG667/hakimi-pet/actions/workflows/ci.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/DDG667/hakimi-pet/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=CI" alt="CI Status" />
  </a>
  <img src="https://img.shields.io/badge/Rust-2021-bb9af7?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/Platform-Wayland%20%7C%20Windows%20%7C%20Android-7dcfff?style=for-the-badge" alt="Platform" />
  <img src="https://img.shields.io/badge/i18n-简体%20%7C%20繁體%20%7C%20EN%20%7C%20日本語-9ece6a?style=for-the-badge" alt="i18n" />
</p>

<p>
  <img src="packs/hakimi/sprites/wink.png" width="84" alt="wink" />
  <img src="packs/hakimi/sprites/sparkle_2.png" width="84" alt="sparkle" />
  <img src="packs/hakimi/sprites/love.png" width="84" alt="love" />
  <img src="packs/hakimi/sprites/coffee.png" width="84" alt="coffee" />
  <img src="packs/hakimi/sprites/music.png" width="84" alt="music" />
  <img src="packs/hakimi/sprites/shy.png" width="84" alt="shy" />
</p>

</div>

---

## Documentation

- **[docs/en/LINUX.md](docs/en/LINUX.md)**: Wayland / Niri / Hyprland / Sway setup, Zsh terminal roast hook, MPRIS + PipeWire/Pulse media sync, hybrid dGPU protection, CLI, and `config.toml`.
- **[docs/en/WINDOWS.md](docs/en/WINDOWS.md)**: Windows 10/11 install, PowerShell hook, SMTC + WASAPI media sync, Registry autostart, Named Pipe IPC, DLL hardening, and updates.
- **[docs/en/ANDROID.md](docs/en/ANDROID.md)**: Android APK install & self-update, overlay permissions, dual-window click-through bubble overlay, `.zip` pack import, and local NDK/Gradle builds.
- **[docs/en/CUSTOM_PACKS.md](docs/en/CUSTOM_PACKS.md)**: Data-only custom persona and sprite pack spec (`pack.toml` / `persona.md` / `quips.toml` / `sprites/`), including an AI Agent prompt template.

---

## ✨ Core Features (Shared Across Platforms)

- **Lightweight native core**: Shared Rust state machine, config, i18n, pack validator, and AI memory engine; desktop uses `tiny-skia` + minimal `cosmic-text` software rendering (~24 MB RSS idle), and Android drives a thin Kotlin/Compose shell via a `cdylib` JNI bridge.
- **19 moods / 21 unified-style sprites**: Built-in Hakimi artwork with auto-discovery of `<mood>_2.png`..`<mood>_8.png` variants (including `thinking_drag` for dragging during AI thinking).
- **Focus-safe transparent stealth**: Never steals keyboard focus from active or fullscreen windows, supports `0.36` low-opacity sleepy stealth mode; desktop offers left-click pokes, long-press drag, and a right-click Material 3 two-page control center; Android uses a tight avatar hitbox + separate click-through speech-bubble overlay with tap, double-tap stealth toggle, and drag.
- **i18n & ambient awareness**: Built-in `zh-CN` / `zh-TW` / `en` / `ja` / `auto`; desktop adds media playback sync, Pomodoro timer, late-night care (`00:30–05:00`), hardware monitoring, and read-only Zsh / PowerShell terminal fail-roast hooks.
- **Verified updates & data-only packs**: Every platform strictly validates SHA-256 checksums (Android enforces bounded API responses, cross-host redirect header stripping, and total timeout budgets). External packs are strictly data-only (no scripts, no symlinks/FIFOs/path traversal, bounded ZIP extraction verified against declared `uncomp_size`). Desktop Unix Socket IPC enforces `SO_PEERCRED` same-UID verification; Windows loads system DLLs strictly from `System32`.

---

## 🎭 Mood & Pose Gallery

<table>
  <tr>
    <td align="center" width="20%"><img src="packs/hakimi/sprites/wink.png" width="60" alt="wink" /><br/><code>wink</code></td>
    <td align="center" width="20%"><img src="packs/hakimi/sprites/stare.png" width="60" alt="stare" /><br/><code>stare</code></td>
    <td align="center" width="20%"><img src="packs/hakimi/sprites/angry.png" width="60" alt="angry" /><br/><code>angry</code></td>
    <td align="center" width="20%"><img src="packs/hakimi/sprites/sweat.png" width="60" alt="sweat" /><br/><code>sweat</code> / <code>sweat_2</code></td>
    <td align="center" width="20%"><img src="packs/hakimi/sprites/sparkle.png" width="60" alt="sparkle" /><br/><code>sparkle</code> / <code>sparkle_2</code></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/sleepy.png" width="60" alt="sleepy" /><br/><code>sleepy</code></td>
    <td align="center"><img src="packs/hakimi/sprites/peace.png" width="60" alt="peace" /><br/><code>peace</code></td>
    <td align="center"><img src="packs/hakimi/sprites/shock.png" width="60" alt="shock" /><br/><code>shock</code></td>
    <td align="center"><img src="packs/hakimi/sprites/paw.png" width="60" alt="paw" /><br/><code>paw</code></td>
    <td align="center"><img src="packs/hakimi/sprites/drag.png" width="60" alt="drag" /><br/><code>drag</code></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/laugh.png" width="60" alt="laugh" /><br/><code>laugh</code></td>
    <td align="center"><img src="packs/hakimi/sprites/music.png" width="60" alt="music" /><br/><code>music</code></td>
    <td align="center"><img src="packs/hakimi/sprites/think.png" width="60" alt="think" /><br/><code>think</code></td>
    <td align="center"><img src="packs/hakimi/sprites/shy.png" width="60" alt="shy" /><br/><code>shy</code></td>
    <td align="center"><img src="packs/hakimi/sprites/cry.png" width="60" alt="cry" /><br/><code>cry</code></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/yawn.png" width="60" alt="yawn" /><br/><code>yawn</code></td>
    <td align="center"><img src="packs/hakimi/sprites/love.png" width="60" alt="love" /><br/><code>love</code></td>
    <td align="center"><img src="packs/hakimi/sprites/coffee.png" width="60" alt="coffee" /><br/><code>coffee</code></td>
    <td align="center"><img src="packs/hakimi/sprites/thinking_drag.png" width="60" alt="thinking_drag" /><br/><code>thinking_drag</code></td>
    <td align="center"><sub>19 moods<br/>21 built-in sprites</sub></td>
  </tr>
</table>

---

## 🤖 AI Companion

Ships with **22 built-in provider presets** (including OpenCode Go/Zen, OpenAI, DeepSeek, Gemini, Claude, Zhipu GLM, Kimi, Qwen/DashScope, MiniMax, local Ollama, LM Studio, `custom`, etc.) and **5 native protocols** (`openai`, `openai-responses`, `anthropic`, `gemini`, `ollama`, with `auto` detection):

- **Dual-scope multi-turn memory**: Ambient reactions (`ambient`) and chat/diagnostics (`chat`) are isolated per pack with sliding TTL, character budgets, rolling summaries, and `0600` permissions on Unix.
- **Opt-in by default**: Disabled out of the box with zero background overhead. Configure on desktop under **Right-click → Settings → AI Companion**, on Android under the **AI** tab (all 7 context/memory parameters exposed; About & Update live in the header `ⓘ` dialog), or from desktop shells with `hakimi-fix` (`hfix`) and `hakimi-ask` (`hask`). Common credentials/tokens are scrubbed before sending diagnostic prompts.

---

## 🎨 Custom Character Packs

Place external packs under `<config_dir>/packs/<id>/` (or import `.zip` directly on Android). Override sprites, persona, or quips individually; anything omitted falls back to built-in `hakimi`. See **[docs/en/CUSTOM_PACKS.md](docs/en/CUSTOM_PACKS.md)** for the full schema and AI Agent prompt template.

---

## 📦 Downloads & Repository Layout

Prebuilt binaries are published on **[GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest)** with `SHA256SUMS`:

- `hakimi-pet-linux-x86_64.tar.gz` — see [docs/en/LINUX.md](docs/en/LINUX.md)
- `hakimi-pet-windows-x86_64.zip` — see [docs/en/WINDOWS.md](docs/en/WINDOWS.md)
- `hakimi-pet-android-arm64-v8a.apk` — see [docs/en/ANDROID.md](docs/en/ANDROID.md)

```text
hakimi-pet/
├── src/          # Rust core: cli / core (pet, packs, ai, update) / render / platform (linux, windows, android)
├── android/      # Kotlin + Jetpack Compose overlay shell (dev.cplus.hakimi.pet)
├── packs/hakimi/ # Built-in default persona, quips, and 21 transparent PNG sprites (compile-time embedded)
├── docs/         # Chinese guides (docs/en/ contains English guides)
├── zsh/          # Linux Zsh fail-roast and long-command hook
├── powershell/   # Windows PowerShell hook
└── scripts/      # Sprite helper script (generate_sprites.py)
```

---

## 📄 License

Licensed under [LGPL-3.0-or-later](LICENSE).
