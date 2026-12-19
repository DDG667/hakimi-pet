# hakimi-pet

基于 **GTK4 + Gtk4LayerShell** 的 Wayland / Niri 透明哈基米桌宠，并与 **Zsh 终端翻车嘲讽钩子** 实时联动。

## 功能特性

- **6 套表情素材**（`sprites/`）：`wink`、`stare`、`angry`、`sweat`、`sparkle`、`sleepy`
- **不抢焦点透明浮层**：锁定 `KEYBOARD_MODE_NONE`，不影响游戏与窗口切换
- **鼠标交互**：
  - **左键短按**：随机毒舌吐槽并播报当前 GPU 温度 / 内存占用
  - **左键长按（≥300ms）拖动**：自由移动到屏幕任意位置，自动持久化保存到 `~/.local/state/hakimi-pet-pos.json`
  - **右键**：切换半透明打盹（`sleepy`）模式
  - **中键 / 点击气泡**：立刻隐藏当前气泡
- **Zsh 终端联动**（`zsh/hakimi-roast.zsh`）：命令返回非零状态时自动按错误类型和连败次数切换表情并弹窗嘲讽，修复后切 `sparkle` 夸奖
- **自动状态巡检**：检测战雷（`aces`）启动、GPU ≥80°C、内存 ≥90%

## 常用命令

```bash
hakimi-pet start | stop | restart | toggle | status
hakimi-pet reset                         # 瞬移回右下角默认位置
hakimi-pet mood angry                    # 切换表情 (wink/stare/angry/sweat/sparkle/sleepy)
hakimi-pet say "台词内容" sparkle 6       # 弹出气泡并切换表情
hakimi-roast on | off | status           # Zsh 终端翻车嘲讽开关
```

## 目录结构

```text
~/code/hakimi-pet/
├── pet.py                      # GTK4 + Gtk4LayerShell 桌宠主程序
├── bin/hakimi-pet              # CLI 控制脚本（软链至 ~/.local/bin/hakimi-pet）
├── zsh/hakimi-roast.zsh        # Zsh 嘲讽钩子（软链至 ~/.config/zsh/functions/hakimi-roast.zsh）
├── scripts/generate_sprites.py # 6 套透明表情生成脚本
└── sprites/                    # 6 套高清透明表情 PNG
```
