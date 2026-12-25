# 自定义人设与图包指南（Custom Character Packs）

**简体中文** | [English](en/CUSTOM_PACKS.md)

返回 [项目主页](../README.md) · [Linux 指南](LINUX.md) · [Windows 指南](WINDOWS.md) · [Android 指南](ANDROID.md)

`hakimi-pet` 支持 **「内置默认哈基米兜底 + 外部 `packs/<id>/` 局部覆盖」** 的纯数据角色包机制。你可以只替换立绘、只替换人设/台词，或者同时替换两者；缺失的表情图或台词分类会自动逐项回退到内置 `hakimi` 默认包。

> 安全原则：图包为**纯数据**（`TOML` / `Markdown` / `PNG`），**零脚本执行**。所有菜单、按钮、系统报错文案均由程序 `i18n` 管理，图包仅控制角色语气、台词与立绘。

---

## 一、人类快速上手指南

### 1. 目录结构

```text
<packs_dir>/<id>/
├── pack.toml        # 必需：图包元数据与相对路径声明
├── persona.md       # 可选：AI 系统人设提示词（纯文本 / Markdown）
├── quips.toml       # 可选：角色台词表（纯数据 TOML）
└── sprites/         # 可选：透明 RGBA PNG 立绘目录（支持局部覆盖）
    ├── wink.png
    ├── sweat.png
    ├── sweat_2.png  # 可选随机变体：_2.png .. _8.png
    └── ...
```

### 2. 放置路径（各平台）

| 平台 | 外部图包根目录 `<packs_dir>` |
| :--- | :--- |
| **Linux** | `${XDG_CONFIG_HOME:-~/.config}/hakimi-pet/packs/` |
| **Windows** | `%APPDATA%\hakimi-pet\packs\`（若未设置则遵循程序 `config_dir()`） |
| **Android** | `<app filesDir>/packs/`（由 Android 壳层注入的 `config_dir()`） |

例如，一个 `id = "shiba"` 的图包应放在 `<packs_dir>/shiba/pack.toml`。**目录名必须与 `pack.toml` 中的 `id` 完全一致**，且外部图包**不允许**使用保留默认 ID `hakimi`。

### 3. 推荐图片规格

- **推荐尺寸**：`260×260` 像素，正方形画布
- **格式**：标准 RGBA `PNG`（透明背景，已去白边/杂边）
- **体积上限**：单张 `<= 2 MiB`（`2,097,152` 字节）
- **尺寸上限**：宽高均需 `<= 1024×1024` 像素
- **随机变体**：同一表情可放入 `<mood>.png` 以及 `<mood>_2.png` … `<mood>_8.png`，程序会自动加入该心情的随机轮换池。

### 4. CLI 校验与切换命令

```bash
# 列出内置与外部已发现图包（含校验状态）
hakimi-pet pack list
hakimi-pet pack list --json

# 仅校验指定目录（CI 或 AI Agent 自检用；校验失败返回非零退出码）
hakimi-pet pack validate ~/.config/hakimi-pet/packs/shiba

# 校验并切换激活图包（运行中会自动通过 IPC 原子热重载）
hakimi-pet pack use shiba

# 切回内置默认哈基米
hakimi-pet pack use hakimi
```

也可以在桌面端 **右键 → 设置 → 🎭 角色与图包** 页面中直接选择图包、点击 **重载**，或二次确认 **重置当前角色记忆**。

### 5. AI 记忆隔离与升级兼容

- 默认包 `hakimi` **继续无缝使用原有记忆文件**（Linux: `hakimi-ai-<scope>.json`，Windows: `ai-<scope>.json`），升级不会丢失历史记忆。
- 其他自定义图包使用独立目录隔离记忆：`<state_dir>/memories/<pack_id>/`，避免切换角色时旧记忆串戏。

### 6. 常见问题（FAQ）

- **只想改人设文字、不换图片可以吗？**
  可以。省略 `sprites_dir` 或保持 `sprites/` 为空即可，所有 19 种表情会自动回退到内置哈基米。
- **只画了 `wink.png` 和 `drag.png` 可以吗？**
  可以。程序会用你的自定义图片覆盖这两个心情，其余 17 种自动回退到内置哈基米，并在校验输出里给出 warning。
- **切换到一个已删除或损坏的外部图包会崩溃吗？**
  不会。热重载先在临时对象完整校验，失败时保留旧包不动；启动时若配置的目标包已缺失或损坏，会自动回退到 `hakimi` 并记录警告。
- **为什么提示 `external packs cannot use reserved default id "hakimi"`？**
  为避免调试困惑与覆盖内置兜底资源，外部包禁止使用 `id = "hakimi"`，请改用其他小写 ID（如 `hakimi-alt`）。

---

## 二、面向 AI Agent 的契约与一键生成模板

### 1. `pack.toml` Schema（纯数据，禁止未知字段）

| 字段 | 类型 | 必填 | 约束说明 |
| :--- | :--- | :--- | :--- |
| `schema_version` | integer | 是 | 固定为 `1` |
| `id` | string | 是 | 匹配 `^[a-z0-9_-]{1,48}$`，禁用 Windows 保留名（`con`/`prn`/`aux`/`nul`/`com1-9`/`lpt1-9`），外部包禁止为 `"hakimi"` |
| `name` | string | 是 | 展示名称，非空 |
| `author` | string | 否 | 作者名 |
| `version` | string | 否 | 版本字符串（推荐 SemVer，如 `"1.0.0"`） |
| `description` | string | 否 | 简介 |
| `persona` | string | 否 | 相对路径（如 `"persona.md"`），文件 `<= 32 KiB`，UTF-8 非空 |
| `quips` | string | 否 | 相对路径（如 `"quips.toml"`），文件 `<= 256 KiB`，UTF-8 合法 TOML |
| `sprites_dir` | string | 否 | 相对目录路径（如 `"sprites"`）；允许目录缺失（全回退内置图） |
| `recommended_size` | integer | 否 | `64..=1024`，推荐 `260` |

### 2. `persona.md` 格式

支持按语言分区（标题可选 `## zh-CN`、`## zh-TW`、`## en`、`## ja`、`## default`）；如果不写任何语言标题，整篇非空 Markdown 会作为所有语言的默认人设。

### 3. `quips.toml` Schema（纯数据，禁止未知字段）

支持顶层默认字段，也支持按语言分节 `[zh-CN]`、`[zh-TW]`、`[en]`、`[ja]`。所有单条文本非空且 `<= 240` 字符。

| 字段 | 类型 | 占位符（纯字符串替换） | 说明 |
| :--- | :--- | :--- | :--- |
| `welcome` | string | 无 | 启动问候语 |
| `wake` | string | 无 | 从透明休眠唤醒时台词 |
| `pomo_done` | string | 无 | 番茄钟结束提示 |
| `late_night` | string[] | `{hour:02}` `{min:02}` `{hour}` `{min}` | 深夜关怀（`00:30–05:00`）随机台词 |
| `drag_drop` | `Array<{ mood, text }>` | 无 | 拖拽放下后随机台词 |
| `poke` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | 左键短戳（常规） |
| `poke_streak` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | 连戳（`streak >= 3`） |
| `poke_media` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | 播放媒体/听歌时戳击 |

### 4. 全部 19 种有效 `Mood` 枚举与精灵文件名

所有 `quips.toml` 中的 `mood` 值与 `sprites/<mood>.png` 文件名均必须严格取自以下集合（定义于 `src/core/mood.rs`）：

| Mood / `mood` 值 | 主文件名 | 可选随机变体 | 默认语义 |
| :--- | :--- | :--- | :--- |
| `wink` | `wink.png` | `wink_2.png`…`wink_8.png` | 默认眨眼 / 待机 |
| `stare` | `stare.png` | `stare_2.png`…`stare_8.png` | 死鱼眼盯人吐槽 |
| `angry` | `angry.png` | `angry_2.png`…`angry_8.png` | 生气 / 高温警报 |
| `sweat` | `sweat.png` | `sweat_2.png`…`sweat_8.png` | 流汗无语（内置含 2 张） |
| `sparkle` | `sparkle.png` | `sparkle_2.png`…`sparkle_8.png` | 星芒开心（内置含 2 张） |
| `sleepy` | `sleepy.png` | `sleepy_2.png`…`sleepy_8.png` | 打盹 / 透明隐身锁定 |
| `peace` | `peace.png` | `peace_2.png`…`peace_8.png` | 比耶 / 放下复位 |
| `shock` | `shock.png` | `shock_2.png`…`shock_8.png` | 惊吓 |
| `paw` | `paw.png` | `paw_2.png`…`paw_8.png` | 举爪 / 唤醒打招呼 |
| `drag` | `drag.png` | `drag_2.png`…`drag_8.png` | 常规拖拽中 |
| `laugh` | `laugh.png` | `laugh_2.png`…`laugh_8.png` | 偷笑 / 嘲讽 |
| `music` | `music.png` | `music_2.png`…`music_8.png` | 播放媒体 / 听歌摇摆 |
| `think` | `think.png` | `think_2.png`…`think_8.png` | 思考 |
| `shy` | `shy.png` | `shy_2.png`…`shy_8.png` | 害羞 |
| `cry` | `cry.png` | `cry_2.png`…`cry_8.png` | 委屈泛泪 |
| `yawn` | `yawn.png` | `yawn_2.png`…`yawn_8.png` | 哈欠 / 深夜关怀 |
| `love` | `love.png` | `love_2.png`…`love_8.png` | 比心 / 喜爱 |
| `coffee` | `coffee.png` | `coffee_2.png`…`coffee_8.png` | 咖啡 / 长耗时完工 |
| `thinking_drag` | `thinking_drag.png` | `thinking_drag_2.png`…`thinking_drag_8.png` | AI 思考中拖拽 |

### 5. 安全校验清单（`pack validate` 强制执行）

- 纯数据，无任何脚本/模板代码/命令字段。
- 禁止绝对路径、反斜杠 `\`、盘符前缀、`..` 路径穿越、控制字符。
- 禁止任何符号链接与非常规文件（包根目录、`pack.toml`、`persona.md`、`quips.toml`、`sprites/`、`.zip` 及内部文件均使用 `O_NOFOLLOW | O_NONBLOCK` 打开并复核元数据以防 FIFO 阻塞与 TOCTOU）。
- ZIP 导入自动兼容 Windows 反斜杠目录条目、跳过 macOS `__MACOSX/` 元数据、校验实际解压字节与声明的 `uncomp_size` 一致，并在 Android 端自动清理残留 `.backup-*` / `.import-*` 目录。
- PNG 必须含合法 8 字节文件头魔数 `\x89PNG\r\n\x1a\n`、单文件 `<= 2 MiB`、解码宽高 `1..=1024`（列表发现使用轻量头校验，校验/导入/加载时执行完整解码）。
- `pack.toml`、`quips.toml` 启用 `deny_unknown_fields`，拒绝拼写错误的未知键。

### 6. 一键复制给 AI Agent 的生成 Prompt 模板

```text
请为桌面宠 hakimi-pet 生成一个符合规范的自定义角色图包。

【角色设定】
- 包 ID（小写字母/数字/_/-，1~48位，不能是 hakimi）：<填入 id，例如 shiba>
- 角色名称：<填入名称，例如 柴犬阿柴>
- 性格/口癖/风格：<填入人设描述>
- 目标语言：<例如 zh-CN / en / ja，可多语言>
- 输出目录：<例如 ~/.config/hakimi-pet/packs/shiba>

【严格契约】
1. 仅生成纯数据文件：pack.toml、persona.md、quips.toml（以及可选的 sprites/*.png）。严禁包含任何脚本或未知 TOML 字段。
2. pack.toml 必须包含：schema_version = 1、id（与目录名完全一致且非 "hakimi"）、name、author、version、description、persona = "persona.md"、quips = "quips.toml"、sprites_dir = "sprites"、recommended_size = 260。
3. 所有路径必须是使用 "/" 的相对路径，禁止绝对路径、".." 和符号链接。
4. persona.md 按 ## zh-CN / ## zh-TW / ## en / ## ja 分节（至少覆盖目标语言）。
5. quips.toml 中每个 mood 只能取自：
   wink, stare, angry, sweat, sparkle, sleepy, peace, shock, paw, drag,
   laugh, music, think, shy, cry, yawn, love, coffee, thinking_drag
   单条文本非空且 <= 240 字符；late_night 支持 {hour:02}:{min:02}，poke 系列支持 {streak}、{daily}、{track}。
6. 若生成或放入 PNG：必须为透明背景 RGBA PNG，推荐 260x260 去白边，单文件 <= 2 MiB，尺寸 <= 1024x1024，文件名格式为 <mood>.png 或 <mood>_2.png.._8.png。若暂不提供图片，留空或省略 sprites/ 即可（缺失心情自动回退到内置哈基米）。

【验收】
生成完成后，请执行：
  hakimi-pet pack validate <输出目录>
若报错请全部修复直至退出码为 0，然后告诉我如何用 `hakimi-pet pack use <id>` 切换启用。
```
