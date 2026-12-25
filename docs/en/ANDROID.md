# Android Guide (`dev.cplus.hakimi.pet`)

[简体中文](../ANDROID.md) | **English**

Back to [Project Home](../../README.en.md) · [Linux Guide](LINUX.md) · [Windows Guide](WINDOWS.md) · [Custom Packs Guide](CUSTOM_PACKS.md)

---

## Architecture & Release Highlights

The Android app pairs a **Rust `cdylib` (`libhakimi_pet.so`, `arm64-v8a`)** with a **thin Kotlin / Jetpack Compose shell**, sharing the same state machine, AI client, per-pack memory isolation, and pack validator as desktop.

### `v0.6.2` Stability, Security & UX Updates

- **UI & UX improvements**:
  - Confirmation dialogs for Chat **Clear Memory** and Pack card **Reset Memory**.
  - Keeps 4 bottom navigation tabs (`Pet` / `Chat` / `Packs` / `AI`); About and self-update moved into a header `ⓘ` dialog (`BuildConfig.VERSION_NAME` / `VERSION_CODE`, gated by `ENABLE_SELF_UPDATE`).
  - Full exposure of all 7 AI context & memory parameters in the **AI** tab (`persist_context`, `memory_unlimited`, `memory_turns`, `memory_ttl_mins`, `memory_context_chars`, `memory_summary_chars`, `memory_compact_ratio`).
  - Edge-to-Edge keyboard support (`consumeWindowInsets` + `imePadding()`), auto-scrolling `LazyColumn` with stable keys, `ImeAction.Send`, and `ViewModel`-backed chat history that survives rotation and dark-mode changes.
  - Display sliders commit to disk only on release (`onValueChangeFinished`), eliminating Main-Thread flash writes and notification spam. **Test AI** saves current form fields before testing. API Key field disables IME suggestions/auto-correct.
- **Overlay & rendering optimizations**:
  - Guards `startForeground` against `SecurityException` and API 31+ `ForegroundServiceStartNotAllowedException`, and calls `startForeground` on early-stop paths launched via `startForegroundService()` to prevent `ForegroundServiceDidNotStartInTimeException`.
  - Assigns `overlayView`/`bubbleView` only after `WindowManager.addView` succeeds to eliminate ghost foreground notifications.
  - Tracks live service state with an in-process `StateFlow<Boolean>` and refreshes overlay/notification permissions on `ON_RESUME`.
  - Deducts `systemBars()` and `displayCutout()` insets on API 30+ and removes `floatOffsetY` from bubble window coordinates to eliminate per-frame `updateViewLayout` Binder IPC.
  - Merges bubble body and tail with `Path.Op.UNION` to remove alpha-fade seams; caches paths and theme colors; dynamically tracks `density` and `fontScale`.
  - Downsamples decoded bitmaps via `inSampleSize` (keeps poses inside the 12 MiB `LruCache`), tracks `activePointerId` for safe multi-touch dragging, and moves `listPacks` / `selectPack` onto `Dispatchers.IO`.
- **Security & reliability hardening**:
  - `ApkUpdater` adds a `1 MiB` API response cap, cross-host redirect header stripping, total timeout budgets covering read loops, an `AtomicBoolean` concurrency lock, temp-file download promoted atomically only after SHA-256 verification, `Locale.ROOT` host matching, and strict `api.github.com` scoping.
  - Adds `data_extraction_rules.xml` excluding `config.toml` and AI memory files from Android 12+ cloud backups and Device-to-Device transfers.
  - `PackImporter` synchronizes imports, cleans stale `.backup-*` / `.import-*` directories, skips `__MACOSX/`, validates destination canonical paths, and checks `copyRecursively` return values.
  - JNI clears pending Java exceptions (`exception_clear()`) before returning errors to avoid `CheckJNI` aborts. Rust worker threads wrap execution in `catch_unwind`, drain replies inside `tick()` so overlays never hang if the UI closes, and pin memory writes to the originating `pack_id`.

### `v0.6.1` Baseline Highlights

- Dual-window overlay architecture: tight interactive hitbox for the avatar + `FLAG_NOT_TOUCHABLE` system overlay for click-through speech bubbles.
- Monet dynamic theming on Android 12+ (Tokyo Night fallback on Android 8–11) and Edge-to-Edge layout.
- Screen-off tick pausing (`ACTION_SCREEN_OFF` / `ACTION_SCREEN_ON`) and rotation bounds clamping.
- Global cleartext HTTP disabled except `localhost` / `127.0.0.1` for local Ollama testing.
- R8 minification & resource shrinking in `release` builds.

---

## Interactions

| Action | Behavior |
| :--- | :--- |
| **Single tap** | Poke reaction with expression change, squash/stretch, and speech bubble |
| **Double tap (≤ 300ms)** | Toggle stealth sleepy mode (`0.36` opacity) / wake |
| **Long-press (≥ 220ms) or drag** | Switches to `drag` pose, drags smoothly, and saves coordinates |
| **Tap bubble or outside hitbox** | 100% pass-through to the app underneath |

---

## Installation & Permissions

Download `hakimi-pet-android-arm64-v8a.apk` from [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) (Android 8.0+ / `arm64-v8a`).

| Permission | Purpose |
| :--- | :--- |
| `SYSTEM_ALERT_WINDOW` | Draws the floating pet above other apps |
| `FOREGROUND_SERVICE_SPECIAL_USE` + `POST_NOTIFICATIONS` | Persistent `FloatingPetService` notification with Stealth/Wake and Stop actions |
| `RECEIVE_BOOT_COMPLETED` | Optional start on boot (only when enabled and overlay permission is granted) |
| `REQUEST_INSTALL_PACKAGES` | Optional SHA-256 verified in-app updater (stripped via `tools:node="remove"` when building with `-PdisableSelfUpdate`) |

---

## Pack Import & Memory Isolation

- In the **Packs** tab, pick a `.zip` archive to validate (zip-slip, path traversal, symlink, FIFO, and PNG bounds checks) and atomically import into `<filesDir>/packs/<id>/`.
- Failed imports or pack switches preserve the previous pack via backup rollback.
- Chat and ambient AI memory are strictly isolated per pack.

---

## Local Build

Requires JDK 21, Android SDK/NDK, `aarch64-linux-android` Rust target (and optionally `cargo-ndk`):

```bash
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --lib
cd android && ./gradlew --no-daemon assembleDebug lintDebug assembleRelease
# Disable in-app self-update and remove REQUEST_INSTALL_PACKAGES:
./gradlew --no-daemon -PdisableSelfUpdate assembleRelease
```

---

## Known Limitations

- Prebuilt releases ship `arm64-v8a` only (matching Gradle `abiFilters`).
- Android omits desktop terminal hooks, MPRIS/SMTC media watchers, and hardware temperature monitors, focusing on the floating overlay, AI chat, and custom packs.
