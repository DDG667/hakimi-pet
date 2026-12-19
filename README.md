# hakimi-pet

基于 **GTK4 + Gtk4LayerShell** 的 Wayland / Niri 透明哈基米桌宠，并与 **Zsh 智能终端翻车嘲讽钩子** 实时联动。

## 功能特性

- **9 套统一画风透明动作**（`sprites/`）：`wink`、`stare`、`angry`、`sweat`、`sparkle`、`sleepy`、`peace`、`shock`、`paw`
- **自主空闲状态机**：空闲时自然小幅切换姿势，3 分钟无互动自动进入打盹状态
- **气泡边缘自动防穿模**：靠顶时气泡自动翻转至头像下方，靠左时自动左对齐
- **鼠标交互**：
  - **左键短按**：随机毒舌吐槽并播报当前 GPU 温度 / 内存占用
  - **左键长按（≥220ms）拖动**：Wayland 帧同步丝滑拖动，自动持久化位置到 `~/.local/state/hakimi-pet-pos.json`
  - **右键（正常模式）**：打开暗紫透明快捷菜单（透明打盹模式 / 随机换动作 / 瞬移回右下角 / 下班退出）
  - **透明打盹模式（opacity 0.24）**：锁定 `sleepy` 闭眼睡姿且完全静音不弹窗，**仅响应左键长按拖动（拖动期间保持睡着）与右键一键唤醒**
  - **中键 / 点击气泡**：立刻隐藏当前气泡
- **Zsh 智能终端联动**（`zsh/hakimi-roast.zsh`）：结合命令语法与真实系统状态精准吐槽（`pacman` 忘加 `sudo` / `yay` 在 AUR / 真实 `db.lck` 检测 / `sudo paru` / `systemctl` / `cd` / `rm` / `pip` PEP 668 / `git` 等）

## 常用命令

```bash
hakimi-pet start | stop | restart | toggle | status
hakimi-pet reset                         # 瞬移回右下角默认位置
hakimi-pet mood peace                    # 切换表情 (wink/stare/angry/sweat/sparkle/sleepy/peace/shock/paw)
hakimi-pet say "台词内容" sparkle 6       # 弹出气泡并切换表情
hakimi-roast on | off | status           # Zsh 终端翻车嘲讽开关
```

## Niri 快捷键（可选）

在 `~/.config/niri/config.kdl` 的 `binds { ... }` 中添加：

```kdl
Mod+Alt+H { spawn "/home/CPlus/.local/bin/hakimi-pet" "toggle"; }
```

## 目录结构

```text
~/code/hakimi-pet/
├── pet.py                      # GTK4 + Gtk4LayerShell 桌宠主程序
├── bin/hakimi-pet              # CLI 控制脚本（软链至 ~/.local/bin/hakimi-pet）
├── zsh/hakimi-roast.zsh        # Zsh 智能嘲讽钩子（软链至 ~/.config/zsh/functions/hakimi-roast.zsh）
├── scripts/generate_sprites.py # 9 套透明表情生成脚本（读取本地 assets/raw/）
├── assets/raw/                 # 本地归档的 6 张原始高清底图（不进 Git）
└── sprites/                    # 9 套统一比例透明表情 PNG
```
