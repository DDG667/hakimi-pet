# hakimi-pet Android 版本设计

日期：2026-12-21
状态：待批准

## 1. 背景与目标

`hakimi-pet` 目前是 Rust 编写的桌面桌宠（Linux Wayland + Windows），包含完整的状态机、tiny-skia + cosmic-text 渲染器、AI 伙伴、番茄钟、i18n、配置持久化。本设计将其移植为 Android 应用 `hakimi-pet-android-beta`，保持核心体验与视觉一致。

目标：
- **系统悬浮窗桌宠**：透明 `TYPE_APPLICATION_OVERLAY` 窗口覆盖在其他应用之上，可拖动、戳一戳、长按打开菜单/设置，前台服务常驻。
- **功能对齐桌面版核心**：18 种情绪 / 20 套姿势、气泡、点击/拖动互动、气泡超时、静默/睡眠模式、随机姿势、番茄钟、深夜关怀、硬件监控（CPU/GPU 温度与 RAM）、AI 伙伴（22 预设 / 5 协议 / 会话记忆 / 诊断对话框 / 剪贴板粘贴）、右键两页 Material 3 菜单与设置（语言、缩放、透明度、开关、硬件/AI 子菜单）、悬浮窗位置持久化。
- **可构建交付**：产出可安装的 debug APK（arm64-v8a），完成 Rust 单元测试、Android 交叉编译、Gradle 打包校验。

非目标 / 不做的：
- 不实现 CLI（`start/stop/status/mood/say/...`）、Unix Socket IPC、systemd 自启动。
- 不移植 `zsh/hakimi-roast.zsh`、`powershell/hakimi-roast.ps1`、shell 集成。
- 不做全屏应用自动隐藏检测（Android 无对应公共 API；`auto_hide_fullscreen` 设置保留但不生效）。
- 不做逐像素点击穿透（窗口边界收缩到宠物/气泡/菜单外接矩形，窗口外触摸自然穿透到下层应用）。
- 不内置完整音乐曲目元数据（只用 `AudioManager.isMusicActive` 触发 `music` 姿势；不读 MPRIS/SMTC）。
- 不做 180Hz 相对指针式拖拽（直接使用 `MotionEvent` 屏幕原始坐标）。
- 不进行任何 git 提交。
- 无连接设备/模拟器，不进行真机运行验证（只验证编译与 APK 结构）。

## 2. 已确认决策

| 决策点 | 选择 |
|---|---|
| 形态 | 系统悬浮窗桌宠（前台服务 + 透明悬浮窗） |
| 技术路线 | Rust 核心（cdylib `.so`）+ Kotlin 壳（JNI） |
| 手势映射 | 单击 = 戳一戳 / 菜单点击；拖动 = 移动；长按不动 = 右键菜单 / 唤醒 |
| 最低系统 | minSdk 26（Android 8.0），targetSdk / compileSdk 36 |
| ABI | arm64-v8a（Rust target `aarch64-linux-android` 已安装） |
| 包名 | `com.hakimi.pet` |

## 3. 总体架构

```
┌──────────────────────────── Android APK ────────────────────────────┐
│ Kotlin 壳 (android/app)                                             │
│  MainActivity   权限引导 / 启停 / 开机自启开关                       │
│  PetService     前台服务、通知渠道、悬浮窗生命周期                   │
│  PetView        透明 View，绘制 Rust 返回的 Bitmap，转发触摸/手势     │
│  PetBridge      静态回调：剪贴板、打开 URL、输入框 Activity、停止服务 │
│  InputDialogActivity  半透明文本输入（替代受限的后台剪贴板读取）       │
│  BootReceiver   开机自启                                             │
│         │ JNI (external fun / @JvmStatic 回调)                       │
│ Rust 核心 (libhakimi_android.so)                                     │
│  core/    状态机、配置、i18n、AI、quips、update（原样复用）           │
│  render/  Renderer、SpriteStore、TextRenderer（原样复用）             │
│  platform/android/  AndroidController + JNI 导出 + sysmon + bridge   │
└─────────────────────────────────────────────────────────────────────┘
```

### 3.1 Rust crate 结构调整
- 新增 `src/lib.rs`：声明 `core`、`render`、`platform`（以及桌面版 `cli`），Android 目标下额外编译 `platform::android`。Cargo 增加 `[lib] name = "hakimi_android" crate-type = ["cdylib"]`，保留 `[[bin]] name = "hakimi-pet"`。
- `src/main.rs` 改为引用 lib crate（`use hakimi_android::...`），桌面端行为不变；Android 只构建 `--lib`。
- `Cargo.toml`：
  - `[target.'cfg(target_os = "android")'.dependencies]`：`jni = "0.21"`、`libc = "0.2"`。
  - Android 不编译 linux/windows 依赖。
- `src/platform/mod.rs`：为 `read_clipboard_text` / `write_clipboard_text` / `open_config_file` / `open_url` / `send_ipc_or_ignore` 增加 `#[cfg(target_os = "android")]` 分支或占位。

### 3.2 Rust 侧平台适配
- **配置路径**：`config.rs` 的 `config_dir()` / `state_dir()` 在 Android 下读取 JNI 初始化时设置的环境变量 `HAKIMI_DATA_DIR`（指向 `Context.filesDir`），分别落到 `<filesDir>/config` 与 `<filesDir>/state`；其余 `config_path/pos_path/ai_memory_path` 自动复用现有派生逻辑。
- **语言**：Kotlin 传系统 Locale（如 `zh_CN`/`zh_TW`/`ja_JP`/`en_US`），Rust 初始化时写入 `LANG` 环境变量，复用 `Language::detect_system()`。
- **字体**：`render/text/mod.rs` 增加 `#[cfg(target_os = "android")]` 分支，加载 `/system/fonts`（Noto Sans CJK / Roboto / NotoColorEmoji / NotoSansSymbols），按设备实际 family 名设置 sans-serif，并使用 Android 专用 `Fallback`（CJK 分区 + 符号/emoji 回退）；若候选缺失则 `db.load_fonts_dir("/system/fonts")` 兜底。实现中发现 Android 16 的 `NotoColorEmoji.ttf` 为 COLR v1 矢量彩色字体，内嵌 swash 仅支持 COLR v0/CBDT 无法栅格化，因此 Android 文本整形前统一过滤 emoji 与 U+FE0F（`sanitize_android_text`），保留 `▸ ✓ ✕ ← →` 等有单色轮廓覆盖的符号，避免豆腐块。
- **硬件监控**：`platform/android/sysmon.rs`：读取 `/sys/class/thermal/thermal_zone*/type`+`temp`（cpu/soc 与 gpu），`/proc/meminfo` 算 RAM 百分比；读取失败返回 `None`。
- **媒体**：Kotlin 每 1.5s 轮询 `AudioManager.isMusicActive`，变化时调用 `nativeSetMediaPlaying(bool)` → `pet.on_media_state(playing, None)`。
- **剪贴板读取**：Android 10+ 后台服务读取剪贴板受限。Rust 处理 `StateOutcome` 中 `paste_ai_clipboard` / `paste_ai_model_clipboard` / `follow_up_ai_clipboard` 时，不再起线程调 `platform::read_clipboard_text`，而是回调 Kotlin `PetBridge.requestClipboardInput(kind)`；Kotlin 弹出 `InputDialogActivity`（EditText 预填系统剪贴板内容，可粘贴/编辑/确认/取消），结果通过 `nativeSetClipboardResult(kind, text?)` 回传 Rust，调用对应 `apply_clipboard_ai_text/model/followup`。这样既绕过 Android 10+ 限制，也补上了移动端输入 API Key/URL/模型的能力。
- **剪贴板写入**：`copy_to_clipboard` → `PetBridge.writeClipboard(text)`（失败时复用现有错误气泡流程）。
- **打开 URL / 配置**：`open_url` → `PetBridge.openUrl(url)`（`Intent.ACTION_VIEW`）；`open_config_file` → `PetBridge.notifyConfigPath(path)`（Toast 显示路径）。
- **退出**：`StateOutcome.quit` / 菜单 Quit → `PetBridge.stopPetService()`。
- **AI / 更新检查 / 复制失败**：沿用 Rust 后台线程 + 内存队列（`Mutex<Vec<Event>>`），在 `nativeTick` 中 drain 并调用 `apply_outcome`，不依赖 calloop。
- **定时器**：用单一 `nativeTick()` 驱动，替代 calloop 的 anim / bubble / pomodoro 定时器：
  - 节奏与桌面版一致：drain 事件；bubble 按 `bubble_timeout` 精确到期（取消/重设跟随 `cancel_bubble_timer` / `bubble_timeout`）；番茄钟激活时每秒 `check_timers_tick()`，否则每 15s；`on_idle_tick()` 每 14s；硬件监控按 `hw_poll_sec`（clamp 5..120s）轮询；`advance_animation()` 按 `next_animation_delay()`。
  - 返回下次调用延迟（取动画延迟、bubble/番茄钟/idle/hw 截止时间的最小值，clamp 到 16..1000ms）。
  - 指针交互（按下/移动/抬起/长按/滚动/窗口外触摸）立即标记 dirty 并可触发即时 tick（Kotlin 侧 `requestTick(0)`），拖动期间不等待 250ms 定时。
- **首次语言**：若无 `config.toml`（全新安装），初始化时把 `config.language` 设为 `"auto"`，配合 Kotlin 传入的 Locale 写 `LANG` 走 `Language::detect_system()`；用户在菜单切换语言后照常持久化显式代码。
- **触摸/手势契约**（PetView ↔ Rust）：
  - `nativePointerDown(x, y) -> Int` 返回手势模式：`0` 无（菜单内部 padding 等）、`1` 头像按押候选（单击/拖动/长按）、`2` AI 对话框空白区可纵向拖动滚动、`3` 菜单滑块按下（移动时按滑块更新）、`4` 菜单/对话框按钮已在按下时触发（沿用桌面按 press 触发语义）。
  - 模式 `1`：移动超过 `DRAG_CANCEL_DIST_PX`（10 逻辑单位）进入拖动（`enter_drag` + `nativeDragMove` 使用 `MotionEvent.rawX/rawY` 差分）；未超阈值抬起 = 短按戳一戳（睡眠模式忽略）；长按不动 500ms 调 `nativeLongPress()`（右键：开关菜单 / 睡眠唤醒），之后本次触摸的 move/up 全部忽略。
  - 模式 `2`：移动按 -dy 滚动 `scroll_ai_dialog`；不触发按钮。
  - 模式 `3`：移动实时 `apply_slider_value`，抬起保存配置。
  - 菜单打开时点击头像视为菜单外点击 → 关闭菜单（与桌面一致）；`ACTION_OUTSIDE` / `nativeOutsideTouch()` 只关闭菜单，不关闭 AI 对话框。

### 3.3 AndroidController（Rust）
单例 `AndroidApp`，持有 `PetState`、`Renderer`、`density: f64`、`screen_w/h`（逻辑单位 = 物理 px / density）、最近一次 `FrameLayout`、菜单/对话框命中目标、触摸按压/拖动状态、状态事件队列、bubble/pomodoro/hw 截止时间。

缩放与坐标：
- 有效缩放 `scale = min(density, min(usableWpx, usableHpx) / 460.0)`：保证逻辑最小边 ≥460，复用桌面版 444 逻辑宽 AI 对话框与 288 宽菜单不会超出屏幕；高分屏平板上退化为 `density`（1 逻辑单位 = 1dp）。所有布局逻辑单位（avatar 136、菜单宽度等）物理像素 = 逻辑 × scale；触摸坐标 = View 本地物理像素 / scale；拖动增量 = 屏幕原始坐标差 / scale。
- `usableWpx = 整屏物理宽`，`usableHpx = 整屏物理高 - 底部导航栏/手势条 inset`（由 Kotlin 通过 `WindowInsets` / `DisplayMetrics` 计算传入）。`pet.screen_w = round(usableWpx / scale)`，`screen_h = round(usableHpx / scale)`；`margin_right/margin_bottom` 保持逻辑单位。
- 窗口尺寸 `phys_w × phys_h`；窗口位置（`Gravity.TOP|START`）：
  - `x = usableWpx - round(eff_margin_right * scale) - phys_w`
  - `y = usableHpx - round(eff_margin_bottom * scale) - phys_h`
- 初始位置（无存档时）保持桌面默认 `DEFAULT_MARGIN_RIGHT=16 / DEFAULT_MARGIN_BOTTOM=12`，靠 inset 让宠物自然位于手势条上方；位置存入现有 `pos.json`。
- 横屏时若对话框/菜单高度超出可用高度，由现有 `compute_layout` 的 `place_side_y` 钳制；极端小窗场景不做额外重排。

### 3.4 JNI 接口（Kotlin `PetNative` → Rust）

| 函数 | 说明 |
|---|---|
| `nativeInit(filesDir, density, screenWpx, usableHpx, langTag): Boolean` | 设 env、加载配置/位置、创建状态机与渲染器、缓存 JavaVM + `PetBridge` jclass |
| `nativeShutdown()` | 释放 AndroidApp |
| `nativeSetScreenSize(wpx, usableHpx)` | 屏幕旋转/尺寸/inset 变化 |
| `nativeTick(): Int` | 处理事件/定时器/动画/渲染，返回下次 tick 延迟 ms |
| `nativeFrameInfo(): IntArray` | `[phys_w, phys_h, win_x, win_y, flags, scale_milli, surf_w]`（窗口坐标已按有效缩放换算为物理像素；flags: hidden/menu_open/dialog_open/quit） |
| `nativeRenderPixels(dirBuf: ByteBuffer): Boolean` | 将预乘 RGBA（= Android ARGB_8888 内存布局）拷入 direct buffer |
| `nativePointerDown(x, y): Int` | 逻辑坐标按下，返回手势模式（0/1/2/3/4，见 3.2） |
| `nativePointerMove(x, y)` | 逻辑坐标移动（slider 拖动、hover） |
| `nativeBeginDrag()` / `nativeEndDrag()` | `enter_drag` / `end_drag` + 保存位置 |
| `nativePointerUp(x, y)` | 抬起：slider 提交/保存配置、短按戳一戳、结束拖动 |
| `nativePointerCancel()` | 取消按压/拖动 |
| `nativeLongPress()` | 长按不动 = 右键（开关菜单 / 从睡眠唤醒） |
| `nativeScroll(dy)` | 鼠标滚轮或对话框纵向拖动滚动 |
| `nativeOutsideTouch()` | 窗口外触摸：关闭菜单 |
| `nativeSetMediaPlaying(playing)` | 媒体播放状态变化 |
| `nativeSetClipboardResult(kind, text?)` | 输入对话框结果回传 |

### 3.5 Kotlin 壳
- **MainActivity**：纯 framework View（无 AndroidX 依赖），Tokyo Night Storm 配色；显示悬浮窗权限/通知权限状态、运行状态；按钮：开启桌宠（缺权限则跳转授权）、停止桌宠、重新授权、开机自启开关；底部手势说明。
- **PetService**：前台服务（`foregroundServiceType="specialUse"`，Android 14+ 声明 `PROPERTY_SPECIAL_USE_FGS_SUBTYPE`）；低重要性通知（含“停止”动作）；`WindowManager` 添加 `PetView`，`LayoutParams`：`TYPE_APPLICATION_OVERLAY`、`FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCH_MODAL | FLAG_LAYOUT_NO_LIMITS | FLAG_WATCH_OUTSIDE_TOUCH`、`FORMAT_TRANSPARENT`、`Gravity.TOP|START`。收到 Rust frame 信息后同步窗口位置/尺寸（失效时 `updateViewLayout`）。Handler 按 `nativeTick` 返回延迟调度循环；`onDestroy` 移除窗口并 `nativeShutdown`。
- **PetView**：自定义 View，持有复用 Bitmap（`ARGB_8888`）与 direct `ByteBuffer`；`onDraw` 贴图；`onTouchEvent`：
  - `ACTION_DOWN`：记录 raw/local 坐标，`nativePointerDown`，启动长按计时（500ms）与按压缩放反馈；
  - `ACTION_MOVE`：超过 touch slop 后按命中区域进入拖动（调用 `nativeBeginDrag` + 用 `event.rawX/rawY` 差分调用 `nativeDragMove`）或对话框滚动；未超阈值前不触发；
  - `ACTION_UP`：未拖动且未长按 → `nativePointerUp`（菜单/对话框用 down 触发，avatar 短按戳一戳）；拖动中 → `nativeEndDrag`；取消长按计时；
  - `ACTION_CANCEL` / `ACTION_OUTSIDE`（`FLAG_WATCH_OUTSIDE_TOUCH`）：取消 / `nativeOutsideTouch`。
- **PetBridge**（Kotlin `object`，`@JvmStatic`）：`requestClipboardInput(kind)` 启动 `InputDialogActivity`；`writeClipboard`；`openUrl`；`notifyConfigPath`；`stopPetService`。
- **InputDialogActivity**：透明主题 Activity，EditText 预填剪贴板，确认/取消后 `nativeSetClipboardResult`（kind 0=key/url, 1=model, 2=followup）并 `finish()`。
- **BootReceiver**：`RECEIVE_BOOT_COMPLETED`，若 SharedPreferences 开启自启且已有悬浮窗权限则启动前台服务。
- **权限**：`SYSTEM_ALERT_WINDOW`、`FOREGROUND_SERVICE`、`FOREGROUND_SERVICE_SPECIAL_USE`、`POST_NOTIFICATIONS`、`INTERNET`、`RECEIVE_BOOT_COMPLETED`；`usesCleartextTraffic="true"`（本地 Ollama/LM Studio HTTP 端点）。

### 3.6 构建流程
1. 下载 JDK 21 到本机目录（避免现有 JDK 25/27 与 Gradle 8.x 不兼容）。
2. `scripts/build-android.sh`：
   - 设置 `ANDROID_HOME=$HOME/Android/Sdk`、`ANDROID_NDK_HOME=.../ndk/27.2.12479018`、`CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=<ndk>/.../aarch64-linux-android26-clang`、`CC_aarch64_linux_android`、`AR_aarch64_linux_android`、`RANLIB_aarch64_linux_android`、`-C link-arg=-Wl,-z,max-page-size=16384`；
   - `cargo build --lib --release --target aarch64-linux-android`；
   - 复制 `target/aarch64-linux-android/release/libhakimi_android.so` → `android/app/src/main/jniLibs/arm64-v8a/`；
   - `./gradlew :app:assembleDebug`（`JAVA_HOME=<jdk21>`）。
3. Gradle 8.14（本机已缓存）+ AGP 8.11.1（已缓存）+ Kotlin 2.2.20（已缓存），`repositories { google(); mavenCentral() }`；网络可用时补齐缺失依赖。
4. 产物：`android/app/build/outputs/apk/debug/app-debug.apk`。

## 4. 风险与缓解
- **Rust 交叉编译（ring/rustls、cosmic-text、tiny-skia）**：NDK r27 clang 作为 CC/linker；若 ring 编译失败，检查 `CC_aarch64_linux_android` 与 `RING_PREGENERATE_ASM` 等环境变量。
- **JDK/Gradle 版本不兼容**：下载 Temurin JDK 21，显式设置 `JAVA_HOME`。
- **Android 字体差异**：优先按常见路径加载，失败则扫描 `/system/fonts` 并按实际 family 名设置 sans-serif；CJK 缺字时由 fontdb 回退。
- **悬浮窗手势与窗口移动抖动**：拖动位移使用 `MotionEvent.rawX/rawY` 而不是局部坐标。
- **无真机验证**：以 Rust 单测 + Android 目标编译 + Gradle 打包 + `aapt2 dump badging` / APK 内容检查作为验证证据，并在交付说明中明确未做真机运行。

## 5. 验证清单
- `cargo test`（桌面单元测试全部通过，确认 lib 重构无回归）。
- `cargo build --lib --release --target aarch64-linux-android` 成功。
- `./gradlew :app:assembleDebug` 成功，APK 内含 `lib/arm64-v8a/libhakimi_android.so`。
- `aapt2 dump badging` 确认包名、权限、minSdk/targetSdk。
- 不执行 `git commit` / `git push`。
