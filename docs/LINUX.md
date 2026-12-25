# Linux 平台指南（Wayland）

**简体中文** | [English](en/LINUX.md)

返回 [项目主页](../README.md) · [Windows 指南](WINDOWS.md) · [Android 指南](ANDROID.md) · [自定义图包指南](CUSTOM_PACKS.md)

---

## 兼容性

- 需要支持 `zwlr_layer_shell_v1` 的 Wayland 合成器（已适配 **Niri**、**Hyprland**、**Sway**、**River** 等主流 wlroots / Smithay 合成器）。
- 全屏自动隐身依赖 `zwlr_foreign_toplevel_manager_v1`。
- **混合显卡 dGPU 防护**：采集 NVIDIA 温度前会检查 `/sys/bus/pci/devices/*/power/runtime_status`，独显处于 `suspended` 状态时自动跳过 NVML 与 NVIDIA hwmon 查询，绝不唤醒独显；也可在设置页一键关闭硬件监控。

---

## 安装与更新

### 方式一：下载预编译 Release

前往 [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) 下载 `hakimi-pet-linux-x86_64.tar.gz`（及 `SHA256SUMS`）：

```bash
tar -xzf hakimi-pet-linux-x86_64.tar.gz -C ~/.local/bin
chmod +x ~/.local/bin/hakimi-pet
hakimi-pet start
hakimi-pet autostart enable   # 可选：写入 ~/.config/autostart/hakimi-pet.desktop
hakimi-pet update             # 可选：检查并一键 SHA-256 校验自动更新（--check 仅检查）
```

### 方式二：从源码编译

```bash
git clone https://github.com/DDG667/hakimi-pet.git
cd hakimi-pet
cargo build --release
install -Dm755 target/release/hakimi-pet ~/.local/bin/hakimi-pet
hakimi-pet start
```

### Niri 快捷键（可选）

在 `~/.config/niri/config.kdl` 的 `binds { ... }` 中添加：

```kdl
Mod+Alt+H { spawn "hakimi-pet" "toggle"; }
```

---

## 交互操作速查

| 操作 | 正常模式 | 透明打盹（Stealth）模式 |
| :--- | :--- | :--- |
| **左键短按** | 戳猫吐槽（多阶段连戳 + 实时温度/内存/当前曲目 + 提升 AI 触发概率） | 静默忽略 |
| **左键长按（≥ 220ms）** | 切换 `drag` 拎颈动作并伴随速度倾斜，通过 `zwp_relative_pointer_v1` 180Hz 丝滑拖动并保存位置 | 保持透明 `sleepy`（默认 `0.36`）静默拖动 |
| **右键单击** | 弹出 Tokyo Night Storm + Material 3 双页控制中心（快捷面板 / 偏好设置） | 立即唤醒并退出打盹模式 |
| **设置滑块悬停 / 拖动** | 左键拖动或滚轮微调缩放与透明度，松手自动保存 | — |
| **鼠标滚轮** | 悬停在宠物/气泡上自动穿透给下方窗口；菜单或可滚动 AI 对话框内正常滚动 | — |

---

## 媒体联动与渲染特性

- **180Hz 亚像素拖动**：`zwp_relative_pointer_v1` 在 `f64` 精度下累加位移并同步 `wl_surface::frame()`，避免 `wp_viewporter` 缩放下产生坐标反馈抖动。
- **全栈媒体感知**：联合监听 **D-Bus MPRIS** 与 **PipeWire/PulseAudio**（`pactl subscribe` + `pw-dump` 兜底，自动过滤非媒体流），`mpv` 等无 MPRIS 的播放器同样触发 `music` 摇摆。
- **低内存占用**：`tiny-skia` 软件渲染、立绘懒解码、气泡测量缓存、O(1) 记忆轮数统计、Wayland SHM 缓冲池在 `>= 4 MiB` 时自动收缩回 `1 MiB` 以及 `malloc_trim`，待机约 24 MB RSS；`v0.6.2` 启用 Release Fat LTO 与 `oxipng` 无损立绘压缩。
- **自启动与 IPC 安全**：使用 Unix Socket + `flock` 单例 IPC，服务端对每个连接执行 `SO_PEERCRED` 同 UID 校验；当 `XDG_RUNTIME_DIR` 不可用时自动退回受 `0700` 权限与属主校验的私有目录（绝不直接绑定到共享 `/tmp`）。使用 XDG `.desktop` 自启动（自动清理旧版 systemd unit）。

---

## Zsh 终端排错钩子

钩子 **完全只读** 命令退出码与命令行本身，绝不包装或拦截 stdout / stderr。

在 `~/.zshrc` 中引入 [zsh/hakimi-roast.zsh](../zsh/hakimi-roast.zsh)：

```zsh
source /path/to/hakimi-pet/zsh/hakimi-roast.zsh
```

亮点特性：

- 随时通过 `hakimi-roast off` / `on` / `status` 切换（右键菜单也可一键开关）。
- 日常失败零网络毫秒级本地排错（`exit 127` 拼写纠错、`curl`、`git` 冲突、`pacman`/`paru`/`yay`/`db.lck`、`systemctl`、`docker.sock`、`ssh 255`、崩溃信号与单元测试失败）。
- 通过 `zsh/stat` 缓存 `config.toml` mtime 实现零 Fork 语言读取；自动忽略 `grep`/`rg`/`diff`/`cmp` 正常未匹配时的 `exit 1`。
- 显式执行 `hakimi-fix`（`hfix`）或 `hakimi-ask <问题>`（`hask`）可调用 LLM 深度诊断，也支持管道（如 `cargo build 2>&1 | hakimi-fix`）或直接左键点击报错气泡弹出 Markdown 多轮排错对话框。

```bash
export HAKIMI_LANG="zh-CN"              # 可选：zh-CN / zh-TW / en / ja / auto
export HAKIMI_LONG_CMD_SEC=15           # 非交互长耗时命令完工提醒阈值（秒）
export HAKIMI_ROAST_IGNORE="make foo"   # 空格分隔的免吐槽命令名
export HAKIMI_AI_API_KEY="sk-..."       # 最高优先级；未设时回退服务商环境变量
```

---

## CLI 与配置文件

配置文件路径：`~/.config/hakimi-pet/config.toml`（外部图包目录：`~/.config/hakimi-pet/packs/`）。修改后可执行 `hakimi-pet config reload` 热重载。

```bash
hakimi-pet start | stop | restart | toggle
hakimi-pet status [--json]
hakimi-pet reset
hakimi-pet mood <wink|stare|angry|sweat|sparkle|sleepy|peace|shock|paw|drag|laugh|music|think|shy|cry|yawn|love|coffee|thinking_drag>
hakimi-pet say "台词内容" sparkle 6
hakimi-pet stealth [on|off|toggle]
hakimi-pet pomodoro [start|stop|toggle|status] [分钟数]
hakimi-pet autostart [enable|disable|status]
hakimi-pet pack list [--json] | use <id> | validate <path>
hakimi-pet update [--check]
hakimi-pet config [show|path|reset|reload|scale <0.6..1.8>|lang <zh-CN|zh-TW|en|ja|auto>]
hakimi-pet config ai [status|on|off|providers|provider <id>|format <auto|openai|openai-responses|anthropic|gemini|ollama>|model <name>|url <base_url>|key <key>|memory [...]|test]
hakimi-pet ask [--new] [--no-memory] [--no-pet] [--json] "<问题>"
hakimi-pet diagnose [--cmd "<命令>"] [--exit-code 1] [--err "<报错>"] [--new] [--no-memory] [--no-pet] [--json] [补充说明]
```

> 安全提示：`hakimi-pet config show` 会自动脱敏 `[ai].api_key` 与 `base_url` 中的密钥参数；AI 诊断 prompt 会自动脱敏常见 `Bearer`/`Basic`、URL 凭证、环境变量密钥与 `--token`/`--password` 等参数；AI 记忆与含密钥配置在 Unix 上自动设为 `0600` 权限，更新暂存目录以原子 `0700` 创建。

### `config.toml` 示例

```toml
language = "zh-CN"          # zh-CN | zh-TW | en | ja | auto
scale = 1.0                 # 0.6 ~ 1.8
normal_opacity = 1.0        # 0.40 ~ 1.00
stealth_opacity = 0.36      # 0.15 ~ 0.70
idle_sleep_sec = 180        # 30 ~ 3600
gpu_alert_temp = 80         # 55 ~ 105 (°C)
ram_alert_pct = 90          # 50 ~ 99 (%)
pomodoro_mins = 25          # 1 ~ 120
auto_hide_fullscreen = true # 检测到全屏窗口自动隐藏
media_toast = true          # 切歌气泡播报
late_night_care = true      # 深夜 00:30-05:00 催睡提醒
animations = true           # 弹性微动效
hw_monitor = true           # 硬件监控与预警
hw_poll_sec = 20            # 5 ~ 120
hw_alert_cooldown_sec = 600 # 60 ~ 3600
hw_gpu_alert = true
hw_ram_alert = true
custom_quips = []

[ai]
enabled = false
provider = "openai"
api_format = "auto"         # auto | openai | openai-responses | anthropic | gemini | ollama
base_url = "https://api.openai.com/v1"
api_key = ""
model = "gpt-4o-mini"
persona = ""
timeout_ms = 12000
cooldown_sec = 45
poke_chance = 0.35
persist_context = true      # 是否落盘持久化上下文
memory_turns = 8            # 0 ~ 500
memory_unlimited = false
memory_context_chars = 48000 # 4000 ~ 512000
memory_summary_chars = 1600  # 400 ~ 32000
memory_compact_ratio = 80    # 50 ~ 100 (%)
memory_ttl_mins = 120        # 0 ~ 10080 (0 = 永不过期)
react_to_poke = true
react_to_media = true
react_to_alerts = true
react_to_pomodoro = true
react_to_late_night = true
```

---

## 常见问题排查

- **看不到桌宠**：确认合成器支持 `zwlr_layer_shell_v1`，执行 `hakimi-pet status` 检查进程与 IPC 状态。
- **全屏游戏/视频遮挡或未隐藏**：开启 `auto_hide_fullscreen = true` 时需合成器支持 `zwlr_foreign_toplevel_manager_v1`；设为 `false` 会自动切换到 `Layer::Overlay` 置顶显示。
- **独显被唤醒**：确认 `hw_monitor` 或 `runtime_status` 正常；必要时可在设置页关闭硬件监控。
