# Windows 平台指南（Win32）

**简体中文** | [English](en/WINDOWS.md)

返回 [项目主页](../README.md) · [Linux 指南](LINUX.md) · [Android 指南](ANDROID.md) · [自定义图包指南](CUSTOM_PACKS.md)

---

## 兼容性

- 支持 **Windows 10 / 11**（x86_64）。
- Per-Monitor V2 DPI 感知、`UpdateLayeredWindow` 真透明叠加与 `WS_EX_NOACTIVATE` 无焦点穿透。
- 内置系统托盘图标、Named Pipe IPC 与当前用户注册表自启动。

---

## 安装与更新

### 方式一：下载预编译 Release

前往 [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) 下载 `hakimi-pet-windows-x86_64.zip`（及 `SHA256SUMS`），解压后加入 `PATH` 或直接双击运行：

```powershell
.\hakimi-pet.exe start
.\hakimi-pet.exe autostart enable   # 写入当前用户注册表自启
.\hakimi-pet.exe update             # 检查并一键 SHA-256 校验自动更新（--check 仅检查）
```

### 方式二：从源码编译

```powershell
git clone https://github.com/DDG667/hakimi-pet.git
cd hakimi-pet
cargo build --release
.\target\release\hakimi-pet.exe start
```

---

## 交互操作速查

| 操作 | 正常模式 | 透明打盹（Stealth）模式 |
| :--- | :--- | :--- |
| **左键短按** | 戳猫吐槽（多阶段连戳 + 实时温度/内存/当前曲目 + 提升 AI 触发概率） | 静默忽略 |
| **左键长按（≥ 220ms）** | 切换 `drag` 拎颈动作并伴随速度倾斜，平滑拖动并保存位置 | 保持透明 `sleepy`（默认 `0.36`）静默拖动 |
| **右键单击** | 弹出 Material 3 双页控制中心（快捷面板 / 偏好设置） | 立即唤醒并退出打盹模式 |
| **头像上 `Ctrl + 滚轮`** | 快速调整宠物整体缩放倍率（`0.6x–1.8x`） | — |
| **设置滑块悬停 / 拖动** | 左键拖动或滚轮微调缩放与透明度，松手自动保存 | — |

---

## 媒体联动与硬件监控

- **SMTC + WASAPI**：联合监听 **WinRT SMTC** 与 **WASAPI** 活动音频会话（按媒体播放器/浏览器白名单过滤），无 SMTC 的播放器同样自动触发 `music` 摇摆。
- **硬件监控与安全加固**：使用 `GlobalMemoryStatusEx` 与 `cfgmgr32.dll` / `nvml.dll` 动态加载读取内存与 NVIDIA 温度；`v0.6.2` 强制通过 `LOAD_LIBRARY_SEARCH_SYSTEM32` 仅从系统目录加载 DLL，防止便携版目录劫持；NVML 初始化失败后支持自动重试。
- **渲染性能优化**：`WinApp` 复用 GDI 内存 DC 与 `DIBSection`（仅在窗口尺寸变化时重建），减少逐帧内核对象分配与页错误。

---

## PowerShell 终端联动钩子

在 `$PROFILE` 中引入 [powershell/hakimi-roast.ps1](../powershell/hakimi-roast.ps1)：

```powershell
. "C:\path\to\hakimi-pet\powershell\hakimi-roast.ps1"
```

钩子只读退出码与命令行，绝不劫持 stdout / stderr。支持：

- `hakimi-roast off` / `on` / `status`
- `hakimi-fix`（`hfix`）与 `hakimi-ask`（`hask`）按需 AI 排错（支持管道与左键点击报错气泡弹出 Markdown 对话框）
- 环境变量：`HAKIMI_LANG`、`HAKIMI_LONG_CMD_SEC`、`HAKIMI_ROAST_IGNORE`、`HAKIMI_AI_API_KEY`
- `v0.6.2` 修复：空回车不再重复触发上一次失败的吐槽与连错计数（严格校验 `$isNewCmd`）。

---

## CLI 与配置文件

- **配置文件**：`%LOCALAPPDATA%\hakimi-pet\config.toml`（字段与默认值同 [Linux 指南](LINUX.md#configtoml-示例)）。
- **外部图包目录**：`%APPDATA%\hakimi-pet\packs\`（若未设置则遵循 `config_dir()`）。
- **CLI 命令**：与 [Linux 指南](LINUX.md#cli-与配置文件) 一致（使用 `.\hakimi-pet.exe` 调用）。
- **安全提示**：`hakimi-pet.exe config show` 会自动脱敏 `[ai].api_key` 与 `base_url` 中的密钥参数。
