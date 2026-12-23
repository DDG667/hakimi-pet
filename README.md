<div align="center">

# 🐾 hakimi-pet

**超轻量跨平台透明桌宠 · 原生 Rust 核心（Linux Wayland / Windows Win32 / Android）**

融合 **Tokyo Night Storm + Material 3 Expressive 现代控制中心**，支持 **19 种心情 / 21 套立绘随机切换**、**180Hz 丝滑拖动**、**全栈媒体联动** 与 **Zsh / PowerShell 智能终端排错吐槽**。

<p>
  <a href="https://github.com/DDG667/hakimi-pet/releases/tag/v0.6.0">
    <img src="https://img.shields.io/badge/Release-v0.6.0-7aa2f7?style=for-the-badge" alt="Release v0.6.0" />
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

## ✨ 核心特性

- **极低资源占用**：单二进制原生编译（`tiny-skia` 软件渲染 + 精简 `cosmic-text` 字体加载），支持**立绘按需懒解码**、Lanczos3 缩放缓存、气泡/菜单位图缓存、Wayland SHM 缓冲池动态收缩 + `malloc_trim` 回收与动态精确唤醒定时器，Wayland/Niri 下待机内存约 **24 MB RSS**（私有匿名页约 8.5 MB）。
- **19 种心情 / 21 套立绘 & 随机变体池**：全部内嵌进二进制，支持外部 `sprites/` 热覆盖及 `<mood>_2.png`..`<mood>_8.png` 多变体自动发现与随机轮换（含 AI 思考拖拽专属 `thinking_drag` 立绘）。
- **180Hz 丝滑拖动与微动效**：
  - Linux 端通过 `zwp_relative_pointer_v1` 在 `f64` 精度下累加亚像素位移并同步 `wl_surface::frame()`，彻底消除 Niri 等 Wayland 合成器拖动时的反馈抖动。
  - **滚轮自动穿透**：鼠标停在桌宠本体/气泡上滑动滚轮时会自动穿透给下方窗口（菜单打开或可滚动 AI 对话框内仍正常响应滚轮）。
  - **支持拖动惯性倾斜**、切表情 Q 弹缩放、听歌节拍晃动及带指向小尾巴的淡入淡出气泡；**永不抢占当前窗口键盘焦点**，可见区域之外完全点击穿透。
- **Tokyo Night Storm + Material 3 双页右键控制中心**：
  - **快捷面板**：顶部实时 GPU/CPU 温度、内存与番茄钟胶囊 + 2×2 快捷瓷贴（透明打盹 / 随机动作 / 番茄钟 / 偏好设置）+ 终端吐槽开关 + 归位 / 下班按钮。
  - **设置页**：一键切换四语（`简体中文` / `繁體中文` / `English` / `日本語`），实时拖动或滚轮微调**缩放尺寸（0.6x–1.8x）**、**正常透明度**与**打盹透明度**，开关**全屏自动隐身**、**切歌播报**、**深夜催睡提醒**、**微动效**与**开机自启动**（实时读取并同步系统真实状态），并内置**硬件负载监控**（独立子页可调 GPU/内存阈值、采集间隔、预警冷却与独立提醒开关）以及 **关于（About）** 页（展示作者、仓库、当前版本与 **SHA-256 校验一键自动更新**），即时原子写入 `config.toml`。
- **全屏自动隐身 & 全栈媒体/硬件感知**：
  - Linux 通过 `zwlr_foreign_toplevel_manager_v1` 监听全屏游戏/视频，自动彻底隐藏并释放输入区域，退出全屏无感恢复。
  - Linux 联合监听 **D-Bus MPRIS** 与 **PipeWire/PulseAudio（`pactl subscribe` + `pw-dump` 兜底，自动过滤游戏音效与非媒体流）**，Windows 联合监听 **WinRT SMTC + WASAPI 活动音频会话（按媒体播放器/浏览器白名单过滤）**——`mpv` 等无 MPRIS/SMTC 的播放器也能自动戴耳机切入 `music` 摇摆，听歌时戳桌宠还有专属音乐互动语录。
  - **Markdown 多轮 AI 排错对话框**：支持标题、代码块、引用、粗体/斜体/行内代码/链接/列表渲染，拖动桌宠时对话框平滑跟随且不自动关闭，并内置「追问」抽屉（深入解释 / 替代方案 / 剪贴板追问 / 一键复制终端续聊）。
  - 零 Fork 读取 `/proc/meminfo`、`/sys/class/hwmon` 与动态加载 `libnvidia-ml.so.1`（混合显卡独显处于 `suspended` 状态时跳过 NVML 与 NVIDIA hwmon 查询，绝不唤醒独显；可在设置页一键关闭硬件监控）。
- **智能终端联动（Zsh / PowerShell）**：零 Fork 语言缓存、命令防误报过滤、常见拼写纠错、`curl`/Git 冲突/信号崩溃/单元测试精准排错，以及长耗时命令完工弹窗提醒。

---

## 🎭 表情与动作图鉴（19 种心情 / 21 套立绘）

<table>
  <tr>
    <td align="center" width="16%"><img src="packs/hakimi/sprites/wink.png" width="64" alt="wink" /><br/><code>wink</code><br/><sub>默认眨眼 / 待机</sub></td>
    <td align="center" width="16%"><img src="packs/hakimi/sprites/stare.png" width="64" alt="stare" /><br/><code>stare</code><br/><sub>死鱼眼盯人吐槽</sub></td>
    <td align="center" width="16%"><img src="packs/hakimi/sprites/angry.png" width="64" alt="angry" /><br/><code>angry</code><br/><sub>暴怒 / 连错 ≥3 次 / 高温</sub></td>
    <td align="center" width="16%"><img src="packs/hakimi/sprites/sweat.png" width="64" alt="sweat" /><br/><code>sweat</code><br/><sub>流汗无语（变体 1）</sub></td>
    <td align="center" width="16%"><img src="packs/hakimi/sprites/sweat_2.png" width="64" alt="sweat_2" /><br/><code>sweat_2</code><br/><sub>挠头苦笑（随机变体 2）</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/sparkle.png" width="64" alt="sparkle" /><br/><code>sparkle</code><br/><sub>星芒夸奖（变体 1）</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/sparkle_2.png" width="64" alt="sparkle_2" /><br/><code>sparkle_2</code><br/><sub>星星眼捧腮（随机变体 2）</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/sleepy.png" width="64" alt="sleepy" /><br/><code>sleepy</code><br/><sub>打盹 / 透明隐身锁定</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/peace.png" width="64" alt="peace" /><br/><code>peace</code><br/><sub>比耶 / 放下复位</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/shock.png" width="64" alt="shock" /><br/><code>shock</code><br/><sub>惊吓 / 崩溃信号</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/paw.png" width="64" alt="paw" /><br/><code>paw</code><br/><sub>举猫爪 / 唤醒打招呼</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/drag.png" width="64" alt="drag" /><br/><code>drag</code><br/><sub>拎着后颈皮拖动</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/laugh.png" width="64" alt="laugh" /><br/><code>laugh</code><br/><sub>偷笑 / exit 127 嘲讽</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/music.png" width="64" alt="music" /><br/><code>music</code><br/><sub>戴耳机随音乐摇摆</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/think.png" width="64" alt="think" /><br/><code>think</code><br/><sub>托腮思考 / git 提醒</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/shy.png" width="64" alt="shy" /><br/><code>shy</code><br/><sub>害羞戳手指 👉👈</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/cry.png" width="64" alt="cry" /><br/><code>cry</code><br/><sub>委屈泛泪 / 测试失败</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/yawn.png" width="64" alt="yawn" /><br/><code>yawn</code><br/><sub>捂嘴哈欠 / 深夜关怀</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/love.png" width="64" alt="love" /><br/><code>love</code><br/><sub>双手比心 / 番茄钟完成</sub></td>
    <td align="center"><img src="packs/hakimi/sprites/coffee.png" width="64" alt="coffee" /><br/><code>coffee</code><br/><sub>端热咖啡 / 长耗时完工</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="packs/hakimi/sprites/thinking_drag.png" width="64" alt="thinking_drag" /><br/><code>thinking_drag</code><br/><sub>AI 思考中拎起来拖动</sub></td>
  </tr>
</table>

> **自定义人设与图包**：内置默认哈基米位于 `packs/hakimi/` 并编译期嵌入二进制；外部图包放入 `<config_dir>/packs/<id>/` 即可局部覆盖立绘、台词与 AI 人设（缺失项自动回退内置默认包），详见 [docs/CUSTOM_PACKS.md](docs/CUSTOM_PACKS.md)。

---

## 🚀 快速安装与运行

### 方式一：直接下载预编译版本

前往 [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) 下载对应平台压缩包：

**Linux（x86_64 Wayland）：**

```bash
tar -xzf hakimi-pet-linux-x86_64.tar.gz -C ~/.local/bin
chmod +x ~/.local/bin/hakimi-pet
hakimi-pet start
hakimi-pet autostart enable   # 可选：写入 XDG 自启（~/.config/autostart/hakimi-pet.desktop）
hakimi-pet update             # 可选：检查并一键 SHA-256 校验自动更新（--check 仅检查）
```

**Windows（x86_64）：**

解压 `hakimi-pet-windows-x86_64.zip` 后将其目录加入 `PATH`（或直接双击运行）：

```powershell
.\hakimi-pet.exe start
.\hakimi-pet.exe autostart enable   # 可选：写入当前用户注册表自启
```

### 方式二：从源码编译安装

```bash
git clone https://github.com/DDG667/hakimi-pet.git
cd hakimi-pet
cargo build --release

# Linux 可安装到 PATH（Windows 为 .\target\release\hakimi-pet.exe）
install -Dm755 target/release/hakimi-pet ~/.local/bin/hakimi-pet
hakimi-pet start
```

### Android 客户端（`dev.cplus.hakimi.pet`）

Android 端采用 **Rust `cdylib` (`libhakimi_pet.so`) + Kotlin / Jetpack Compose 薄壳**，复用同一套状态机、AI 对话、记忆隔离与图包校验核心：

- **安装**：从 [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) 下载 `hakimi-pet-android-arm64-v8a.apk` 并安装（Android 8.0+ / `arm64-v8a`）。
- **权限说明**：
  - `SYSTEM_ALERT_WINDOW`（悬浮窗）：用于在其他应用上方显示桌宠，应用内提供一键跳转系统授权。
  - `FOREGROUND_SERVICE_SPECIAL_USE` + `POST_NOTIFICATIONS`：前台服务常驻通知，含快捷隐身/唤醒与停止按钮。
  - `RECEIVE_BOOT_COMPLETED`：可选开机自启（仅在用户开启且已授权悬浮窗时拉起）。
  - `REQUEST_INSTALL_PACKAGES`：可选应用内检查 GitHub Release 并通过 `FileProvider` 拉起系统安装器更新 APK（校验 SHA-256，不走二进制自替换；构建时传 `-PdisableSelfUpdate` 可关闭）。
- **外部图包导入**：在 **Packs** 标签页选择 `.zip` 图包即可自动校验（防 zip-slip / 路径穿越 / 符号链接 / PNG 尺寸限制）并导入 `<filesDir>/packs/<id>/`。
- **本地构建**：

```bash
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --lib
cd android && ./gradlew assembleDebug
```

> 说明：Android 端不包含终端 hook、MPRIS/SMTC 与硬件温度监控，专注悬浮宠、拖拽/戳一戳、AI 对话与自定义图包。

### Niri 快捷键（可选）

在 `~/.config/niri/config.kdl` 的 `binds { ... }` 中添加一键显隐/开关快捷键：

```kdl
Mod+Alt+H { spawn "hakimi-pet" "toggle"; }
```

---

## 🖱️ 交互操作速查

| 操作 | 正常模式 | 透明打盹（Stealth）模式 |
| :--- | :--- | :--- |
| **左键短按** | 戳猫吐槽（多阶段连戳：3连/4-5连/6-9连/10-14连/15+飞升 + 10/20/30/50/100 里程碑，不连续重复且连戳提升 AI 触发概率），播报实时温度、内存或当前曲目 | 静默忽略 |
| **左键长按（≥ 220ms）** | 切换 `drag` 拎颈动作并伴随速度倾斜，180Hz 丝滑拖动并保存位置 | 保持透明 `sleepy` 静默拖动位置 |
| **右键单击** | 弹出 Material 3 双页控制中心（快捷面板 / 设置页） | 立即唤醒并退出打盹模式 |
| **设置滑块悬停 / 拖动** | 左键拖动或鼠标滚轮微调缩放与透明度，松手自动保存 | — |
| **Windows 头像 `Ctrl + 滚轮`** | 快速调整宠物整体缩放尺寸（0.6x–1.8x） | — |

---

## 🐚 终端联动（Zsh & PowerShell）

终端钩子**完全只读**命令退出码与命令行本身，绝不包装或拦截标准输出/错误流。

### 启用方式

- **Zsh（Linux）**：在 `~/.zshrc` 中引入 [zsh/hakimi-roast.zsh](zsh/hakimi-roast.zsh)：

```zsh
source /path/to/hakimi-pet/zsh/hakimi-roast.zsh
```

- **PowerShell（Windows）**：在 `$PROFILE` 中引入 [powershell/hakimi-roast.ps1](powershell/hakimi-roast.ps1)：

```powershell
. "C:\path\to\hakimi-pet\powershell\hakimi-roast.ps1"
```

### 亮点能力与可调环境变量

- **开关管理**：终端随时执行 `hakimi-roast off` / `on` / `status`（也可在右键菜单一键切换）。
- **零延迟排错 + 按需 AI 深度诊断**：日常命令失败保持零网络、本地毫秒级诊断；只有当你显式敲 `hakimi-fix`（简写 `hfix`）或 `hakimi-ask <问题>`（简写 `hask`）时才调用 LLM，请求期间桌宠先切 `think` 思考状态，随后终端打印完整解答、桌宠弹出 18 表情联动气泡；也支持通过管道传入完整错误日志（如 `cargo build 2>&1 | hakimi-fix`）。
- **零 Fork 与防误报（Zsh）**：通过 `zsh/stat` 缓存 `config.toml` mtime 实现零子进程语言解析；自动忽略 `grep`/`rg`/`diff`/`cmp` 正常未匹配时的 `exit 1` 以及 `test`/`[`/`false`；支持剥离 `env`/`timeout`/`sudo -E`/代理/独显包装前缀并展开 1 层 `alias`；连错计数 120 秒无新错误自动清零。
- **高频排错覆盖（四语同步）**：`exit 127` 拼写纠错建议（如 `gti → git`、`cagro → cargo`）、崩溃信号（`139 SIGSEGV`、`137 SIGKILL`、`134 SIGABRT`、`124 timeout`）、`curl` 错误码（6/7/22/28/35/60）、`git` 冲突状态检测（`MERGE_HEAD`/`rebase-merge`）、Arch `pacman`/`paru`/`yay`/`db.lck`、`systemctl` 给出具体 `journalctl -xeu` 命令、`docker.sock` 权限与守护状态检查、`ssh 255`、单元测试失败区分等。

```bash
export HAKIMI_LANG="zh-CN"              # 可选：zh-CN / zh-TW / en / ja / auto
export HAKIMI_LONG_CMD_SEC=15           # 非交互长耗时命令完工提醒阈值（秒）
export HAKIMI_ROAST_IGNORE="make foo"   # 空格分隔的免吐槽命令名
export HAKIMI_AI_API_KEY="sk-..."       # 最高优先级；未设时按当前服务商回退对应环境变量（如 OPENAI_API_KEY / DEEPSEEK_API_KEY 等）
```

---

## 🤖 AI 灵动陪伴与按需排错

内置 **22 个主流服务商与订阅端点预设** 及 **5 种原生模型端点协议**（默认关闭且零多余后台消耗）：

- **5 种协议自动识别或手动切换**：`openai`（Chat Completions，兼容 Azure `api-key` 与 OpenRouter 请求头）、`openai-responses`（Responses API）、`anthropic`（Claude Messages API，自动识别 `/anthropic` 兼容地址）、`gemini`（Google Gemini 原生 REST API，密钥走 `x-goog-api-key` 请求头）、`ollama`（本地 `/api/chat`）。
- **22 个内置预设（含编程订阅 Plan）**：**OpenCode Go**、**OpenCode Zen**（自动附带 `x-opencode-session` / `x-opencode-request` 会话路由头，并按模型自动分流 OpenAI Chat / Responses / Anthropic / Gemini 端点）、**智谱 Coding Plan**、**百炼 Coding Plan**、**Kimi Coding**、MiniMax、OpenAI、DeepSeek、Gemini、Claude、OpenRouter、GitHub Models、硅基流动、智谱 GLM、Kimi、通义千问、火山方舟、xAI Grok、Groq、Ollama 本地、LM Studio、自定义中转（`custom`）。
- **连续多轮上下文记忆**：桌面日常陪伴（`ambient`）与终端问答/排错（`chat`）各自采用**滑动活跃 TTL + 字符预算窗口 + 滚动摘要**（默认 8 轮 / 48,000 字符预算 / 120 分钟无活动过期，支持最高 500 轮或无限制，Unix 权限 `0600`）：淘汰的早期轮次会自动折叠成可读摘要附加在系统提示词末尾（不破坏前缀缓存），日常连戳自动去重以免挤掉切歌/告警记忆，弹窗内追问自带独立会话历史（即使 `memory_turns = 0` 也可连贯追问），点击不同目录/命令的报错气泡还会自动隔离旧话题；支持 `config ai memory clear [chat|ambient]` 按作用域清空。
- **右键直接配置**：打开 `右键 → 偏好设置`，点击「🤖 AI 灵动陪伴」左侧区域即可进入 **AI 灵动伴侣设置页**（右侧开关独立启停）：
  - **三套一键直选列表**：点开即可直接选择 **服务商（双列 22 项）**、**协议格式（6 项含端点说明）**、**推荐模型（支持右上角「粘贴」剪贴板自定义模型名）**；鼠标滚轮悬停在对应行时仍可快速上下切换。
  - **「📋 粘贴 Key/URL」**：自动识别剪贴板中的 `http(s)://...` 端点地址或单行 API Key 并保存（Unix 自动设 `0600` 权限）。
  - **「测试」**：一键发起实时连通性测试并在桌宠气泡显示结果或具体报错。
  - **滑块、触发器与记忆管理**：直接调节戳宠 AI 概率、全局冷却，以及戳宠/切歌/告警/番茄/深夜 5 个独立开关；内置**记忆管理子面板**，可按预设调节轮数（`0`–`256` / `∞`）、上下文预算（`12k`–`512k`）、摘要上限（`800`–`32k`）与压缩占比（`60%`–`100%`），并提供带二次确认的一键清空记忆。
- **按需终端问答 & 排错**：
  - **点击报错气泡一键求助 AI**：终端命令翻车弹出吐槽气泡后，直接左键点击气泡即可调用 AI 分析报错原因与修复命令（即使关闭了日常自动 AI 陪伴也可用，结果会同步写入终端 `chat` 记忆；「点击气泡让 AI 帮你排错」提示仅在首次可见报错时展示一次，后续保持气泡清爽但依然可点击）；诊断完成后会弹出**可滚动的 AI 排错方案对话框**，提供 **📋 复制方案** 与 **关闭** 按钮（支持滚轮浏览长方案）。
  - `hakimi-fix` / `hfix`：针对上一条失败命令向 AI 询问根因与修复命令（支持追加说明或管道日志）。
  - `hakimi-ask <问题>` / `hask <问题>`：直接向桌宠提问并支持 stdin 上下文（如 `git diff | hask 帮我检查改动`）。

---

## ⌨️ CLI 命令参考

```bash
hakimi-pet start | stop | restart | toggle
hakimi-pet status [--json]
hakimi-pet reset
hakimi-pet mood <wink|stare|angry|sweat|sparkle|sleepy|peace|shock|paw|drag|laugh|music|think|shy|cry|yawn|love|coffee>
hakimi-pet say "台词内容" sparkle 6
hakimi-pet stealth [on|off|toggle]
hakimi-pet pomodoro [start|stop|toggle|status] [分钟数]
hakimi-pet autostart [enable|disable|status]
hakimi-pet pack list [--json]
hakimi-pet pack use <id>
hakimi-pet pack validate <path>
hakimi-pet update
hakimi-pet config [show|path|reset|reload|scale <0.6..1.8>|lang <zh-CN|zh-TW|en|ja|auto>]
hakimi-pet config ai [status|on|off|providers|provider <id>|format <auto|openai|openai-responses|anthropic|gemini|ollama>|model <name>|url <base_url>|key <key>|memory [status|<0..500|unlimited>|turns <0..500|unlimited>|context <4000..512000>|summary <400..32000>|ratio <50..100>|ttl <mins>|clear [chat|ambient|all]]|test]
hakimi-pet ask [--new] [--no-memory] [--no-pet] [--json] "<问题>"
hakimi-pet diagnose [--cmd "<命令>"] [--exit-code 1] [--err "<报错>"] [--new] [--no-memory] [--no-pet] [--json] [补充说明]
```

> 安全提示：`hakimi-pet config show` 会自动将 `[ai].api_key` 脱敏显示为 `***`，并对 `base_url` 中的密钥参数脱敏。

---

## ⚙️ 配置文件（`config.toml`）

配置文件会在首次修改设置时自动生成，也可手动编辑后执行 `hakimi-pet config reload` 热重载：
- **Linux**: `~/.config/hakimi-pet/config.toml`
- **Windows**: `%LOCALAPPDATA%\hakimi-pet\config.toml`

```toml
language = "zh-CN"          # 界面语言: zh-CN | zh-TW | en | ja | auto
scale = 1.0                 # 宠物缩放倍率: 0.6 ~ 1.8
normal_opacity = 1.0        # 正常模式透明度: 0.40 ~ 1.00
stealth_opacity = 0.36      # 透明打盹透明度: 0.15 ~ 0.70
idle_sleep_sec = 180        # 无交互自动打盹时间（秒）: 30 ~ 3600
gpu_alert_temp = 80         # GPU 高温预警阈值（°C）: 55 ~ 105
ram_alert_pct = 90          # 内存高占用预警阈值（%）: 50 ~ 99
pomodoro_mins = 25          # 默认番茄钟时长（分钟）: 1 ~ 120
auto_hide_fullscreen = true # 检测到全屏窗口时自动隐藏
media_toast = true          # 切歌时弹出气泡播报
late_night_care = true      # 深夜 00:30-05:00 催睡提醒
animations = true           # 弹性微动效（切动作 Q 弹 / 摇摆 / 气泡渐隐）
hw_monitor = true           # 开启 CPU/GPU/内存硬件监控与高温高占用预警
hw_poll_sec = 20            # 硬件采集间隔（秒）: 5 ~ 120
hw_alert_cooldown_sec = 600 # 高温/高内存预警冷却（秒）: 60 ~ 3600
hw_gpu_alert = true         # 开启 GPU 高温弹窗预警
hw_ram_alert = true         # 开启内存高占用弹窗预警
custom_quips = []           # 自定义戳宠随机台词数组，例如 ["写完代码喝口水，喵~"]

[ai]
enabled = false                         # 是否开启日常灵动陪伴（按需 ask/diagnose 只要配好接口即可用）
provider = "openai"                     # 22 种预设 ID（opencode-go/opencode-zen/zhipu-coding/dashscope-coding/kimi-coding/openai/deepseek/ollama/custom 等）
api_format = "auto"                     # auto | openai | openai-responses | anthropic | gemini | ollama
base_url = "https://api.openai.com/v1"  # 任意端点地址（如 Gemini/Claude/DeepSeek/Ollama/Azure/中转）
api_key = ""                            # 建议优先用环境变量或右键粘贴（Unix 保存自动设 0600 权限）
model = "gpt-4o-mini"                   # 模型名
persona = ""                            # 自定义人设（留空使用内置紫发猫耳少女哈基米人设）
timeout_ms = 12000                      # 请求超时（毫秒）: 2000 ~ 60000
cooldown_sec = 45                       # 日常 AI 触发全局冷却（秒）: 10 ~ 600
poke_chance = 0.35                      # 戳宠触发 AI 吐槽概率: 0.0 ~ 1.0
memory_turns = 8                        # 连续上下文记忆轮数: 0 ~ 500（0 关闭）
memory_unlimited = false                # true 时不限轮数，改按上下文字符预算比例自动压缩
memory_context_chars = 48000            # 上下文字符预算: 4000 ~ 512000（ambient 自动按 1/4 缩放）
memory_summary_chars = 1600             # 滚动摘要字符上限: 400 ~ 32000
memory_compact_ratio = 80               # 触发自动压缩的上下文占比（%）: 50 ~ 100
memory_ttl_mins = 120                   # 记忆过期时间（分钟）: 0 ~ 10080（0 永不过期）
react_to_poke = true                    # 允许左键戳宠触发 AI
react_to_media = true                   # 允许切歌冒泡触发 AI
react_to_alerts = true                  # 允许高温/高内存警告触发 AI
react_to_pomodoro = true                # 允许番茄钟结束触发 AI
react_to_late_night = true              # 允许深夜关怀触发 AI
```

---

## 🏗️ 项目架构与平台兼容性

```text
hakimi-pet/
├── src/
│   ├── cli/         # CLI 子命令拆分 (config_cmd.rs / ai_cmd.rs) 与管道 stdin 处理
│   ├── core/        # 状态机 (pet/)、图包系统 (packs/)、AI 接口与记忆 (ai/)、自动更新 (update/)、配置 (config.rs)、i18n、IPC 协议、19 种心情与台词
│   ├── render/      # tiny-skia + 精简 cosmic-text 渲染器 (text/)、懒加载立绘缓存、Tokyo Night M3 卡片
│   └── platform/
│       ├── linux/   # Wayland Layer-Shell (Niri/Hyprland/Sway)、MPRIS + PipeWire/Pulse、NVML/hwmon、XDG 自启
│       ├── windows/ # Win32 UpdateLayeredWindow、系统托盘、SMTC + WASAPI、Named Pipe、注册表自启
│       └── android/ # Android JNI 桥接 (cdylib) 与无桌面依赖状态封装
├── android/         # Kotlin + Jetpack Compose 悬浮窗壳层 (dev.cplus.hakimi.pet)
├── packs/hakimi/    # 内置默认人设、台词表与 21 套透明立绘 PNG（编译期嵌入）
├── docs/            # CUSTOM_PACKS.md 自定义人设与图包规范
├── zsh/             # Zsh 终端翻车嘲讽 & 长耗时提醒钩子
├── powershell/      # Windows PowerShell 终端联动钩子
└── scripts/         # 立绘批处理与抠图合成脚本 (generate_sprites.py)
```

- **Linux Wayland**：需要合成器支持 `zwlr_layer_shell_v1`（已适配 **Niri**、**Hyprland**、**Sway**、**River** 等主流 wlroots/Smithay 合成器）；全屏自动隐身依赖 `zwlr_foreign_toplevel_manager_v1`。
- **Windows**：支持 Windows 10 / 11（Per-Monitor V2 DPI 感知、`WS_EX_NOACTIVATE` 无焦点穿透）。
- **混合显卡**：Linux 采集 NVIDIA 温度前会检查 `/sys/bus/pci/devices/*/power/runtime_status`，独显处于 `suspended` 状态时自动跳过 NVML 与 NVIDIA hwmon 查询；Windows 端 NVML 初始化失败后支持自动重试。
