# Custom Character Packs Guide

[简体中文](../CUSTOM_PACKS.md) | **English**

Back to [Project Home](../../README.en.md) · [Linux Guide](LINUX.md) · [Windows Guide](WINDOWS.md) · [Android Guide](ANDROID.md)

`hakimi-pet` supports **data-only external packs** (`packs/<id>/`) layered on top of the built-in `hakimi` fallback. You can replace only sprites, only persona/quips, or everything; missing moods or lines automatically fall back to built-in `hakimi`.

> Security rule: Packs are strictly **data-only** (`TOML` / `Markdown` / `PNG`) with **zero script execution**. UI chrome and system messages remain owned by app `i18n`.

---

## Part 1: Quick Start

### 1. Directory Layout

```text
<packs_dir>/<id>/
├── pack.toml        # Required: pack metadata and relative paths
├── persona.md       # Optional: AI system persona prompt (Markdown / plain text)
├── quips.toml       # Optional: dialogue lines (data-only TOML)
└── sprites/         # Optional: transparent RGBA PNG sprites (partial overrides allowed)
    ├── wink.png
    ├── sweat.png
    ├── sweat_2.png  # Optional random variants: _2.png .. _8.png
    └── ...
```

### 2. Platform Pack Roots

| Platform | External Packs Root `<packs_dir>` |
| :--- | :--- |
| **Linux** | `${XDG_CONFIG_HOME:-~/.config}/hakimi-pet/packs/` |
| **Windows** | `%APPDATA%\hakimi-pet\packs\` (or `config_dir()`) |
| **Android** | `<app filesDir>/packs/` |

The directory name **must match** `id` in `pack.toml`, and external packs **cannot** use the reserved built-in ID `hakimi`.

### 3. Sprite Specs

- **Recommended size**: `260×260` px square canvas
- **Format**: standard transparent RGBA `PNG` (defringed)
- **File size limit**: `<= 2 MiB` (`2,097,152` bytes) per PNG
- **Dimension limit**: `1..=1024` px width and height
- **Random variants**: add `<mood>_2.png` through `<mood>_8.png` next to `<mood>.png` to include them in the random rotation pool.

### 4. CLI Validation & Switching

```bash
# List built-in and discovered external packs
hakimi-pet pack list
hakimi-pet pack list --json

# Validate a pack directory (non-zero exit code on failure)
hakimi-pet pack validate ~/.config/hakimi-pet/packs/shiba

# Validate and atomically hot-switch the active pack
hakimi-pet pack use shiba

# Switch back to built-in default
hakimi-pet pack use hakimi
```

### 5. AI Memory Isolation

- Built-in `hakimi` keeps legacy filenames (`hakimi-ai-<scope>.json` on Unix, `ai-<scope>.json` on Windows) so upgrades preserve history.
- External packs store isolated memory under `<state_dir>/memories/<pack_id>/`.

---

## Part 2: Schema & AI Agent Contract

### 1. `pack.toml` Schema (`deny_unknown_fields`)

| Field | Type | Required | Constraints |
| :--- | :--- | :--- | :--- |
| `schema_version` | integer | Yes | Must be `1` |
| `id` | string | Yes | `^[a-z0-9_-]{1,48}$`, no Windows reserved names (`con`/`prn`/`aux`/`nul`/`com1-9`/`lpt1-9`), not `"hakimi"` |
| `name` | string | Yes | Non-empty display name |
| `author` | string | No | Author name |
| `version` | string | No | Version string (SemVer recommended) |
| `description` | string | No | Short description |
| `persona` | string | No | Relative path (e.g. `"persona.md"`), UTF-8 non-empty, `<= 32 KiB` |
| `quips` | string | No | Relative path (e.g. `"quips.toml"`), valid UTF-8 TOML, `<= 256 KiB` |
| `sprites_dir` | string | No | Relative directory (e.g. `"sprites"`); missing directory falls back cleanly |
| `recommended_size` | integer | No | `64..=1024`, recommended `260` |

### 2. `persona.md` Format

Use optional language section headings (`## zh-CN`, `## zh-TW`, `## en`, `## ja`, `## default`). If no headings are present, the entire non-empty document applies as the default persona.

### 3. `quips.toml` Schema (`deny_unknown_fields`)

Supports top-level defaults and per-language tables (`[zh-CN]`, `[zh-TW]`, `[en]`, `[ja]`). Each string must be non-empty and `<= 240` characters.

| Field | Type | Placeholders | Purpose |
| :--- | :--- | :--- | :--- |
| `welcome` | string | none | Startup greeting |
| `wake` | string | none | Waking from stealth mode |
| `pomo_done` | string | none | Pomodoro completion |
| `late_night` | string[] | `{hour:02}` `{min:02}` `{hour}` `{min}` | Late-night care (`00:30–05:00`) |
| `drag_drop` | `Array<{ mood, text }>` | none | Drag drop reaction |
| `poke` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | Normal short-click poke |
| `poke_streak` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | Rapid poke streak (`>= 3`) |
| `poke_media` | `Array<{ mood, text }>` | `{streak}` `{daily}` `{track}` | Poke while media is playing |

### 4. All 19 Valid `Mood` Values

`wink`, `stare`, `angry`, `sweat`, `sparkle`, `sleepy`, `peace`, `shock`, `paw`, `drag`, `laugh`, `music`, `think`, `shy`, `cry`, `yawn`, `love`, `coffee`, `thinking_drag`.

### 5. Security Checks Enforced by `pack validate` & Importers

- Strictly data-only (no scripts, templates, or executable fields).
- Rejects absolute paths, backslashes `\`, drive prefixes, `..` traversal, and control characters.
- Rejects symlinks and non-regular files (opened with `O_NOFOLLOW | O_NONBLOCK` and re-validated via fd metadata to prevent FIFOs and TOCTOU races).
- ZIP import handles Windows backslash directory entries, skips macOS `__MACOSX/` metadata, verifies extracted byte counts match central-directory `uncomp_size` (within the 24 MiB limit), and cleans stale `.backup-*` / `.import-*` directories on Android.
- PNGs require valid `\x89PNG\r\n\x1a\n` magic, `<= 2 MiB`, and dimensions `1..=1024` (header-only validation during list discovery; full decode during `validate`, `import`, and pack activation).
- `pack.toml` and `quips.toml` use `deny_unknown_fields`.

### 6. Copy-Paste Prompt Template for AI Agents

```text
Generate a valid custom character pack for hakimi-pet.

[Character]
- Pack ID (lowercase a-z, 0-9, _, -, 1-48 chars, not "hakimi"): <id, e.g. shiba>
- Display name: <name>
- Personality / style: <persona description>
- Target languages: <e.g. en / zh-CN / ja>
- Output directory: <e.g. ~/.config/hakimi-pet/packs/shiba>

[Strict Contract]
1. Create data-only files: pack.toml, persona.md, quips.toml (and optional sprites/*.png). No scripts or unknown TOML fields.
2. pack.toml must include: schema_version = 1, id (matching directory name, not "hakimi"), name, author, version, description, persona = "persona.md", quips = "quips.toml", sprites_dir = "sprites", recommended_size = 260.
3. All paths must be relative using "/", with no "..", backslashes, or symlinks.
4. Structure persona.md under ## en / ## zh-CN / ## zh-TW / ## ja headings.
5. In quips.toml, every mood must be one of:
   wink, stare, angry, sweat, sparkle, sleepy, peace, shock, paw, drag,
   laugh, music, think, shy, cry, yawn, love, coffee, thinking_drag
   Keep each line non-empty and <= 240 chars.
6. Optional PNGs must be transparent RGBA PNGs (recommended 260x260, <= 2 MiB, <= 1024x1024), named <mood>.png or <mood>_2.png.._8.png.

[Verification]
Run:
  hakimi-pet pack validate <output directory>
Fix all errors until exit code is 0, then show how to activate via `hakimi-pet pack use <id>`.
```
