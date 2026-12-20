# hakimi-pet

基于 **Rust + 原生 Wayland Layer-Shell（Linux / Niri）与 Win32 Layered Window（Windows）** 的超轻量透明哈基米桌宠，融合 **Tokyo Night Storm + Material 3 Expressive 现代交互卡片**，并与 **Zsh / PowerShell 智能终端翻车嘲讽钩子** 实时联动。

## 核心特性

- **极低资源占用**：单二进制原生编译（`tiny-skia` + 精简字体加载 `cosmic-text`），精灵图按需懒解码与 Lanczos3 缩放缓存 + 气泡/菜单位图缓存 + 动态精确唤醒定时器。
- **18 种心情 / 20 套统一画风透明动作**（`sprites/`，内嵌二进制且支持热覆盖与多变体随机切换）：`wink`、`stare`、`angry`、`sweat`（含 2 套随机变体）、`sparkle`（含 2 套随机变体）、`sleepy`、`peace`、`shock`、`paw`、`drag`、`laugh`、`music`、`think`、`shy`、`cry`、`yawn`、`love`、`coffee`；另支持在 `sprites/` 下放置 `<mood>_2.png`..`<mood>_8.png` 自动扩充随机变体池。
- **180Hz 丝滑拖动 & 物理微动效**：
  - Linux 端使用 `zwp_relative_pointer_v1` 累加亚像素位移并同步 `wl_surface::frame()`，消除 Niri 拖动微抖；支持拖动惯性倾斜、切表情 Q 弹缩放、听歌节拍晃动及气泡指向小尾巴淡入淡出。
- **Tokyo Night + Material 3 双页右键控制中心**：
  - **快捷面板**：顶部实时温度/内存/番茄钟状态胶囊 + 2×2 快捷瓷贴（透明打盹 / 随机换动作 / 番茄钟 / 偏好设置）+ 终端吐槽开关 + 归位 / 下班按钮。
  - **内置设置页**：实时拖动滑块调节**缩放尺寸（0.6x–1.8x）**、**正常透明度**、**打盹透明度**，**一键切换多语言（简体中文 / 繁體中文 / English / 日本語）**，以及**全屏自动隐身**、**切歌气泡播报**、**深夜催睡提醒**、**弹性微动效**开关，自动保存至 `~/.config/hakimi-pet/config.toml`（Windows 为 `%LOCALAPPDATA%\hakimi-pet\config.toml`）。
  - 鼠标悬停设置滑块支持滚轮微调；Windows 端支持悬停头像 `Ctrl + 滚轮` 快速缩放。
- **全屏自动隐身 & 全栈媒体/硬件联动**：
  - Linux 通过 `zwlr_foreign_toplevel_manager_v1` 检测全屏游戏/视频自动隐身并完全穿透点击，退出全屏自动恢复。
  - Linux 联合监听 **D-Bus MPRIS** 与 **PipeWire/PulseAudio 音频流（`pactl subscribe` + `pw-dump` 兜底）**，Windows 联合监听 **WinRT SMTC + WASAPI 活动音频会话**，`mpv` 等无 MPRIS/SMTC 的本地播放器同样自动戴耳机切换 `music` 动作。
  - 零 Fork 读取 `/proc/meminfo`、`/sys/class/hwmon` 与 `libnvidia-ml.so.1`（混合显卡独显休眠时绝不唤醒）。
- **终端联动（Zsh / PowerShell）**：支持零 Fork 语言解析、127 拼写纠错建议、信号崩溃（SIGSEGV/SIGKILL/SIGABRT/timeout）、`curl` 错误码、Git 冲突与 Arch/Docker/SSH/单元测试精准排错（四语全覆盖）、防误报过滤（`grep`/`rg` 无匹配忽略）、连错暴怒升级，以及**长耗时命令完工提醒**（默认 `HAKIMI_LONG_CMD_SEC=15`）。

## 构建与常用命令

```bash
cargo build --release
```

```bash
hakimi-pet start | stop | restart | toggle
hakimi-pet status [--json]
hakimi-pet reset
hakimi-pet mood music
hakimi-pet say "台词内容" sparkle 6
hakimi-pet stealth [on|off|toggle]
hakimi-pet pomodoro [start|stop|toggle|status] [分钟数]
hakimi-pet autostart [enable|disable|status]
hakimi-pet config [show|path|reset|reload|scale <0.6..1.8>|lang <zh-CN|zh-TW|en|ja|auto>]
hakimi-roast on | off | status
```

## Windows 适配

在 Windows 上安装 Rust 工具链后编译运行（内含系统托盘图标、WinRT SMTC 媒体监听与 Named Pipe IPC）：

```powershell
cargo build --release
.\target\release\hakimi-pet.exe start
```

PowerShell 终端钩子可在 `$PROFILE` 中引入 [powershell/hakimi-roast.ps1](powershell/hakimi-roast.ps1)。

## Niri 快捷键（可选）

在 `~/.config/niri/config.kdl` 的 `binds { ... }` 中添加：

```kdl
Mod+Alt+H { spawn "hakimi-pet" "toggle"; }
```
