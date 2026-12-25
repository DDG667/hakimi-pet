# Android 平台指南（`dev.cplus.hakimi.pet`）

**简体中文** | [English](en/ANDROID.md)

返回 [项目主页](../README.md) · [Linux 指南](LINUX.md) · [Windows 指南](WINDOWS.md) · [自定义图包指南](CUSTOM_PACKS.md)

---

## 架构与版本特性

Android 端采用 **Rust `cdylib`（`libhakimi_pet.so`，`arm64-v8a`）+ Kotlin / Jetpack Compose 薄壳**，复用同一套状态机、AI 对话、记忆隔离与图包校验核心。

### `v0.6.2` 稳定性、安全与体验更新

- **UI 与交互优化**：
  - 聊天页「清空记忆」与图包卡片「重置记忆」增加二次确认弹窗；
  - 底部保持 4 个 Tab，原「AI 与关于」拆分为 **AI** 页与顶部标题栏 `ⓘ` **关于**弹窗（展示版本号、`ENABLE_SELF_UPDATE` 门控下的检查更新入口）；
  - **AI** 页完整暴露全部 7 项上下文与记忆参数（`persist_context`、`memory_unlimited`、`memory_turns`、`memory_ttl_mins`、`memory_context_chars`、`memory_summary_chars`、`memory_compact_ratio`）；
  - 聊天页适配 Edge-to-Edge 软键盘 `imePadding()`、自动滚动、`ImeAction.Send` 发送与 `ViewModel` 状态保持（旋转屏幕不丢失聊天记录与发送状态）；
  - 桌宠滑块预览不再逐像素写盘与轰炸通知，松手后统一落盘；「测试连接」先保存当前表单值再测；API Key 输入框禁用自动纠错/词典缓存。
- **悬浮窗与渲染优化**：
  - 保护 `startForeground`（兼容 `targetSdk = 35` 及早退路径防 `ForegroundServiceDidNotStartInTimeException`）；仅在 `addView` 成功后记录视图引用避免幽灵通知；
  - 使用进程内 `StateFlow` 跟踪服务运行态，并在 `ON_RESUME` 时刷新权限状态；
  - 可见区域自动扣除系统栏与挖孔（`displayCutout`）insets；气泡定位不再叠加呼吸偏移以消除逐帧 `updateViewLayout` Binder IPC；
  - 气泡圆角与尾巴通过 `Path.Op.UNION` 合并消除淡出透明度接缝，复用 `RectF`/`Path` 并缓存路径与配色，支持 `density` / `fontScale` 动态切换；
  - 位图按目标尺寸采样解码（`inSampleSize`），多指触控安全跟踪主指针 ID，`listPacks` / `selectPack` 移至后台 IO 线程。
- **安全与容错加固**：
  - `ApkUpdater` 增加 `1 MiB` API 上限、跨主机重定向剥离请求头、覆盖读取循环的总超时预算、并发下载原子锁、先校验 SHA-256 再原子替换、`Locale.ROOT` 域名校验与 `api.github.com` 严格限定；
  - 新增 `data_extraction_rules.xml`，禁止 Android 12+ 云备份与设备迁移传输 `config.toml` 与 AI 记忆文件；
  - `PackImporter` 加锁防并发冲突、自动清理残留 `.backup-*`/`.import-*` 目录、跳过 `__MACOSX/`、修复复制失败误报；
  - JNI 异常路径先 `exception_clear()` 再返回防 `CheckJNI` abort；Rust 聊天/日常工作线程包裹 `catch_unwind` 并按发起时的 `pack_id` 锁定记忆文件，防止切包串记忆。

### `v0.6.1` 重要交互与稳定性更新

- **独立系统级透传文字气泡（双窗口架构）**：立绘使用紧贴身体的最小交互窗口（`avatarPx + 12dp`）；文字气泡在独立的 `FLAG_NOT_TOUCHABLE` 悬浮窗（`PetBubbleOverlayView`）中渲染——戳一戳、拖拽放下与 AI 回复都会正常弹出气泡（靠顶部时自动翻转到宠物下方），同时气泡区域的所有点击都会 100% 透传给底层应用。
- **Monet 动态取色（Material You）**：Android 12+（API 31+）主界面与悬浮文字气泡均跟随系统壁纸 Monet 取色与深浅色模式自动切换（Android 8–11 回退至内置 Tokyo Night 深/浅色板），主界面启用 Edge-to-Edge。
- **息屏暂停与旋转钳位**：监听 `ACTION_SCREEN_OFF` / `ACTION_SCREEN_ON` 暂停与恢复 `tick` 调度以降低耗电；横竖屏旋转（`onConfigurationChanged`）时自动将桌宠坐标钳回可见屏幕范围。
- **网络安全加固**：默认禁用全局明文 HTTP（仅通过 `network_security_config.xml` 允许 `localhost` / `127.0.0.1` 用于本地 Ollama 调试）。
- **APK 自更新 Fail-Closed**：禁用自动重定向（最多 5 跳手动逐跳域名/协议/路径白名单校验），限制 APK（64 MiB）与 `.sha256`（16 KiB）大小；缺失、格式非法或校验不匹配 `.sha256` 一律中止并删除安装包。
- **内存与稳定性**：位图 `LruCache` 改为按字节计费（12 MiB 上限）；`test_ai_connection` 在全局互斥锁外执行网络请求避免 ANR；外部 PNG 使用有界 `O_NOFOLLOW` 读取；图包导入改为原子备份 + 失败回滚；`Release` 构建启用 R8 混淆与资源裁剪；前台服务通知改用单色透明矢量图标。

---

## 交互操作速查

| 操作 | 行为 |
| :--- | :--- |
| **单击宠物** | 戳一戳切换表情、Q 弹动效并弹出文字气泡 |
| **双击宠物（≤ 300ms）** | 切换透明打盹隐身模式（`0.36` 透明度 `sleepy`）/ 唤醒 |
| **长按（≥ 220ms）或滑动** | 切换 `drag` 动作并平滑拖拽，松手自动保存坐标 |
| **点击气泡或悬浮窗外区域** | 100% 透传给底层应用（不拦截触摸） |

---

## 安装与权限说明

从 [GitHub Releases](https://github.com/DDG667/hakimi-pet/releases/latest) 下载 `hakimi-pet-android-arm64-v8a.apk` 安装（Android 8.0+ / `arm64-v8a`）。

| 权限 | 用途 |
| :--- | :--- |
| `SYSTEM_ALERT_WINDOW` | 在其他应用上方显示悬浮桌宠（应用内提供一键跳转授权） |
| `FOREGROUND_SERVICE_SPECIAL_USE` + `POST_NOTIFICATIONS` | `FloatingPetService` 前台服务常驻通知，含隐身/唤醒与停止按钮 |
| `RECEIVE_BOOT_COMPLETED` | 可选开机自启（仅在用户开启且已授权悬浮窗时拉起） |
| `REQUEST_INSTALL_PACKAGES` | 可选应用内检查 GitHub Release 并校验 SHA-256 后拉起系统安装器（构建传 `-PdisableSelfUpdate` 会通过 `tools:node="remove"` 完全移除该权限） |

---

## 图包导入与对话记忆

- 在 **Packs（图包）** 标签页选择 `.zip` 图包即可自动校验（防 zip-slip / 路径穿越 / symlink / PNG 尺寸与体积限制）并原子导入 `<filesDir>/packs/<id>/`。
- 导入或切换图包失败时，原有图包会自动保留（原子备份回滚）。
- 对话与日常陪伴记忆按图包隔离，切换 Tab 不会丢失正在进行的对话回复。

---

## 本地构建

需要 Android NDK、JDK 17/21 与 `cargo-ndk`：

```bash
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --lib
cd android && ./gradlew --no-daemon assembleDebug
# 如需禁用应用内自更新并剔除 REQUEST_INSTALL_PACKAGES：
./gradlew --no-daemon -PdisableSelfUpdate assembleRelease
```

---

## 已知限制

- 当前预编译 Release 仅提供 `arm64-v8a` 架构 APK（与 Gradle `abiFilters` 对齐）。
- Android 端不包含终端 hook、MPRIS / SMTC 媒体监听与硬件温度监控，专注悬浮宠、拖拽/隐身、AI 对话与自定义图包。
