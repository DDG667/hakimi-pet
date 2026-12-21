# hakimi-pet Android 移植实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 hakimi-pet 移植为可构建的 Android 悬浮窗桌宠 APK（Rust 核心 + Kotlin 壳，JNI 桥接）。

**Architecture:** Rust crate 拆为 lib (`hakimi_android` cdylib) + 桌面 bin；Android 平台层（`platform::android`）复用 `PetState`/`Renderer` 并新增 `AndroidController`（无 JNI 纯逻辑，可宿主机单测）+ JNI 导出模块。Kotlin 壳提供 `MainActivity`、前台 `PetService`、透明 `PetView`、`PetBridge` 静态回调、`InputDialogActivity`、`BootReceiver`。Gradle 打包 `.so` 为 debug APK。

**Tech Stack:** Rust 1.88+ / jni 0.21 / libc 0.2 / tiny-skia / cosmic-text / ureq；Android SDK 36 / NDK 27 / AGP 8.11.1 / Kotlin 2.2.20 / Gradle 8.14 / minSdk 26 / arm64-v8a。

**Spec:** `docs/superpowers/specs/2026-12-21-android-port-design.md`

## Global Constraints

- 不执行任何 `git commit` / `git push`。
- 包名 `com.hakimi.pet`；minSdk 26；compileSdk/targetSdk 36；ABI 仅 arm64-v8a。
- 不改动桌面版用户可见行为；现有 `cargo test` 必须全部通过。
- 所有布局坐标单位为逻辑单位，物理像素 = 逻辑 × 有效缩放 `scale`；`scale = min(density, min(usableWpx, usableHpx) / 460.0)`。
- 定时器节奏：idle 14s、番茄钟 1s（激活）/15s、气泡精确到期、hw 按 `hw_poll_sec` clamp 5..120、动画按 `next_animation_delay()`。
- JNI 导出：`Java_com_hakimi_pet_PetNative_native*`；回调类 `com.hakimi.pet.PetBridge` 的 `@JvmStatic` 方法。
- 触摸契约：`nativePointerDown(x,y) -> Int`（0 无 / 1 头像候选 / 2 对话框滚动 / 3 滑块 / 4 已触发）。

## Review Focus

- 首次启动 `config.toml` 不存在时 `language` 为 `"auto"` 并跟随传入 Locale；之后菜单切换持久化显式语言。
- 窗口尺寸/位置变化（菜单/对话框开合、拖动、旋转、inset 变化）后下一帧窗口同步更新，拖动期间不依赖 250ms 定时。
- 长按后本次触摸的 move/up 被忽略；睡眠模式下单击忽略、拖动保持 sleepy、长按唤醒。
- Android 10+ 剪贴板读取改走输入框回传；取消/空文本时调用现有失败/空提示流程。
- 无设备/模拟器时，以 `cargo test`、`cargo build --lib --target aarch64-linux-android`、Gradle `assembleDebug`、`aapt2 dump badging` 与 APK 内容检查为证据。

---

### Task 1: Rust crate 拆分为 lib + bin

**Files:**
- Create: `src/lib.rs`
- Modify: `Cargo.toml`、`src/main.rs`（模块声明改为引用 lib crate）、`src/platform/mod.rs`（Android 占位）

**Interfaces:**
- Produces: `hakimi_android::{core, render, platform, cli}` 公开模块；`[lib] name = "hakimi_android", crate-type = ["cdylib"]`；桌面 bin `hakimi-pet` 保持原有 CLI。

- [ ] **Step 1:** `Cargo.toml` 增加 `[lib]` 与 `[[bin]]`，Android 依赖 `jni = "0.21"`、`libc = "0.2"`。
- [ ] **Step 2:** 新建 `src/lib.rs`（`pub mod core; pub mod render; pub mod platform; #[cfg(not(target_os = "android"))] pub mod cli; #[cfg(target_os = "android")] pub mod android_bridge;` 等），把 `src/main.rs` 的 `crate::` 引用改为 `hakimi_android::`，补齐必要 `pub`。
- [ ] **Step 3:** `platform/mod.rs`：`send_ipc_or_ignore` 仅在非 Android 编译；为 Android 添加 `read_clipboard_text`/`write_clipboard_text`/`open_config_file`/`open_url` 的 `#[cfg(target_os = "android")]` 实现（走 `android::bridge`）。
- [ ] **Step 4:** 验证：`cargo test` 全绿，`cargo build --release` 成功。不提交。

### Task 2: Android 平台适配（路径、字体、sysmon）

**Files:**
- Modify: `src/core/config.rs`（`config_dir`/`state_dir` Android 分支读 `HAKIMI_DATA_DIR`）、`src/render/text/mod.rs`（Android 字体加载分支）
- Create: `src/platform/android/sysmon.rs`

**Interfaces:**
- Produces: `platform::android::sysmon::AndroidSysMon::query() -> HwStatus`；`read_ram_pct() -> Option<u8>`；Android 下 `config_path() = <filesDir>/config/config.toml`、`pos_path() = <filesDir>/state/...`。

- [ ] **Step 1:** config.rs 为 `target_os = "android"` 增加数据目录分支（`HAKIMI_DATA_DIR`）；`libc` 在 Android 依赖中可用。
- [ ] **Step 2:** text/mod.rs 增加 `#[cfg(target_os = "android")]` 字体候选（`/system/fonts/NotoSansCJK-Regular.ttc`、`NotoSansSC-Regular.otf`、`NotoSansHans-Regular.otf`、`Roboto-Regular.ttf`、`NotoColorEmoji.ttf`）+ `load_fonts_dir("/system/fonts")` 兜底 + 按已加载 faces 设置 sans-serif family。
- [ ] **Step 3:** 实现 `AndroidSysMon`（thermal_zone type/temp 解析 cpu/gpu，`/proc/meminfo` RAM）。
- [ ] **Step 4:** 验证：`cargo test` 通过；`cargo check --lib --target aarch64-linux-android` 通过（配合 Task 3 的 stub 若需要）。不提交。

### Task 3: AndroidController、JNI 导出与桥接

**Files:**
- Create: `src/platform/android/mod.rs`、`src/platform/android/controller.rs`、`src/platform/android/jni_bridge.rs`、`src/platform/android/bridge.rs`
- Modify: `src/platform/mod.rs`（`#[cfg(target_os = "android")] pub mod android;` 及 `#[cfg(test)] pub mod android;`）

**Interfaces:**
- Produces:
  - `trait Host { fn request_clipboard_input(&self, kind: i32); fn write_clipboard(&self, text: &str); fn open_url(&self, url: &str); fn notify_config_path(&self, path: &str); fn stop_service(&self); }`
  - `AndroidController::new(data_dir, density, usable_w_px, usable_h_px, lang_tag, host) -> Result<Self, String>`
  - `tick(&mut self) -> i32`、`frame_info(&mut self) -> [i32; 7]`、`render_pixels(&mut self, dst: &mut [u8]) -> bool`、`pointer_down(x,y)->i32`、`pointer_move(x,y)`、`drag_move(dx,dy)`、`begin_drag()`、`end_drag()`、`pointer_up(x,y)`、`pointer_cancel()`、`long_press()`、`scroll(dy)`、`outside_touch()`、`set_screen_size(w,h)`、`set_media_playing(bool)`、`clipboard_result(kind, Option<&str>)`、`shutdown()`。
  - JNI 导出函数（`Java_com_hakimi_pet_PetNative_nativeInit/...`）与 `PetBridge` 调用辅助（`JavaVM` + jclass 全局引用）。
- [ ] **Step 1:** 在 `controller.rs` 实现坐标/缩放与窗口信息计算，并写宿主机单测：`scale = min(density, min(w,h)/460)`（1080x2280@2.75 → ~2.347；平板 1600x2560@2 → 2.0）；窗口 x/y 公式；布局尺寸不超逻辑屏宽。
- [ ] **Step 2:** 单测覆盖手势状态机（down 模式判定、拖动超过 10 逻辑单位才 enter_drag、长按后 up 无效、菜单外点关菜单、睡眠模式单击忽略/长按唤醒、slider 拖动与提交、对话框滚动）。
- [ ] **Step 3:** 单测覆盖定时器调度（idle 14s、pomodoro 1s/15s、bubble 到期、next delay clamp 16..1000、首次语言 auto）。
- [ ] **Step 4:** 实现 bridge/JNI 导出，沿用桌面 `apply_outcome` 语义（AI/update 后台线程 + 队列；剪贴板读取转 `Host::request_clipboard_input(kind)`；退出调 `stop_service`；保存配置/位置）。
- [ ] **Step 5:** 验证：`cargo test` 通过；`cargo build --lib --release --target aarch64-linux-android` 成功（NDK env，16KB page align）。不提交。

### Task 4: Android Gradle 工程与 Kotlin 壳

**Files:**
- Create: `android/settings.gradle.kts`、`android/build.gradle.kts`、`android/gradle.properties`、`android/app/build.gradle.kts`、`android/app/src/main/AndroidManifest.xml`
- Create Kotlin：`android/app/src/main/java/com/hakimi/pet/{MainActivity,PetService,PetView,PetNative,PetBridge,InputDialogActivity,BootReceiver}.kt`
- Create res：`values/strings.xml`、`values/themes.xml`、`drawable/ic_notification.xml`、`drawable/ic_launcher.xml`、`mipmap-anydpi-v26/ic_launcher.xml`

**Interfaces:**
- Consumes: Task 3 JNI 接口与 `jniLibs/arm64-v8a/libhakimi_android.so`。
- Produces: debug APK；`PetNative` companion `@JvmStatic external fun native*`；`PetBridge` `@JvmStatic fun requestClipboardInput(kind: Int)` 等。

- [ ] **Step 1:** Gradle 配置（AGP 8.11.1、Kotlin 2.2.20、无 AndroidX 依赖、`abiFilters += "arm64-v8a"`、`packaging.jniLibs.useLegacyPackaging = true` 或默认）。
- [ ] **Step 2:** Manifest + 资源 + 图标/主题（Tokyo Night Storm 配色）。
- [ ] **Step 3:** Kotlin `PetNative`/`PetBridge`/`InputDialogActivity`。
- [ ] **Step 4:** `PetView`（Bitmap/direct ByteBuffer 复用、按有效缩放换算坐标、`rawX/rawY` 拖动、长按 500ms、`ACTION_OUTSIDE`）+ `PetService`（前台通知、`WindowManager` 悬浮窗同步尺寸/位置、Handler tick 循环、inset 计算、媒体轮询、停止动作）。
- [ ] **Step 5:** `MainActivity`（权限状态、开启/停止、开机自启开关、手势说明）+ `BootReceiver`。验证：Gradle `:app:compileDebugKotlin` 通过。不提交。

### Task 5: 构建脚本、打包与验证

**Files:**
- Create: `scripts/build-android.sh`、`android/.gitignore`、`.cargo/config.toml`（可选，仅 Android target 设置；或全部放脚本 env）
- Modify: `README.md`（新增 Android 构建/安装/手势说明章节）、`AGENTS.md`（Android 模块说明）

**Interfaces:**
- Produces: `android/app/build/outputs/apk/debug/app-debug.apk`；一键 `scripts/build-android.sh`。

- [ ] **Step 1:** 解决 JDK：优先现有 `JAVA_HOME`，若 Gradle/AGP 不兼容则下载 Temurin JDK 21 到 `~/.local/share/hakimi-jdk21` 并在脚本中固定。
- [ ] **Step 2:** 脚本：设置 NDK env → `cargo build --lib --release --target aarch64-linux-android` → 复制 `.so` → `./gradlew :app:assembleDebug`（仓库内生成 gradle wrapper 或使用缓存 gradle 8.14）。
- [ ] **Step 3:** 执行构建，验证 `cargo test`、APK 存在、`unzip -l` 含 `lib/arm64-v8a/libhakimi_android.so`、`aapt2 dump badging` 包名/权限/SDK 版本正确。
- [ ] **Step 4:** 文档更新。最终确认 `git status` 显示未提交改动，不执行任何提交。
