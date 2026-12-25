<div align="center">

# 🐾 hakimi-pet

**超轻量跨平台透明桌宠 · 原生 Rust 核心（Linux Wayland / Windows Win32 / Android）**

**简体中文** | [English](README.en.md)

[Linux 指南](docs/LINUX.md) · [Windows 指南](docs/WINDOWS.md) · [Android 指南](docs/ANDROID.md) · [自定义图包指南](docs/CUSTOM_PACKS.md)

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

## 平台文档入口

- **[docs/LINUX.md](docs/LINUX.md)**：Wayland / Niri / Hyprland / Sway 安装、Zsh 终端排错钩子、MPRIS + PipeWire/Pulse 媒体联动、混合显卡 dGPU 防护、CLI 与 `config.toml`。
- **[docs/WINDOWS.md](docs/WINDOWS.md)**：Windows 10/11 安装、PowerShell 终端钩子、SMTC + WASAPI 媒体联动、注册表自启动、Named Pipe IPC 与更新。
- **[docs/ANDROID.md](docs/ANDROID.md)**：Android APK 安装与自更新、悬浮窗权限、最小热区 + 独立可穿透文字气泡叠加层、`.zip` 图包导入与本地 NDK/Gradle 构建。
- **[docs/CUSTOM_PACKS.md](docs/CUSTOM_PACKS.md)**：纯数据自定义人设与图包规范（`pack.toml` / `persona.md` / `quips.toml` / `sprites/`）。

---

## ✨ 核心特性（三端共享）

- **轻量原生核心**：共享 Rust 状态机、配置、i18n、图包校验与 AI 对话记忆核心；桌面端采用 `tiny-skia` + 精简 `cosmic-text` 软件渲染（待机约 24 MB RSS），Android 端通过 `cdylib` JNI 驱动 Kotlin/Compose 薄壳。
- **19 种心情 / 21 套统一立绘**：内置默认哈基米立绘并支持 `<mood>_2.png`..`<mood>_8.png` 多变体随机切换（含 AI 思考拖拽专属 `thinking_drag`）。
- **透明隐身与无焦点干扰**：永不抢占当前窗口键盘焦点，支持 `0.36` 低透明度打盹隐身模式；桌面端保留左键单击气泡吐槽、长按拖拽与右键 Material 3 双页控制中心，Android 端采用紧贴立绘的最小触控热区 + 独立系统级透传文字气泡悬浮窗，支持戳一戳、双击切换隐身与拖拽。
- **多语言与全栈感知**：内置 `zh-CN` / `zh-TW` / `en` / `ja` 四语与 `auto` 跟随系统；桌面端额外提供媒体播放联动、番茄钟、深夜关怀（`00:30–05:00`）、硬件负载监控及 Zsh / PowerShell 智能终端排错吐槽。
- **安全可验证更新与纯数据图包**：各端更新均经 SHA-256 严格校验（Android 端支持有界响应、跨主机重定向剥离请求头与总超时预算）；外部图包为纯数据（禁止脚本执行、禁止 symlink / FIFO / 路径穿越，ZIP 解压严格按实际输出字节与声明大小校验）；桌面端 Unix Socket IPC 强制 `SO_PEERCRED` 同 UID 验证，Windows 系统 DLL 锁定 `System32` 加载。

---

## 🎭 表情与动作图鉴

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
    <td align="center"><sub>共 19 心情<br/>21 套内置立绘</sub></td>
  </tr>
</table>

---

## 🤖 AI 灵动陪伴

内置 **22 个主流服务商与订阅预设**（含 OpenCode Go/Zen、OpenAI、DeepSeek、Gemini、Claude、智谱、Kimi、通义千问、MiniMax、Ollama 本地、LM Studio、`custom` 等）及 **5 种原生协议**（`openai`、`openai-responses`、`anthropic`、`gemini`、`ollama`，支持 `auto` 自动识别）：

- **双作用域多轮记忆**：日常陪伴（`ambient`）与对话/排错（`chat`）各自按图包隔离，支持滑动 TTL、字符预算与滚动摘要（Unix 自动 `0600` 权限）。
- **开箱即用**：默认关闭，零额外后台消耗；桌面端可在 **右键 → 偏好设置 → AI 灵动陪伴** 中配置，Android 端可在 **AI** 标签页配置（含全部 7 项上下文与记忆参数，关于与检查更新已移至顶部标题栏 `ⓘ` 弹窗），桌面终端还支持 `hakimi-fix`（`hfix`）与 `hakimi-ask`（`hask`）按需排错，送出诊断前自动脱敏常见密钥与令牌。

---

## 🎨 自定义人设与图包

外部图包放入各平台 `<config_dir>/packs/<id>/`（或 Android 端通过 `.zip` 一键导入），可只覆盖立绘、人设或台词，缺失项自动回退至内置 `hakimi` 默认包。完整规范与 AI Agent 生成模板见 **[docs/CUSTOM_PACKS.md](docs/CUSTOM_PACKS.md)**。

---

## 📦 下载与目录结构

预编译产物请前往 **[GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest)**（附 `SHA256SUMS` 校验文件）：

- `hakimi-pet-linux-x86_64.tar.gz` — 详见 [docs/LINUX.md](docs/LINUX.md)
- `hakimi-pet-windows-x86_64.zip` — 详见 [docs/WINDOWS.md](docs/WINDOWS.md)
- `hakimi-pet-android-arm64-v8a.apk` — 详见 [docs/ANDROID.md](docs/ANDROID.md)

```text
hakimi-pet/
├── src/          # Rust 核心：cli / core (pet, packs, ai, update) / render / platform (linux, windows, android)
├── android/      # Kotlin + Jetpack Compose 悬浮窗壳层 (dev.cplus.hakimi.pet)
├── packs/hakimi/ # 内置默认人设、台词表与 21 套透明立绘 PNG（编译期嵌入）
├── docs/         # 中文文档（docs/en/ 为对应英文文档）
├── zsh/          # Linux Zsh 终端排错与长耗时提醒钩子
├── powershell/   # Windows PowerShell 终端联动钩子
└── scripts/      # 立绘批处理脚本 (generate_sprites.py)
```

---

## 📄 License

Licensed under [LGPL-3.0-or-later](LICENSE).
