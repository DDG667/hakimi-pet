use crate::core::mood::Mood;
use crate::core::status::{HwStatus, TrackInfo};
use crate::core::update::UpdateStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl Language {
    pub fn resolve(spec: &str) -> Self {
        let norm = spec.trim().to_ascii_lowercase().replace('_', "-");
        if norm.is_empty() || norm == "auto" {
            return Self::detect_system();
        }
        if norm.starts_with("zh-tw")
            || norm.starts_with("zh-hk")
            || norm.starts_with("zh-hant")
            || norm == "tw"
            || norm == "hk"
        {
            return Language::ZhTw;
        }
        if norm.starts_with("zh") || norm == "cn" {
            return Language::ZhCn;
        }
        if norm.starts_with("ja") || norm == "jp" {
            return Language::Ja;
        }
        if norm.starts_with("en") {
            return Language::En;
        }
        Language::En
    }

    pub fn normalize_config_spec(spec: &str) -> String {
        let norm = spec.trim().to_ascii_lowercase().replace('_', "-");
        if norm == "auto" {
            return "auto".to_string();
        }
        Self::resolve(&norm).code().to_string()
    }

    pub fn detect_system() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let s = val.trim();
                if !s.is_empty() && !s.eq_ignore_ascii_case("C") && !s.eq_ignore_ascii_case("POSIX")
                {
                    let norm = s.to_ascii_lowercase().replace('_', "-");
                    if norm.starts_with("zh-tw")
                        || norm.starts_with("zh-hk")
                        || norm.starts_with("zh-hant")
                    {
                        return Language::ZhTw;
                    }
                    if norm.starts_with("zh") {
                        return Language::ZhCn;
                    }
                    if norm.starts_with("ja") {
                        return Language::Ja;
                    }
                    if norm.starts_with("en") {
                        return Language::En;
                    }
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            let mut buf = [0u16; 85];
            let len = unsafe {
                windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                )
            };
            if len > 1 {
                let name = String::from_utf16_lossy(&buf[..(len as usize - 1)])
                    .to_ascii_lowercase()
                    .replace('_', "-");
                if name.starts_with("zh-tw")
                    || name.starts_with("zh-hk")
                    || name.starts_with("zh-hant")
                {
                    return Language::ZhTw;
                }
                if name.starts_with("zh") {
                    return Language::ZhCn;
                }
                if name.starts_with("ja") {
                    return Language::Ja;
                }
                if name.starts_with("en") {
                    return Language::En;
                }
            }
        }
        Language::En
    }

    pub const fn code(self) -> &'static str {
        match self {
            Language::ZhCn => "zh-CN",
            Language::ZhTw => "zh-TW",
            Language::En => "en",
            Language::Ja => "ja",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Language::ZhCn => "简体中文",
            Language::ZhTw => "繁體中文",
            Language::En => "English",
            Language::Ja => "日本語",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Language::ZhCn => Language::ZhTw,
            Language::ZhTw => Language::En,
            Language::En => Language::Ja,
            Language::Ja => Language::ZhCn,
        }
    }
}

pub struct UiStrings {
    pub app_title: &'static str,
    pub status_playing: &'static str,
    pub status_idle: &'static str,
    pub tile_sleep_title: &'static str,
    pub tile_sleep_sub: &'static str,
    pub tile_pose_title: &'static str,
    pub tile_pose_sub: &'static str,
    pub tile_pomo_title: &'static str,
    pub tile_settings_title: &'static str,
    pub tile_settings_sub: &'static str,
    pub row_roast: &'static str,
    pub btn_reset: &'static str,
    pub btn_quit: &'static str,
    pub btn_back: &'static str,
    pub settings_title: &'static str,
    pub btn_defaults: &'static str,
    pub row_language: &'static str,
    pub slider_scale: &'static str,
    pub slider_normal_op: &'static str,
    pub slider_stealth_op: &'static str,
    pub sw_fullscreen: &'static str,
    pub sw_media_toast: &'static str,
    pub sw_late_night: &'static str,
    pub sw_animations: &'static str,
    pub sw_autostart: &'static str,
    pub sw_hw_monitor: &'static str,
    pub hw_settings_title: &'static str,
    pub hw_slider_gpu_temp: &'static str,
    pub hw_slider_ram_pct: &'static str,
    pub hw_slider_poll: &'static str,
    pub hw_slider_cooldown: &'static str,
    pub hw_chip_gpu_alert: &'static str,
    pub hw_chip_ram_alert: &'static str,
    pub hw_status_off: &'static str,
    pub hw_status_waiting: &'static str,
    pub sw_ai: &'static str,
    pub ai_settings_title: &'static str,
    pub btn_test: &'static str,
    pub ai_row_enable: &'static str,
    pub ai_row_provider: &'static str,
    pub btn_paste_key_url: &'static str,
    pub btn_open_config: &'static str,
    pub slider_ai_chance: &'static str,
    pub slider_ai_cooldown: &'static str,
    pub chip_poke: &'static str,
    pub chip_media: &'static str,
    pub chip_alerts: &'static str,
    pub chip_pomo: &'static str,
    pub chip_night: &'static str,
    pub badge_configure: &'static str,
    pub badge_ready: &'static str,
    pub badge_local: &'static str,
    pub badge_env: &'static str,
    pub badge_missing: &'static str,
    pub ai_providers_title: &'static str,
    pub ai_formats_title: &'static str,
    pub ai_models_title: &'static str,
    pub ai_memory_title: &'static str,
    pub mem_sec_turns: &'static str,
    pub mem_sec_context: &'static str,
    pub mem_sec_summary: &'static str,
    pub mem_sec_compact: &'static str,
    pub btn_paste_short: &'static str,
    pub fmt_auto_sub: &'static str,
    pub ai_row_memory: &'static str,
    pub btn_clear_short: &'static str,
    pub btn_confirm_clear_short: &'static str,
    pub btn_clear_memory: &'static str,
    pub btn_confirm_clear: &'static str,
    pub btn_cancel: &'static str,
    pub badge_off: &'static str,
    pub row_packs: &'static str,
    pub packs_title: &'static str,
    pub btn_reload_packs: &'static str,
    pub btn_import_pack_zip: &'static str,
    pub badge_builtin: &'static str,
    pub badge_invalid: &'static str,
    pub btn_reset_pack_memory: &'static str,
    pub row_about: &'static str,
    pub about_title: &'static str,
    pub about_tagline: &'static str,
    pub about_author: &'static str,
    pub about_repo: &'static str,
    pub btn_check_update: &'static str,
    pub btn_install_update: &'static str,
    pub btn_open_releases: &'static str,
    pub badge_update_new: &'static str,
    pub ai_dialog_title: &'static str,
    pub btn_copy_fix: &'static str,
    pub btn_copied: &'static str,
    pub btn_close: &'static str,
    pub btn_follow_up: &'static str,
    pub btn_followup_explain: &'static str,
    pub btn_followup_alt: &'static str,
    pub btn_followup_clip: &'static str,
    pub btn_followup_cli: &'static str,
    pub ai_followup_thinking: &'static str,
    pub ai_followup_clip_empty: &'static str,
    pub ai_followup_cmd_hint: &'static str,
}

pub fn ui_strings(lang: Language) -> UiStrings {
    match lang {
        Language::ZhCn => UiStrings {
            app_title: "🐾 哈基米",
            status_playing: "🎵 播放中",
            status_idle: "待命",
            tile_sleep_title: "🌙 打盹",
            tile_sleep_sub: "透明静默休眠",
            tile_pose_title: "🎭 换动作",
            tile_pose_sub: "随机切表情",
            tile_pomo_title: "🍅 番茄钟",
            tile_settings_title: "⚙️ 偏好设置",
            tile_settings_sub: "缩放·透明·语言",
            row_roast: "💬 终端翻车吐槽",
            btn_reset: "📍 归位",
            btn_quit: "💤 下班",
            btn_back: "← 返回",
            settings_title: "偏好设置",
            btn_defaults: "重置",
            row_language: "🌐 界面语言",
            slider_scale: "📏 缩放尺寸",
            slider_normal_op: "🫧 正常透明度",
            slider_stealth_op: "🌙 打盹透明度",
            sw_fullscreen: "🎮 全屏自动隐身",
            sw_media_toast: "🎵 切歌气泡播报",
            sw_late_night: "🌙 深夜催睡提醒",
            sw_animations: "✨ 弹性微动效",
            sw_autostart: "🚀 开机自启动",
            sw_hw_monitor: "📊 硬件负载监控",
            hw_settings_title: "硬件负载监控",
            hw_slider_gpu_temp: "🔥 GPU 高温阈值",
            hw_slider_ram_pct: "🧠 内存高占阈值",
            hw_slider_poll: "🔄 采集间隔",
            hw_slider_cooldown: "⏱️ 预警冷却",
            hw_chip_gpu_alert: "🔥 GPU 提醒",
            hw_chip_ram_alert: "🧠 内存提醒",
            hw_status_off: "监控已关闭",
            hw_status_waiting: "采集中…",
            sw_ai: "🤖 AI 灵动陪伴",
            ai_settings_title: "AI 灵动伴侣",
            btn_test: "测试",
            ai_row_enable: "🤖 启用日常陪伴",
            ai_row_provider: "🌐 服务商",
            btn_paste_key_url: "📋 粘贴 Key/URL",
            btn_open_config: "📝 编辑配置",
            slider_ai_chance: "🎲 戳宠 AI 概率",
            slider_ai_cooldown: "⏱️ 触发冷却",
            chip_poke: "戳宠",
            chip_media: "切歌",
            chip_alerts: "告警",
            chip_pomo: "番茄",
            chip_night: "深夜",
            badge_configure: "配置",
            badge_ready: "已配",
            badge_local: "本地",
            badge_env: "环境",
            badge_missing: "缺Key",
            ai_providers_title: "选择服务商",
            ai_formats_title: "选择协议格式",
            ai_models_title: "选择模型",
            ai_memory_title: "上下文记忆",
            mem_sec_turns: "保留轮数（∞ 按上下文大小压缩）",
            mem_sec_context: "上下文上限（字符）",
            mem_sec_summary: "摘要上限（字符）",
            mem_sec_compact: "触发压缩比例",
            btn_paste_short: "粘贴",
            fmt_auto_sub: "按服务商/URL自动识别",
            ai_row_memory: "🧠 上下文记忆",
            btn_clear_short: "🧹 清空",
            btn_confirm_clear_short: "⚠️ 确认?",
            btn_clear_memory: "🧹 清空上下文记忆",
            btn_confirm_clear: "⚠️ 确认清空",
            btn_cancel: "取消",
            badge_off: "关闭",
            row_packs: "🎭 角色与图包",
            packs_title: "角色与图包",
            btn_reload_packs: "🔄 重载",
            btn_import_pack_zip: "📦 导入 .zip 图包",
            badge_builtin: "内置",
            badge_invalid: "无效",
            btn_reset_pack_memory: "🧹 重置当前角色记忆",
            row_about: "ℹ️ 关于",
            about_title: "关于",
            about_tagline: "跨平台轻量化桌宠 · Rust",
            about_author: "👤 作者",
            about_repo: "📦 仓库",
            btn_check_update: "🔄 检测更新",
            btn_install_update: "⬇️ 一键更新",
            btn_open_releases: "🚀 发布页",
            badge_update_new: "🆕 更新",
            ai_dialog_title: "🤖 AI 排错方案",
            btn_copy_fix: "📋 复制方案",
            btn_copied: "✅ 已复制",
            btn_close: "关闭",
            btn_follow_up: "💬 追问",
            btn_followup_explain: "💡 详细解释原因",
            btn_followup_alt: "🔀 换个稳妥方案",
            btn_followup_clip: "📋 剪贴板追问",
            btn_followup_cli: "🖥️ 复制终端续聊",
            ai_followup_thinking: "🤔 哈基米正在思考追问…",
            ai_followup_clip_empty: "剪贴板为空：先复制报错日志或问题再点追问，喵~",
            ai_followup_cmd_hint: "✅ 已复制续聊命令，粘贴到终端即可继续多轮对话",
        },
        Language::ZhTw => UiStrings {
            app_title: "🐾 哈基米",
            status_playing: "🎵 播放中",
            status_idle: "待命",
            tile_sleep_title: "🌙 打盹",
            tile_sleep_sub: "透明靜默休眠",
            tile_pose_title: "🎭 換動作",
            tile_pose_sub: "隨機切表情",
            tile_pomo_title: "🍅 番茄鐘",
            tile_settings_title: "⚙️ 偏好設定",
            tile_settings_sub: "縮放·透明·語言",
            row_roast: "💬 終端翻車吐槽",
            btn_reset: "📍 歸位",
            btn_quit: "💤 下班",
            btn_back: "← 返回",
            settings_title: "偏好設定",
            btn_defaults: "重設",
            row_language: "🌐 介面語言",
            slider_scale: "📏 縮放尺寸",
            slider_normal_op: "🫧 正常透明度",
            slider_stealth_op: "🌙 打盹透明度",
            sw_fullscreen: "🎮 全螢幕自動隱身",
            sw_media_toast: "🎵 切歌氣泡播報",
            sw_late_night: "🌙 深夜催睡提醒",
            sw_animations: "✨ 彈性微動效",
            sw_autostart: "🚀 開機自啟動",
            sw_hw_monitor: "📊 硬體負載監控",
            hw_settings_title: "硬體負載監控",
            hw_slider_gpu_temp: "🔥 GPU 高溫閾值",
            hw_slider_ram_pct: "🧠 記憶體高佔閾值",
            hw_slider_poll: "🔄 採集間隔",
            hw_slider_cooldown: "⏱️ 預警冷卻",
            hw_chip_gpu_alert: "🔥 GPU 提醒",
            hw_chip_ram_alert: "🧠 記憶體提醒",
            hw_status_off: "監控已關閉",
            hw_status_waiting: "採集中…",
            sw_ai: "🤖 AI 靈動陪伴",
            ai_settings_title: "AI 靈動伴侶",
            btn_test: "測試",
            ai_row_enable: "🤖 啟用日常陪伴",
            ai_row_provider: "🌐 服務商",
            btn_paste_key_url: "📋 貼上 Key/URL",
            btn_open_config: "📝 編輯設定",
            slider_ai_chance: "🎲 戳寵 AI 機率",
            slider_ai_cooldown: "⏱️ 觸發冷卻",
            chip_poke: "戳寵",
            chip_media: "切歌",
            chip_alerts: "告警",
            chip_pomo: "番茄",
            chip_night: "深夜",
            badge_configure: "設定",
            badge_ready: "已設",
            badge_local: "本機",
            badge_env: "環境",
            badge_missing: "缺Key",
            ai_providers_title: "選擇服務商",
            ai_formats_title: "選擇協議格式",
            ai_models_title: "選擇模型",
            ai_memory_title: "上下文記憶",
            mem_sec_turns: "保留輪數（∞ 依上下文大小壓縮）",
            mem_sec_context: "上下文上限（字元）",
            mem_sec_summary: "摘要上限（字元）",
            mem_sec_compact: "觸發壓縮比例",
            btn_paste_short: "貼上",
            fmt_auto_sub: "依服務商/URL自動判斷",
            ai_row_memory: "🧠 上下文記憶",
            btn_clear_short: "🧹 清空",
            btn_confirm_clear_short: "⚠️ 確認?",
            btn_clear_memory: "🧹 清空上下文記憶",
            btn_confirm_clear: "⚠️ 確認清空",
            btn_cancel: "取消",
            badge_off: "關閉",
            row_packs: "🎭 角色與圖包",
            packs_title: "角色與圖包",
            btn_reload_packs: "🔄 重載",
            btn_import_pack_zip: "📦 匯入 .zip 圖包",
            badge_builtin: "內建",
            badge_invalid: "無效",
            btn_reset_pack_memory: "🧹 重置當前角色記憶",
            row_about: "ℹ️ 關於",
            about_title: "關於",
            about_tagline: "跨平台輕量化桌寵 · Rust",
            about_author: "👤 作者",
            about_repo: "📦 倉庫",
            btn_check_update: "🔄 檢測更新",
            btn_install_update: "⬇️ 一鍵更新",
            btn_open_releases: "🚀 發布頁",
            badge_update_new: "🆕 更新",
            ai_dialog_title: "🤖 AI 排錯方案",
            btn_copy_fix: "📋 複製方案",
            btn_copied: "✅ 已複製",
            btn_close: "關閉",
            btn_follow_up: "💬 追問",
            btn_followup_explain: "💡 詳細解釋原因",
            btn_followup_alt: "🔀 換個穩妥方案",
            btn_followup_clip: "📋 剪貼簿追問",
            btn_followup_cli: "🖥️ 複製終端續聊",
            ai_followup_thinking: "🤔 哈基米正在思考追問…",
            ai_followup_clip_empty: "剪貼簿為空：先複製報錯日誌或問題再點追問，喵~",
            ai_followup_cmd_hint: "✅ 已複製續聊指令，貼到終端即可繼續多輪對話",
        },
        Language::En => UiStrings {
            app_title: "🐾 Hakimi",
            status_playing: "🎵 Playing",
            status_idle: "Ready",
            tile_sleep_title: "🌙 Snooze",
            tile_sleep_sub: "Silent stealth",
            tile_pose_title: "🎭 Pose",
            tile_pose_sub: "Random mood",
            tile_pomo_title: "🍅 Focus",
            tile_settings_title: "⚙️ Settings",
            tile_settings_sub: "Scale · Opacity",
            row_roast: "💬 Terminal Roast",
            btn_reset: "📍 Home",
            btn_quit: "💤 Quit",
            btn_back: "← Back",
            settings_title: "Settings",
            btn_defaults: "Reset",
            row_language: "🌐 Language",
            slider_scale: "📏 Pet Scale",
            slider_normal_op: "🫧 Opacity",
            slider_stealth_op: "🌙 Snooze Opacity",
            sw_fullscreen: "🎮 Fullscreen Hide",
            sw_media_toast: "🎵 Track Toast",
            sw_late_night: "🌙 Late-Night Care",
            sw_animations: "✨ Animations",
            sw_autostart: "🚀 Launch at Login",
            sw_hw_monitor: "📊 Hardware Monitor",
            hw_settings_title: "Hardware Monitor",
            hw_slider_gpu_temp: "🔥 GPU Alert Temp",
            hw_slider_ram_pct: "🧠 RAM Alert Limit",
            hw_slider_poll: "🔄 Poll Interval",
            hw_slider_cooldown: "⏱️ Alert Cooldown",
            hw_chip_gpu_alert: "🔥 GPU Alert",
            hw_chip_ram_alert: "🧠 RAM Alert",
            hw_status_off: "Monitor Off",
            hw_status_waiting: "Sampling…",
            sw_ai: "🤖 AI Companion",
            ai_settings_title: "AI Companion",
            btn_test: "Test",
            ai_row_enable: "🤖 Enable AI",
            ai_row_provider: "🌐 Provider",
            btn_paste_key_url: "📋 Paste Key/URL",
            btn_open_config: "📝 Edit Config",
            slider_ai_chance: "🎲 Poke AI Chance",
            slider_ai_cooldown: "⏱️ Cooldown",
            chip_poke: "Poke",
            chip_media: "Media",
            chip_alerts: "Alerts",
            chip_pomo: "Focus",
            chip_night: "Night",
            badge_configure: "Setup",
            badge_ready: "Ready",
            badge_local: "Local",
            badge_env: "Env",
            badge_missing: "NoKey",
            ai_providers_title: "Select Provider",
            ai_formats_title: "Endpoint Format",
            ai_models_title: "Select Model",
            ai_memory_title: "Memory & Context",
            mem_sec_turns: "Max Turns (∞ = by context size)",
            mem_sec_context: "Context Limit (chars)",
            mem_sec_summary: "Summary Limit (chars)",
            mem_sec_compact: "Compact Threshold",
            btn_paste_short: "Paste",
            fmt_auto_sub: "Detect from URL / preset",
            ai_row_memory: "🧠 Memory",
            btn_clear_short: "🧹 Clear",
            btn_confirm_clear_short: "⚠️ Sure?",
            btn_clear_memory: "🧹 Clear Memory",
            btn_confirm_clear: "⚠️ Confirm Clear",
            btn_cancel: "Cancel",
            badge_off: "Off",
            row_packs: "🎭 Character Packs",
            packs_title: "Character Packs",
            btn_reload_packs: "🔄 Reload",
            btn_import_pack_zip: "📦 Import .zip Pack",
            badge_builtin: "Built-in",
            badge_invalid: "Invalid",
            btn_reset_pack_memory: "🧹 Reset Pack Memory",
            row_about: "ℹ️ About",
            about_title: "About",
            about_tagline: "Lightweight Desktop Pet · Rust",
            about_author: "👤 Author",
            about_repo: "📦 Repo",
            btn_check_update: "🔄 Check Update",
            btn_install_update: "⬇️ Update Now",
            btn_open_releases: "🚀 Releases",
            badge_update_new: "🆕 Update",
            ai_dialog_title: "🤖 AI Diagnosis",
            btn_copy_fix: "📋 Copy Fix",
            btn_copied: "✅ Copied",
            btn_close: "Close",
            btn_follow_up: "💬 Follow-up",
            btn_followup_explain: "💡 Explain Deeper",
            btn_followup_alt: "🔀 Alternative Fix",
            btn_followup_clip: "📋 Ask Clipboard",
            btn_followup_cli: "🖥️ Copy CLI Chat",
            ai_followup_thinking: "🤔 Thinking on your follow-up…",
            ai_followup_clip_empty: "Clipboard is empty — copy a question or error first, nya~",
            ai_followup_cmd_hint: "✅ Copied CLI command — paste in terminal to continue",
        },
        Language::Ja => UiStrings {
            app_title: "🐾 ハキミ",
            status_playing: "🎵 再生中",
            status_idle: "待機",
            tile_sleep_title: "🌙 お昼寝",
            tile_sleep_sub: "半透明ステルス",
            tile_pose_title: "🎭 ポーズ",
            tile_pose_sub: "ランダム切替",
            tile_pomo_title: "🍅 ポモドーロ",
            tile_settings_title: "⚙️ 設定",
            tile_settings_sub: "拡大·透明·言語",
            row_roast: "💬 端末ツッコミ",
            btn_reset: "📍 元の位置",
            btn_quit: "💤 終了",
            btn_back: "← 戻る",
            settings_title: "設定",
            btn_defaults: "初期化",
            row_language: "🌐 表示言語",
            slider_scale: "📏 サイズ倍率",
            slider_normal_op: "🫧 通常不透明度",
            slider_stealth_op: "🌙 お昼寝不透明度",
            sw_fullscreen: "🎮 全画面で隠す",
            sw_media_toast: "🎵 曲名トースト",
            sw_late_night: "🌙 深夜おやすみ通知",
            sw_animations: "✨ アニメーション",
            sw_autostart: "🚀 自動起動",
            sw_hw_monitor: "📊 ハードウェア監視",
            hw_settings_title: "ハードウェア監視",
            hw_slider_gpu_temp: "🔥 GPU 高温しきい値",
            hw_slider_ram_pct: "🧠 RAM 警告しきい値",
            hw_slider_poll: "🔄 取得間隔",
            hw_slider_cooldown: "⏱️ 警告クールダウン",
            hw_chip_gpu_alert: "🔥 GPU 警告",
            hw_chip_ram_alert: "🧠 RAM 警告",
            hw_status_off: "監視オフ",
            hw_status_waiting: "取得中…",
            sw_ai: "🤖 AI コンパニオン",
            ai_settings_title: "AI コンパニオン",
            btn_test: "テスト",
            ai_row_enable: "🤖 AI 有効",
            ai_row_provider: "🌐 プロバイダ",
            btn_paste_key_url: "📋 Key/URL貼付",
            btn_open_config: "📝 設定を開く",
            slider_ai_chance: "🎲 AI 反応確率",
            slider_ai_cooldown: "⏱️ クールダウン",
            chip_poke: "つつく",
            chip_media: "音楽",
            chip_alerts: "警告",
            chip_pomo: "集中",
            chip_night: "深夜",
            badge_configure: "設定",
            badge_ready: "済",
            badge_local: "Local",
            badge_env: "Env",
            badge_missing: "要Key",
            ai_providers_title: "プロバイダ選択",
            ai_formats_title: "プロトコル選択",
            ai_models_title: "モデル選択",
            ai_memory_title: "文脈記憶設定",
            mem_sec_turns: "保持ターン数（∞は容量で圧縮）",
            mem_sec_context: "コンテキスト上限（文字）",
            mem_sec_summary: "要約上限（文字）",
            mem_sec_compact: "圧縮トリガー割合",
            btn_paste_short: "貼付",
            fmt_auto_sub: "URLから自動判定",
            ai_row_memory: "🧠 文脈記憶",
            btn_clear_short: "🧹 消去",
            btn_confirm_clear_short: "⚠️ 確認?",
            btn_clear_memory: "🧹 文脈記憶を消去",
            btn_confirm_clear: "⚠️ 消去を確定",
            btn_cancel: "キャンセル",
            badge_off: "オフ",
            row_packs: "🎭 キャラパック",
            packs_title: "キャラパック",
            btn_reload_packs: "🔄 再読込",
            btn_import_pack_zip: "📦 .zip パック導入",
            badge_builtin: "内蔵",
            badge_invalid: "無効",
            btn_reset_pack_memory: "🧹 このキャラの記憶を消去",
            row_about: "ℹ️ アプリについて",
            about_title: "アプリについて",
            about_tagline: "軽量デスクトップペット · Rust",
            about_author: "👤 作者",
            about_repo: "📦 リポジトリ",
            btn_check_update: "🔄 更新確認",
            btn_install_update: "⬇️ 今すぐ更新",
            btn_open_releases: "🚀 リリース",
            badge_update_new: "🆕 更新",
            ai_dialog_title: "🤖 AI 診断結果",
            btn_copy_fix: "📋 コピー",
            btn_copied: "✅ コピー済",
            btn_close: "閉じる",
            btn_follow_up: "💬 質問する",
            btn_followup_explain: "💡 原因を詳しく",
            btn_followup_alt: "🔀 別案を提案",
            btn_followup_clip: "📋 クリップボード質問",
            btn_followup_cli: "🖥️ 端末で続行",
            ai_followup_thinking: "🤔 追加の質問を思考中…",
            ai_followup_clip_empty:
                "クリップボードが空にゃ：質問やエラーをコピーしてから押してにゃ〜",
            ai_followup_cmd_hint: "✅ 続行コマンドをコピー済み、端末に貼って続けてにゃ",
        },
    }
}

pub fn format_about_update_status(lang: Language, status: &UpdateStatus, cur_ver: &str) -> String {
    match (lang, status) {
        (Language::ZhCn, UpdateStatus::Idle) => format!("当前版本 v{cur_ver} · 点击下方检测更新"),
        (Language::ZhTw, UpdateStatus::Idle) => format!("目前版本 v{cur_ver} · 點擊下方檢測更新"),
        (Language::En, UpdateStatus::Idle) => format!("Version v{cur_ver} · Click below to check"),
        (Language::Ja, UpdateStatus::Idle) => format!("現在 v{cur_ver} · 下のボタンで更新確認"),

        (Language::ZhCn, UpdateStatus::Checking) => "🔄 正在连接 GitHub 检测更新…".to_string(),
        (Language::ZhTw, UpdateStatus::Checking) => "🔄 正在連線 GitHub 檢測更新…".to_string(),
        (Language::En, UpdateStatus::Checking) => "🔄 Checking GitHub for updates…".to_string(),
        (Language::Ja, UpdateStatus::Checking) => "🔄 GitHub で更新を確認中にゃ…".to_string(),

        (Language::ZhCn, UpdateStatus::UpToDate { latest }) => {
            format!("✅ 已是最新版本 ({latest})")
        }
        (Language::ZhTw, UpdateStatus::UpToDate { latest }) => {
            format!("✅ 已是最新版本 ({latest})")
        }
        (Language::En, UpdateStatus::UpToDate { latest }) => {
            format!("✅ Up to date ({latest})")
        }
        (Language::Ja, UpdateStatus::UpToDate { latest }) => {
            format!("✅ 最新バージョンにゃ ({latest})")
        }

        (Language::ZhCn, UpdateStatus::Available { latest, .. }) => {
            format!("🎉 发现新版本 {latest}！点击一键更新")
        }
        (Language::ZhTw, UpdateStatus::Available { latest, .. }) => {
            format!("🎉 發現新版本 {latest}！點擊一鍵更新")
        }
        (Language::En, UpdateStatus::Available { latest, .. }) => {
            format!("🎉 Update {latest} available! Click to install")
        }
        (Language::Ja, UpdateStatus::Available { latest, .. }) => {
            format!("🎉 新バージョン {latest} あり！クリックで更新")
        }

        (
            Language::ZhCn,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Downloading,
                ..
            },
        ) => "⬇️ 正在下载更新包与校验文件…".to_string(),
        (
            Language::ZhTw,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Downloading,
                ..
            },
        ) => "⬇️ 正在下載更新包與校驗檔…".to_string(),
        (
            Language::En,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Downloading,
                ..
            },
        ) => "⬇️ Downloading update & checksums…".to_string(),
        (
            Language::Ja,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Downloading,
                ..
            },
        ) => "⬇️ 更新とチェックサムを取得中…".to_string(),

        (
            Language::ZhCn,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Verifying,
                ..
            },
        ) => "🔐 正在校验 SHA-256 完整性…".to_string(),
        (
            Language::ZhTw,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Verifying,
                ..
            },
        ) => "🔐 正在校驗 SHA-256 完整性…".to_string(),
        (
            Language::En,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Verifying,
                ..
            },
        ) => "🔐 Verifying SHA-256 checksum…".to_string(),
        (
            Language::Ja,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Verifying,
                ..
            },
        ) => "🔐 SHA-256 検証中…".to_string(),

        (
            Language::ZhCn,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Installing,
                ..
            },
        ) => "📦 正在替换可执行文件…".to_string(),
        (
            Language::ZhTw,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Installing,
                ..
            },
        ) => "📦 正在替換執行檔…".to_string(),
        (
            Language::En,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Installing,
                ..
            },
        ) => "📦 Replacing executable…".to_string(),
        (
            Language::Ja,
            UpdateStatus::Updating {
                stage: crate::core::update::UpdateStage::Installing,
                ..
            },
        ) => "📦 実行ファイルを更新中…".to_string(),

        (Language::ZhCn, UpdateStatus::Restarting { latest }) => {
            format!("🚀 已更新至 {latest}，正在平滑重启…")
        }
        (Language::ZhTw, UpdateStatus::Restarting { latest }) => {
            format!("🚀 已更新至 {latest}，正在平滑重啟…")
        }
        (Language::En, UpdateStatus::Restarting { latest }) => {
            format!("🚀 Updated to {latest}, restarting…")
        }
        (Language::Ja, UpdateStatus::Restarting { latest }) => {
            format!("🚀 {latest} に更新済み、再起動中…")
        }

        (Language::ZhCn, UpdateStatus::Error(_)) => "⚠️ 更新失败，请检查网络或权限".to_string(),
        (Language::ZhTw, UpdateStatus::Error(_)) => "⚠️ 更新失敗，請檢查網路或權限".to_string(),
        (Language::En, UpdateStatus::Error(_)) => {
            "⚠️ Update failed — check network/perms".to_string()
        }
        (Language::Ja, UpdateStatus::Error(_)) => "⚠️ 更新失敗（通信・権限を確認）".to_string(),
    }
}

pub fn msg_update_up_to_date(lang: Language, latest: &str) -> String {
    match lang {
        Language::ZhCn => format!("✅ 已经是最新版本啦 ({latest})，喵~"),
        Language::ZhTw => format!("✅ 已經是最新版本啦 ({latest})，喵~"),
        Language::En => format!("✅ Already up to date ({latest}), nya~"),
        Language::Ja => format!("✅ もう最新バージョンだにゃ ({latest})！"),
    }
}

pub fn msg_update_available(lang: Language, latest: &str) -> String {
    match lang {
        Language::ZhCn => format!("🎉 发现新版本 {latest}！点击气泡前往下载 ↗"),
        Language::ZhTw => format!("🎉 發現新版本 {latest}！點擊氣泡前往下載 ↗"),
        Language::En => format!("🎉 New version {latest} found! Click to download ↗"),
        Language::Ja => format!("🎉 新バージョン {latest} 発見！クリックで開くにゃ ↗"),
    }
}

pub fn msg_update_failed(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "⚠️ 检测更新失败了，稍后再试试吧，喵…",
        Language::ZhTw => "⚠️ 檢測更新失敗了，稍後再試試吧，喵…",
        Language::En => "⚠️ Failed to check for updates — try again later, nya…",
        Language::Ja => "⚠️ 更新確認に失敗したにゃ…またあとで試してにゃ。",
    }
}

pub fn msg_autostart_failed(lang: Language, err: &str) -> String {
    match lang {
        Language::ZhCn => format!("⚠️ 开机自启切换失败：{err}"),
        Language::ZhTw => format!("⚠️ 開機自啟切換失敗：{err}"),
        Language::En => format!("⚠️ Autostart toggle failed: {err}"),
        Language::Ja => format!("⚠️ 自動起動の切替に失敗：{err}"),
    }
}

pub fn msg_update_error_detail(lang: Language, err: &str) -> String {
    let short: String = err.split_whitespace().collect::<Vec<_>>().join(" ");
    let clipped = if short.chars().count() > 64 {
        let mut s: String = short.chars().take(63).collect();
        s.push('…');
        s
    } else {
        short
    };
    match lang {
        Language::ZhCn => format!("⚠️ 更新失败：{clipped}"),
        Language::ZhTw => format!("⚠️ 更新失敗：{clipped}"),
        Language::En => format!("⚠️ Update failed: {clipped}"),
        Language::Ja => format!("⚠️ 更新失敗：{clipped}"),
    }
}

pub fn format_memory_turns_badge(
    lang: Language,
    turns: usize,
    unlimited: bool,
    used: usize,
) -> String {
    if unlimited {
        return if used > 0 {
            format!("{used}/∞")
        } else {
            "∞".to_string()
        };
    }
    if turns == 0 {
        return ui_strings(lang).badge_off.to_string();
    }
    match (lang, used > 0) {
        (Language::ZhCn | Language::ZhTw, true) => format!("{used}/{turns}轮"),
        (Language::ZhCn | Language::ZhTw, false) => format!("{turns}轮"),
        (Language::En, true) => format!("{used}/{turns}T"),
        (Language::En, false) => format!("{turns}T"),
        (Language::Ja, true) => format!("{used}/{turns}回"),
        (Language::Ja, false) => format!("{turns}回"),
    }
}

pub fn msg_ai_memory_cleared(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "🧹 已清空 AI 上下文记忆，重新开始对话啦，喵！",
        Language::ZhTw => "🧹 已清空 AI 上下文記憶，重新開始對話啦，喵！",
        Language::En => "🧹 Cleared AI conversation memory — fresh start, nya!",
        Language::Ja => "🧹 AI の文脈記憶をリセットしたにゃ！",
    }
}

pub fn format_pomo_tile_sub(lang: Language, rem_secs: Option<u64>, default_mins: u64) -> String {
    match (lang, rem_secs) {
        (Language::ZhCn, Some(r)) => format!("剩 {:02}:{:02}", r / 60, r % 60),
        (Language::ZhCn, None) => format!("{default_mins} 分钟专注"),
        (Language::ZhTw, Some(r)) => format!("剩 {:02}:{:02}", r / 60, r % 60),
        (Language::ZhTw, None) => format!("{default_mins} 分鐘專注"),
        (Language::En, Some(r)) => format!("{:02}:{:02} left", r / 60, r % 60),
        (Language::En, None) => format!("{default_mins} min timer"),
        (Language::Ja, Some(r)) => format!("残り {:02}:{:02}", r / 60, r % 60),
        (Language::Ja, None) => format!("{default_mins} 分集中"),
    }
}

pub fn format_hw_summary(lang: Language, hw: &HwStatus) -> String {
    let mut parts = Vec::new();
    match lang {
        Language::ZhCn => {
            if let Some(gpu) = hw.gpu_temp {
                parts.push(format!("GPU {gpu}°C"));
            } else if hw.dgpu_asleep {
                if let Some(cpu) = hw.cpu_temp {
                    parts.push(format!("CPU {cpu}°C (独显休眠)"));
                } else {
                    parts.push("独显休眠中".to_string());
                }
            } else if let Some(cpu) = hw.cpu_temp {
                parts.push(format!("CPU {cpu}°C"));
            }
            if let Some(ram) = hw.ram_pct {
                parts.push(format!("内存 {ram}%"));
            }
            if parts.is_empty() {
                "系统运行中".to_string()
            } else {
                parts.join(" · ")
            }
        }
        Language::ZhTw => {
            if let Some(gpu) = hw.gpu_temp {
                parts.push(format!("GPU {gpu}°C"));
            } else if hw.dgpu_asleep {
                if let Some(cpu) = hw.cpu_temp {
                    parts.push(format!("CPU {cpu}°C (獨顯休眠)"));
                } else {
                    parts.push("獨顯休眠中".to_string());
                }
            } else if let Some(cpu) = hw.cpu_temp {
                parts.push(format!("CPU {cpu}°C"));
            }
            if let Some(ram) = hw.ram_pct {
                parts.push(format!("記憶體 {ram}%"));
            }
            if parts.is_empty() {
                "系統運行中".to_string()
            } else {
                parts.join(" · ")
            }
        }
        Language::En => {
            if let Some(gpu) = hw.gpu_temp {
                parts.push(format!("GPU {gpu}°C"));
            } else if hw.dgpu_asleep {
                if let Some(cpu) = hw.cpu_temp {
                    parts.push(format!("CPU {cpu}°C (dGPU asleep)"));
                } else {
                    parts.push("dGPU asleep".to_string());
                }
            } else if let Some(cpu) = hw.cpu_temp {
                parts.push(format!("CPU {cpu}°C"));
            }
            if let Some(ram) = hw.ram_pct {
                parts.push(format!("RAM {ram}%"));
            }
            if parts.is_empty() {
                "System OK".to_string()
            } else {
                parts.join(" · ")
            }
        }
        Language::Ja => {
            if let Some(gpu) = hw.gpu_temp {
                parts.push(format!("GPU {gpu}°C"));
            } else if hw.dgpu_asleep {
                if let Some(cpu) = hw.cpu_temp {
                    parts.push(format!("CPU {cpu}°C (dGPU休止)"));
                } else {
                    parts.push("dGPU休止中".to_string());
                }
            } else if let Some(cpu) = hw.cpu_temp {
                parts.push(format!("CPU {cpu}°C"));
            }
            if let Some(ram) = hw.ram_pct {
                parts.push(format!("メモリ {ram}%"));
            }
            if parts.is_empty() {
                "稼働中".to_string()
            } else {
                parts.join(" · ")
            }
        }
    }
}

pub fn msg_welcome(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "🐾 哈基米来报到啦！左键戳我互动，长按可随意拖动，右键打开⚙️菜单与设置，喵~",
        Language::ZhTw => "🐾 哈基米來報到啦！左鍵戳我互動，長按可隨意拖動，右鍵開啟⚙️選單與設定，喵~",
        Language::En => "🐾 Hakimi is on duty! Click to poke, hold to drag me around, right-click for ⚙️ menu & settings, nya~",
        Language::Ja => "🐾 ハキミ参上だにゃ！クリックで反応、長押しで移動、右クリックで⚙️メニューと設定が開くにゃ〜",
    }
}

fn pick_non_repeating(pool: &[(Mood, &'static str)], avoid: Option<&str>) -> (Mood, &'static str) {
    if pool.len() <= 1 {
        return pool[0];
    }
    if let Some(prev) = avoid {
        let count = pool.iter().filter(|(_, t)| *t != prev).count();
        if count > 0 {
            let mut idx = fastrand::usize(..count);
            for &item in pool {
                if item.1 != prev {
                    if idx == 0 {
                        return item;
                    }
                    idx -= 1;
                }
            }
        }
    }
    pool[fastrand::usize(..pool.len())]
}

pub fn pick_drag_drop_reaction(
    lang: Language,
    near_top: bool,
    near_left: bool,
    near_home: bool,
    avoid: Option<&str>,
) -> (Mood, &'static str) {
    if fastrand::f32() < 0.35 {
        let pos_pool: Option<&[(Mood, &'static str)]> = if near_top {
            Some(match lang {
                Language::ZhCn => &[
                    (Mood::Sparkle, "站得高看得远！在这里监工一览无余，喵~"),
                    (Mood::Laugh, "挂在屏幕顶上感觉像在走钢丝呢，喵~"),
                ],
                Language::ZhTw => &[
                    (Mood::Sparkle, "站得高看得遠！在這裡監工一覽無餘，喵~"),
                    (Mood::Laugh, "掛在螢幕頂上感覺像在走鋼絲呢，喵~"),
                ],
                Language::En => &[
                    (
                        Mood::Sparkle,
                        "High ground acquired — I can see everything from up here, nya~",
                    ),
                    (
                        Mood::Laugh,
                        "Hanging out near the top feels like walking a tightrope, nya~",
                    ),
                ],
                Language::Ja => &[
                    (
                        Mood::Sparkle,
                        "高い所はよく見えるにゃ！見張り番にぴったりにゃ〜",
                    ),
                    (
                        Mood::Laugh,
                        "画面の上のほうは綱渡りみたいでスリル満点にゃ〜",
                    ),
                ],
            })
        } else if near_left {
            Some(match lang {
                Language::ZhCn => &[
                    (Mood::Wink, "换到左边来蹲着啦，别挡着你敲代码哦，喵~"),
                    (Mood::Paw, "左边风景也不错！本猫就在这儿守着，喵~"),
                ],
                Language::ZhTw => &[
                    (Mood::Wink, "換到左邊來蹲著啦，別擋著你敲程式碼喔，喵~"),
                    (Mood::Paw, "左邊風景也不錯！本貓就在這兒守著，喵~"),
                ],
                Language::En => &[
                    (
                        Mood::Wink,
                        "Perched on the left side now — out of your way, nya~",
                    ),
                    (
                        Mood::Paw,
                        "Nice view from the left corner! Standing guard here, nya~",
                    ),
                ],
                Language::Ja => &[
                    (Mood::Wink, "左側にお引っ越し完了！邪魔にならないようにゃ〜"),
                    (
                        Mood::Paw,
                        "左からの眺めも悪くないにゃ！ここで見守ってるにゃ〜",
                    ),
                ],
            })
        } else if near_home {
            Some(match lang {
                Language::ZhCn => &[
                    (Mood::Coffee, "还是右下角老窝最舒服，端杯咖啡继续摸鱼，喵~"),
                    (Mood::Love, "回到熟悉的小角落啦，最有安全感了，喵~"),
                ],
                Language::ZhTw => &[
                    (Mood::Coffee, "還是右下角老窩最舒服，端杯咖啡繼續摸魚，喵~"),
                    (Mood::Love, "回到熟悉的小角落啦，最有安全感了，喵~"),
                ],
                Language::En => &[
                    (
                        Mood::Coffee,
                        "Cozy bottom-right home base! Sipping coffee here, nya~",
                    ),
                    (
                        Mood::Love,
                        "Back in my favorite corner — safest spot on screen, nya~",
                    ),
                ],
                Language::Ja => &[
                    (Mood::Coffee, "やっぱり右下の定位置が落ち着くにゃ〜"),
                    (Mood::Love, "いつもの隅っこに帰ってきたにゃ、安心するにゃ〜"),
                ],
            })
        } else {
            None
        };
        if let Some(pool) = pos_pool {
            return pick_non_repeating(pool, avoid);
        }
    }

    let general: &[(Mood, &'static str)] = match lang {
        Language::ZhCn => &[
            (Mood::Peace, "就蹲这儿了，视野还挺不错嘛，喵~"),
            (Mood::Sparkle, "着陆成功！满分十分，优雅落地，喵！"),
            (Mood::Shy, "哎呀…被你拎着晃得毛都乱了啦，喵…"),
            (Mood::Shock, "呼——刚刚飞得好快，差点以为要掉出屏幕了，喵！"),
            (Mood::Laugh, "新据点占领完毕！以后这里就是本猫的地盘啦，喵~"),
            (Mood::Paw, "举爪报告：新位置信号满格，随时待命，喵！"),
            (Mood::Sweat, "慢点拎呀，本猫的呆毛都被风吹歪了，喵…"),
            (Mood::Love, "只要在你视线里，蹲哪里都开心，喵~"),
            (Mood::Wink, "挪好了吗？那我继续偷偷监工咯，喵~"),
            (Mood::Coffee, "正好坐稳歇口气，咖啡没洒出来真棒，喵~"),
            (Mood::Stare, "盯——这回可别再随便把猫甩来甩去了啊，喵！"),
            (Mood::Yawn, "啊呜…刚搬完家有点小困，先眯一会儿，喵~"),
        ],
        Language::ZhTw => &[
            (Mood::Peace, "就蹲這兒了，視野還挺不錯嘛，喵~"),
            (Mood::Sparkle, "著陸成功！滿分十分，優雅落地，喵！"),
            (Mood::Shy, "哎呀…被你拎著晃得毛都亂了啦，喵…"),
            (Mood::Shock, "呼——剛剛飛得好快，差點以為要掉出螢幕了，喵！"),
            (Mood::Laugh, "新據點佔領完畢！以後這裡就是本貓的地盤啦，喵~"),
            (Mood::Paw, "舉爪報告：新位置訊號滿格，隨時待命，喵！"),
            (Mood::Sweat, "慢點拎呀，本貓的呆毛都被風吹歪了，喵…"),
            (Mood::Love, "只要在你視線裡，蹲哪裡都開心，喵~"),
            (Mood::Wink, "挪好了嗎？那我繼續偷偷監工囉，喵~"),
            (Mood::Coffee, "正好坐穩歇口氣，咖啡沒灑出來真棒，喵~"),
            (Mood::Stare, "盯——這回可別再隨便把貓甩來甩去了啊，喵！"),
            (Mood::Yawn, "啊嗚…剛搬完家有點小睏，先瞇一會兒，喵~"),
        ],
        Language::En => &[
            (Mood::Peace, "I'll perch right here — nice view, nya~"),
            (
                Mood::Sparkle,
                "Touchdown! Ten out of ten graceful landing, nya!",
            ),
            (
                Mood::Shy,
                "H-hey, swinging me around messed up my fur, nya…",
            ),
            (
                Mood::Shock,
                "Whoa, that was fast — thought I'd fly off-screen, nya!",
            ),
            (
                Mood::Laugh,
                "New outpost claimed! This spot is officially mine now, nya~",
            ),
            (
                Mood::Paw,
                "Paw report: signal full bars at the new spot, nya!",
            ),
            (
                Mood::Sweat,
                "Easy on the grip, you bent my ahoge in the wind, nya…",
            ),
            (
                Mood::Love,
                "As long as I'm in your view, any spot is cozy, nya~",
            ),
            (
                Mood::Wink,
                "All settled? Back to supervising your code, nya~",
            ),
            (
                Mood::Coffee,
                "Steady landing — didn't spill a single drop of coffee, nya~",
            ),
            (
                Mood::Stare,
                "Hey… no tossing the cat around again for a bit, okay, nya!",
            ),
            (
                Mood::Yawn,
                "*Yawn*… moving takes effort, gonna rest right here, nya~",
            ),
        ],
        Language::Ja => &[
            (Mood::Peace, "ここにするにゃ、なかなか見晴らしいいにゃ〜"),
            (Mood::Sparkle, "着地成功！優雅なランディング10点満点にゃ！"),
            (Mood::Shy, "も、もう…ぶら下げられて毛がボサボサにゃ…"),
            (
                Mood::Shock,
                "ひゃっ！速すぎて画面から落ちるかと思ったにゃ！",
            ),
            (Mood::Laugh, "新拠点確保！今日からここはボクの縄張りにゃ〜"),
            (Mood::Paw, "点呼！新しい場所でもバッチリ待機中にゃ！"),
            (Mood::Sweat, "ゆっくり運んでにゃ、アホ毛が曲がっちゃうにゃ…"),
            (Mood::Love, "キミの視界にいられるならどこでも幸せにゃ〜"),
            (Mood::Wink, "落ち着いたかにゃ？それじゃ監視再開にゃ〜"),
            (Mood::Coffee, "コーヒーこぼさずに着地できてよかったにゃ〜"),
            (Mood::Stare, "じーっ…もうそんなに振り回さないでにゃ！"),
            (Mood::Yawn, "ふぁぁ…お引っ越し疲れたからちょっと休憩にゃ〜"),
        ],
    };
    pick_non_repeating(general, avoid)
}

pub fn msg_bubble_ask_ai_hint(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "💡 点击气泡让 AI 帮你排错",
        Language::ZhTw => "💡 點擊氣泡讓 AI 幫你排錯",
        Language::En => "💡 Click bubble for AI help",
        Language::Ja => "💡 吹き出しクリックでAI診断",
    }
}

pub fn msg_ai_diagnosing(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "🔍 正在帮你分析报错…",
        Language::ZhTw => "🔍 正在幫你分析報錯…",
        Language::En => "🔍 Diagnosing the error…",
        Language::Ja => "🔍 エラーを解析中にゃ…",
    }
}

pub fn msg_wake(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "睡醒啦，继续监工，喵！",
        Language::ZhTw => "睡醒啦，繼續監工，喵！",
        Language::En => "Wide awake and back on paw-patrol, nya!",
        Language::Ja => "目が覚めたにゃ！監視再開するにゃ！",
    }
}

pub fn msg_reset_pos(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "瞬移回右下角老窝啦，喵！",
        Language::ZhTw => "瞬移回右下角老窩啦，喵！",
        Language::En => "Teleported back to the bottom-right corner, nya!",
        Language::Ja => "右下の定位置にワープしたにゃ！",
    }
}

pub fn msg_pomo_cancel(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "番茄钟已取消，摸会儿鱼也行，喵~",
        Language::ZhTw => "番茄鐘已取消，摸會兒魚也行，喵~",
        Language::En => "Pomodoro canceled — quick break time, nya~",
        Language::Ja => "ポモドーロを中止したにゃ、ひと休みしようにゃ〜",
    }
}

pub fn msg_pomo_stop(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "番茄钟已停止，喵~",
        Language::ZhTw => "番茄鐘已停止，喵~",
        Language::En => "Pomodoro stopped, nya~",
        Language::Ja => "ポモドーロを停止したにゃ〜",
    }
}

pub fn msg_pomo_start(lang: Language, mins: u64) -> String {
    match lang {
        Language::ZhCn => format!("🍅 {mins} 分钟专注番茄钟开始！本猫帮你盯着进度条，喵！"),
        Language::ZhTw => format!("🍅 {mins} 分鐘專注番茄鐘開始！本貓幫你盯著進度條，喵！"),
        Language::En => format!("🍅 {mins}-min focus timer started! Watching your back, nya!"),
        Language::Ja => format!("🍅 {mins}分ポモドーロ開始！ちゃんと見張ってるにゃ！"),
    }
}

pub fn msg_pomo_done(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "🍅 番茄钟完成！站起来伸个懒腰喝口水吧，本猫给你比心，喵~",
        Language::ZhTw => "🍅 番茄鐘完成！站起來伸個懶腰喝口水吧，本貓給你比心，喵~",
        Language::En => "🍅 Focus session done! Stand up, stretch, and hydrate, nya~",
        Language::Ja => "🍅 ポモドーロ完了！背伸びして水分補給するにゃ〜",
    }
}

pub fn msg_now_playing(lang: Language, track: &TrackInfo) -> String {
    let s = track.format_short();
    match lang {
        Language::ZhCn => format!("🎧 正在播放：{s}"),
        Language::ZhTw => format!("🎧 正在播放：{s}"),
        Language::En => format!("🎧 Playing: {s}"),
        Language::Ja => format!("🎧 再生中：{s}"),
    }
}

pub fn msg_gpu_hot(lang: Language, gpu: i32) -> String {
    match lang {
        Language::ZhCn => format!("🔥 显卡都飙到 {gpu}°C 了，机箱马上能煎猫粮了，喵！"),
        Language::ZhTw => format!("🔥 顯示卡都飆到 {gpu}°C 了，機殼馬上能煎貓糧了，喵！"),
        Language::En => {
            format!("🔥 GPU hit {gpu}°C! Your rig could fry cat treats right now, nya!")
        }
        Language::Ja => {
            format!("🔥 GPUが {gpu}°C まで上がったにゃ！ケースでカリカリ焼けそうにゃ！")
        }
    }
}

pub fn msg_ram_high(lang: Language, ram: u8) -> String {
    match lang {
        Language::ZhCn => format!("⚠️ 内存吃到 {ram}% 了，浏览器标签页该清清了吧，喵！"),
        Language::ZhTw => format!("⚠️ 記憶體吃到 {ram}% 了，瀏覽器分頁該清清了吧，喵！"),
        Language::En => format!("⚠️ RAM is at {ram}%! Time to close a few browser tabs, nya!"),
        Language::Ja => format!("⚠️ メモリ使用率 {ram}% にゃ！ブラウザのタブ整理しようにゃ！"),
    }
}

pub fn msg_late_night(lang: Language, hour: u32, min: u32) -> String {
    match lang {
        Language::ZhCn => {
            format!("🌙 都 {hour:02}:{min:02} 了还在肝啊？早点睡吧，头发和猫都很珍贵，喵~")
        }
        Language::ZhTw => {
            format!("🌙 都 {hour:02}:{min:02} 了還在肝啊？早點睡吧，頭髮和貓都很珍貴，喵~")
        }
        Language::En => format!("🌙 It's {hour:02}:{min:02} already — get some sleep, human, nya~"),
        Language::Ja => format!("🌙 もう {hour:02}:{min:02} にゃ…そろそろ寝たほうがいいにゃ〜"),
    }
}

pub fn msg_roast_toggled(lang: Language, disabled: bool) -> &'static str {
    match (lang, disabled) {
        (Language::ZhCn, true) => "行行行，终端翻车本猫先闭嘴就是了，喵。",
        (Language::ZhCn, false) => "智能吐槽重新上线！敲错命令等着挨骂吧，喵！",
        (Language::ZhTw, true) => "行行行，終端翻車本貓先閉嘴就是了，喵。",
        (Language::ZhTw, false) => "智能吐槽重新上線！敲錯指令等著挨罵吧，喵！",
        (Language::En, true) => "Fine, terminal roasts muted for now, nya.",
        (Language::En, false) => "Terminal roast back online — watch your typos, nya!",
        (Language::Ja, true) => "はいはい、端末ツッコミはしばらく黙るにゃ。",
        (Language::Ja, false) => "端末ツッコミ再起動！タイプミスに気をつけるにゃ！",
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn msg_tray_tip(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "哈基米桌宠 (右键打开菜单)",
        Language::ZhTw => "哈基米桌寵 (右鍵開啟選單)",
        Language::En => "Hakimi Pet (Right-click for menu)",
        Language::Ja => "ハキミデスクトップペット (右クリックでメニュー)",
    }
}

pub fn msg_ai_thinking(lang: Language) -> String {
    match lang {
        Language::ZhCn | Language::ZhTw => "思考中…".to_string(),
        Language::En => "Thinking…".to_string(),
        Language::Ja => "考え中…".to_string(),
    }
}

pub fn msg_ai_toggled(lang: Language, enabled: bool, configured: bool) -> String {
    match (lang, enabled, configured) {
        (Language::ZhCn, true, true) => "🤖 AI 灵动陪伴已开启，待会就给你整活，喵！".to_string(),
        (Language::ZhCn, true, false) => {
            "🤖 已开启 AI 开关，别忘在 config.toml 配 API key 或模型哦，喵~".to_string()
        }
        (Language::ZhCn, false, _) => "🤖 AI 灵动陪伴已暂停，省 Token 模式下班中，喵。".to_string(),
        (Language::ZhTw, true, true) => "🤖 AI 靈動陪伴已開啟，待會就給你整活，喵！".to_string(),
        (Language::ZhTw, true, false) => {
            "🤖 已開啟 AI 開關，別忘在 config.toml 配 API key 或模型喔，喵~".to_string()
        }
        (Language::ZhTw, false, _) => "🤖 AI 靈動陪伴已暫停，省 Token 模式待機中，喵。".to_string(),
        (Language::En, true, true) => {
            "🤖 AI companion enabled — ready to riff with you, nya!".to_string()
        }
        (Language::En, true, false) => {
            "🤖 AI toggle on — add API key & model in config.toml to activate, nya~".to_string()
        }
        (Language::En, false, _) => "🤖 AI companion paused, saving tokens, nya.".to_string(),
        (Language::Ja, true, true) => {
            "🤖 AI コンパニオン有効！気の利いたセリフ考えておくにゃ！".to_string()
        }
        (Language::Ja, true, false) => {
            "🤖 AI スイッチON！config.toml にキーとモデルを設定してにゃ〜".to_string()
        }
        (Language::Ja, false, _) => "🤖 AI コンパニオンを一時停止したにゃ。".to_string(),
    }
}

pub fn msg_ai_key_pasted(lang: Language, masked: &str) -> String {
    match lang {
        Language::ZhCn => format!("🔑 已从剪贴板保存 API Key ({masked})，喵！"),
        Language::ZhTw => format!("🔑 已從剪貼簿儲存 API Key ({masked})，喵！"),
        Language::En => format!("🔑 Saved API key ({masked}) from clipboard, nya!"),
        Language::Ja => format!("🔑 クリップボードから API キー ({masked}) を保存したにゃ！"),
    }
}

pub fn msg_ai_url_pasted(lang: Language, url: &str) -> String {
    match lang {
        Language::ZhCn => format!("🌐 已更新端点为 {url}，喵！"),
        Language::ZhTw => format!("🌐 已更新端點為 {url}，喵！"),
        Language::En => format!("🌐 Updated endpoint to {url}, nya!"),
        Language::Ja => format!("🌐 エンドポイントを {url} に更新したにゃ！"),
    }
}

pub fn msg_ai_clipboard_invalid(lang: Language) -> String {
    match lang {
        Language::ZhCn => "📋 剪贴板里没看到单行 API Key 或 http(s) URL，喵…".to_string(),
        Language::ZhTw => "📋 剪貼簿裡沒看到單行 API Key 或 http(s) URL，喵…".to_string(),
        Language::En => "📋 Copy a single-line API key or http(s) URL first, nya…".to_string(),
        Language::Ja => "📋 単一行の API キーか http(s) URL をコピーしてにゃ…".to_string(),
    }
}

pub fn msg_ai_testing(lang: Language, provider: &str) -> String {
    match lang {
        Language::ZhCn => format!("正在测试连接 {provider}…"),
        Language::ZhTw => format!("正在測試連線 {provider}…"),
        Language::En => format!("Testing {provider}…"),
        Language::Ja => format!("{provider} に接続テスト中…"),
    }
}

pub fn msg_ai_not_configured_hint(lang: Language) -> String {
    match lang {
        Language::ZhCn => "先点「粘贴 Key/URL」或切到 Ollama 本地再测试哦，喵~".to_string(),
        Language::ZhTw => "先點「貼上 Key/URL」或切到 Ollama 本機再測試喔，喵~".to_string(),
        Language::En => "Paste a Key/URL or switch to Ollama local first, nya~".to_string(),
        Language::Ja => "先に「Key/URL貼付」か Ollama ローカルを選んでにゃ〜".to_string(),
    }
}

pub fn msg_ai_test_failed(lang: Language) -> String {
    match lang {
        Language::ZhCn => "连接测试失败，请检查 Key/端点/网络，喵。".to_string(),
        Language::ZhTw => "連線測試失敗，請檢查 Key/端點/網路，喵。".to_string(),
        Language::En => "Connection test failed — check key/URL/network, nya.".to_string(),
        Language::Ja => "接続テスト失敗にゃ…キーや URL を確認してにゃ。".to_string(),
    }
}

pub fn msg_config_opened(lang: Language) -> String {
    match lang {
        Language::ZhCn => "📝 已打开 config.toml，改完保存后点重载即可，喵~".to_string(),
        Language::ZhTw => "📝 已開啟 config.toml，改完儲存後點重載即可，喵~".to_string(),
        Language::En => "📝 Opened config.toml — save & reload when done, nya~".to_string(),
        Language::Ja => "📝 config.toml を開いたにゃ。保存後にリロードしてにゃ〜".to_string(),
    }
}

pub fn msg_pack_importing(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "正在选择 .zip 图包...",
        Language::ZhTw => "正在選擇 .zip 圖包...",
        Language::En => "Selecting .zip pack...",
        Language::Ja => ".zip パックを選択中...",
    }
}

pub fn msg_pack_picker_title(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "选择角色图包 (.zip)",
        Language::ZhTw => "選擇角色圖包 (.zip)",
        Language::En => "Select Character Pack (.zip)",
        Language::Ja => "キャラパック (.zip) を選択",
    }
}

pub fn msg_ai_model_pasted(lang: Language, model: &str) -> String {
    match lang {
        Language::ZhCn => format!("🧠 已切换模型为 {model}，喵！"),
        Language::ZhTw => format!("🧠 已切換模型為 {model}，喵！"),
        Language::En => format!("🧠 Switched model to {model}, nya!"),
        Language::Ja => format!("🧠 モデルを {model} に切り替えたにゃ！"),
    }
}

pub fn msg_ai_model_clipboard_invalid(lang: Language) -> String {
    match lang {
        Language::ZhCn => "📋 剪贴板里没看到单行模型名（不要复制 URL），喵…".to_string(),
        Language::ZhTw => "📋 剪貼簿裡沒看到單行模型名（別複製 URL），喵…".to_string(),
        Language::En => "📋 Copy a single-line model ID (not a URL) first, nya…".to_string(),
        Language::Ja => "📋 単一行のモデル名をコピーしてにゃ（URLはNG）…".to_string(),
    }
}

fn pick_non_repeating_owned(pool: Vec<(Mood, String)>, avoid: Option<&str>) -> (Mood, String) {
    if pool.len() <= 1 {
        return pool
            .into_iter()
            .next()
            .unwrap_or((Mood::Wink, "...".to_string()));
    }
    if let Some(prev) = avoid {
        let count = pool.iter().filter(|(_, t)| t.as_str() != prev).count();
        if count > 0 {
            let mut idx = fastrand::usize(..count);
            for item in pool {
                if item.1.as_str() != prev {
                    if idx == 0 {
                        return item;
                    }
                    idx -= 1;
                }
            }
            unreachable!()
        }
    }
    let idx = fastrand::usize(..pool.len());
    pool.into_iter().nth(idx).unwrap()
}

pub fn pick_localized_quip(
    lang: Language,
    hw: &HwStatus,
    poke_streak: u32,
    daily_pokes: u32,
    media_playing: bool,
    track: Option<&TrackInfo>,
    avoid: Option<&str>,
) -> (Mood, String) {
    // Exact streak milestones: special celebratory/hilarious reactions
    if matches!(poke_streak, 10 | 20 | 30 | 50 | 100) {
        let milestone = match (lang, poke_streak) {
            (Language::ZhCn, 10) => (Mood::Sparkle, "🎉 恭喜达成 10 连戳！授予你「黄金戳猫指」称号，喵！".to_string()),
            (Language::ZhCn, 20) => (Mood::Shock, "⚡ 20 连戳？！你的鼠标左键还好吗，本猫毛都起静电了，喵！".to_string()),
            (Language::ZhCn, 30) => (Mood::Coffee, "☕ 30 连戳啦！歇口气喝杯咖啡吧，本猫给你递杯子，喵~".to_string()),
            (Language::ZhCn, 50) => (Mood::Love, "💖 50 连戳成就解锁！好吧承认你真的很喜欢本猫，喵~".to_string()),
            (Language::ZhCn, _) => (Mood::Laugh, format!("👑 百连戳传说！{poke_streak} 下了，你就是桌面摸鱼之王，喵！")),

            (Language::ZhTw, 10) => (Mood::Sparkle, "🎉 恭喜達成 10 連戳！授予你「黃金戳貓指」稱號，喵！".to_string()),
            (Language::ZhTw, 20) => (Mood::Shock, "⚡ 20 連戳？！你的滑鼠左鍵還好嗎，本貓毛都起靜電了，喵！".to_string()),
            (Language::ZhTw, 30) => (Mood::Coffee, "☕ 30 連戳啦！歇口氣喝杯咖啡吧，本貓給你遞杯子，喵~".to_string()),
            (Language::ZhTw, 50) => (Mood::Love, "💖 50 連戳成就解鎖！好吧承認你真的很喜歡本貓，喵~".to_string()),
            (Language::ZhTw, _) => (Mood::Laugh, format!("👑 百連戳傳說！{poke_streak} 下了，你就是桌面摸魚之王，喵！")),

            (Language::En, 10) => (Mood::Sparkle, "🎉 10-poke combo! You earned the Golden Finger badge, nya!".to_string()),
            (Language::En, 20) => (Mood::Shock, "⚡ 20 pokes straight?! Check on your mouse switch — my fur's sparking, nya!".to_string()),
            (Language::En, 30) => (Mood::Coffee, "☕ 30-poke milestone! Take a breather and sip some coffee with me, nya~".to_string()),
            (Language::En, 50) => (Mood::Love, "💖 50-poke achievement unlocked! Okay fine, I know you adore me, nya~".to_string()),
            (Language::En, _) => (Mood::Laugh, format!("👑 Legend! {poke_streak} consecutive pokes — undisputed pro procrastinator, nya!")),

            (Language::Ja, 10) => (Mood::Sparkle, "🎉 10連つつき達成！「黄金の指」の称号を授けるにゃ！".to_string()),
            (Language::Ja, 20) => (Mood::Shock, "⚡ 20連打？！マウスの寿命大丈夫かにゃ、静電気がバチバチにゃ！".to_string()),
            (Language::Ja, 30) => (Mood::Coffee, "☕ 30連つつき突破！コーヒーでも飲んでひと休みしようにゃ〜".to_string()),
            (Language::Ja, 50) => (Mood::Love, "💖 50連つつき解除！はいはい、ボクのこと大好きなのバレてるにゃ〜".to_string()),
            (Language::Ja, _) => (Mood::Laugh, format!("👑 伝説の{poke_streak}連打！サボり界のチャンピオンにゃ！")),
        };
        if avoid != Some(milestone.1.as_str()) {
            return milestone;
        }
    }

    // Dedicated rich poke reactions while media is playing
    if media_playing {
        if poke_streak >= 6 {
            let pool: Vec<(Mood, String)> = match lang {
                Language::ZhCn => vec![
                    (Mood::Music, format!("🥁 {poke_streak} 连戳打碟！你是把本猫当音游判定键了吗，喵！")),
                    (Mood::Laugh, format!("哈哈第 {poke_streak} 下刚好踩在鼓点上，Full Combo 预定了，喵！")),
                    (Mood::Sparkle, format!("安可！安可！{poke_streak} 连击，本猫的耳机都要跟着发光了，喵~")),
                    (Mood::Shock, format!("哇啊啊！{poke_streak} 连击，耳机里重低音震得猫耳麻酥酥的，喵！")),
                    (Mood::Angry, format!("哼！第 {poke_streak} 下啦，再戳本猫就要把播放器切到猫叫交响曲了，喵！")),
                    (Mood::Peace, format!("第 {poke_streak} 下！干脆比个耶跟你一起开桌面live吧，喵~")),
                    (Mood::Sweat, format!("慢点打拍子呀，{poke_streak} 连戳本猫的摇摆频率都跟不上啦，喵…")),
                    (Mood::Love, format!("陪你听歌还被戳了 {poke_streak} 下，今天的live最开心了，喵~")),
                ],
                Language::ZhTw => vec![
                    (Mood::Music, format!("🥁 {poke_streak} 連戳打碟！你是把本貓當音遊判定鍵了嗎，喵！")),
                    (Mood::Laugh, format!("哈哈第 {poke_streak} 下剛好踩在鼓點上，Full Combo 預定了，喵！")),
                    (Mood::Sparkle, format!("安可！安可！{poke_streak} 連擊，本貓的耳機都要跟著發光了，喵~")),
                    (Mood::Shock, format!("哇啊啊！{poke_streak} 連擊，耳機裡重低音震得貓耳麻酥酥的，喵！")),
                    (Mood::Angry, format!("哼！第 {poke_streak} 下啦，再戳本貓就要把播放器切到貓叫交響曲了，喵！")),
                    (Mood::Peace, format!("第 {poke_streak} 下！乾脆比個耶跟你一起開桌面live吧，喵~")),
                    (Mood::Sweat, format!("慢點打拍子呀，{poke_streak} 連戳本貓的搖擺頻率都跟不上啦，喵…")),
                    (Mood::Love, format!("陪你聽歌還被戳了 {poke_streak} 下，今天的live最開心了，喵~")),
                ],
                Language::En => vec![
                    (Mood::Music, format!("🥁 {poke_streak}x DJ taps! Am I your rhythm-game note lane now, nya?")),
                    (Mood::Laugh, format!("Haha tap #{poke_streak} landed right on the snare — Full Combo incoming, nya!")),
                    (Mood::Sparkle, format!("Encore! Encore! {poke_streak} combo — my headphones are glowing, nya~")),
                    (Mood::Shock, format!("Whoa! {poke_streak} taps and the bass is rattling my cat ears, nya!")),
                    (Mood::Angry, format!("Hmph! #{poke_streak}! One more poke and I'm switching to meow symphony, nya!")),
                    (Mood::Peace, format!("Tap #{poke_streak}! Peace sign — let's turn the desktop into a live show, nya~")),
                    (Mood::Sweat, format!("Easy on the BPM! {poke_streak} taps and I'm losing my head-bob groove, nya…")),
                    (Mood::Love, format!("{poke_streak} pokes during our jam session — best concert crowd ever, nya~")),
                ],
                Language::Ja => vec![
                    (Mood::Music, format!("🥁 {poke_streak}連打DJ！ボクは音ゲーのノーツじゃにゃいよ！")),
                    (Mood::Laugh, format!("ふふっ、{poke_streak}回目ちょうどドラムにハマった！フルコンボ確定にゃ！")),
                    (Mood::Sparkle, format!("アンコール！{poke_streak}コンボでヘッドホンまで光りそうにゃ〜")),
                    (Mood::Shock, format!("わっ！{poke_streak}連打と重低音で猫耳がビリビリにゃ！")),
                    (Mood::Angry, format!("ふんっ！{poke_streak}回目！次は猫語シンフォニーに曲替えするにゃ！")),
                    (Mood::Peace, format!("{poke_streak}回目！ピースしてデスクトップライブ開催にゃ〜")),
                    (Mood::Sweat, format!("テンポ速すぎにゃ！{poke_streak}連打で揺れリズム崩れたにゃ…")),
                    (Mood::Love, format!("一緒に聴きながら{poke_streak}回も構われて最高にゃ〜")),
                ],
            };
            return pick_non_repeating_owned(pool, avoid);
        }

        if (3..=5).contains(&poke_streak) {
            let pool: Vec<(Mood, String)> = match lang {
                Language::ZhCn => vec![
                    (
                        Mood::Music,
                        "别连戳啦！副歌刚进来就被你打断拍子了，喵~".to_string(),
                    ),
                    (
                        Mood::Laugh,
                        format!("咚咚咚 {poke_streak} 下！你这是在给我打 BGM 节奏吗，喵~"),
                    ),
                    (
                        Mood::Shock,
                        "呜哇！刚闭眼陶醉呢，突然连戳差点把耳机甩飞，喵！".to_string(),
                    ),
                    (
                        Mood::Paw,
                        "举爪比划节拍！要跟着一起晃就老实打拍子，喵~".to_string(),
                    ),
                    (
                        Mood::Shy,
                        "哼…想分你一只耳机听的话直说就好，别一直戳嘛，喵…".to_string(),
                    ),
                    (
                        Mood::Sweat,
                        "喂喂，现在是听歌时间，不是敲木鱼时间哦，喵…".to_string(),
                    ),
                ],
                Language::ZhTw => vec![
                    (
                        Mood::Music,
                        "別連戳啦！副歌剛進來就被你打斷拍子了，喵~".to_string(),
                    ),
                    (
                        Mood::Laugh,
                        format!("咚咚咚 {poke_streak} 下！你這是在給我打 BGM 節奏嗎，喵~"),
                    ),
                    (
                        Mood::Shock,
                        "嗚哇！剛閉眼陶醉呢，突然連戳差點把耳機甩飛，喵！".to_string(),
                    ),
                    (
                        Mood::Paw,
                        "舉爪比劃節拍！要跟著一起晃就老實打拍子，喵~".to_string(),
                    ),
                    (
                        Mood::Shy,
                        "哼…想分你一隻耳機聽的話直說就好，別一直戳嘛，喵…".to_string(),
                    ),
                    (
                        Mood::Sweat,
                        "喂喂，現在是聽歌時間，不是敲木魚時間喔，喵…".to_string(),
                    ),
                ],
                Language::En => vec![
                    (
                        Mood::Music,
                        "Hey! The chorus just dropped and you threw off my groove, nya~"
                            .to_string(),
                    ),
                    (
                        Mood::Laugh,
                        format!(
                            "Tap-tap-tap ({poke_streak}x)! Keeping the beat for the BGM, nya~?"
                        ),
                    ),
                    (
                        Mood::Shock,
                        "Whoa! Eyes closed vibing and you nearly knocked my headphones off, nya!"
                            .to_string(),
                    ),
                    (
                        Mood::Paw,
                        "Paws keeping tempo! If you wanna jam, tap on beat properly, nya~"
                            .to_string(),
                    ),
                    (
                        Mood::Shy,
                        "H-hey… if you want to share an earbud just ask, don't spam-poke, nya…"
                            .to_string(),
                    ),
                    (
                        Mood::Sweat,
                        "Come on, this is listening time, not click-spam time, nya…".to_string(),
                    ),
                ],
                Language::Ja => vec![
                    (
                        Mood::Music,
                        "もう〜！サビのとこでリズム崩れちゃったにゃ〜".to_string(),
                    ),
                    (
                        Mood::Laugh,
                        format!("トントン{poke_streak}回！BGMの拍子取ってくれてるのかにゃ〜"),
                    ),
                    (
                        Mood::Shock,
                        "わっ！ノリノリだったのにヘッドホン飛びそうだったにゃ！".to_string(),
                    ),
                    (
                        Mood::Paw,
                        "肉球でカウント中！ノるならちゃんと拍に合わせてにゃ〜".to_string(),
                    ),
                    (
                        Mood::Shy,
                        "も、もう…片耳イヤホン貸してって言えばいいのにゃ…".to_string(),
                    ),
                    (
                        Mood::Sweat,
                        "今は音楽鑑賞タイムにゃ、連打タイムじゃにゃいよ…".to_string(),
                    ),
                ],
            };
            return pick_non_repeating_owned(pool, avoid);
        }

        let pool: Vec<(Mood, String)> = if let Some(tr) = track {
            let s = tr.format_short();
            match lang {
                Language::ZhCn => vec![
                    (
                        Mood::Music,
                        format!("正在循环 {s} 呢，本猫跟着晃脑袋中，喵~"),
                    ),
                    (
                        Mood::Sparkle,
                        format!("{s} 的前奏一响耳朵就竖起来了，品味真不错，喵！"),
                    ),
                    (
                        Mood::Love,
                        format!("分你一只耳机一起听 {s}，感觉今天心情都变好了，喵~"),
                    ),
                    (
                        Mood::Laugh,
                        format!("嘿嘿，本猫已经把 {s} 偷偷加入心头好歌单了，喵~"),
                    ),
                    (
                        Mood::Peace,
                        format!("比个耶！配着 {s} 摸鱼或者写代码都超舒服，喵！"),
                    ),
                    (
                        Mood::Wink,
                        format!("嘘——别打扰本猫听 {s} 的副歌啦，等会再聊，喵~"),
                    ),
                    (
                        Mood::Coffee,
                        format!("边听 {s} 边喝口热咖啡，这才是理想桌面生活，喵~"),
                    ),
                    (
                        Mood::Shy,
                        format!("被你抓到本猫跟着 {s} 小声哼歌啦…怪不好意思的，喵…"),
                    ),
                ],
                Language::ZhTw => vec![
                    (
                        Mood::Music,
                        format!("正在循環 {s} 呢，本貓跟著晃腦袋中，喵~"),
                    ),
                    (
                        Mood::Sparkle,
                        format!("{s} 的前奏一響耳朵就豎起來了，品味真不錯，喵！"),
                    ),
                    (
                        Mood::Love,
                        format!("分你一隻耳機一起聽 {s}，感覺今天心情都變好了，喵~"),
                    ),
                    (
                        Mood::Laugh,
                        format!("嘿嘿，本貓已經把 {s} 偷偷加入心頭好歌單了，喵~"),
                    ),
                    (
                        Mood::Peace,
                        format!("比個耶！配著 {s} 摸魚或者寫程式碼都超舒服，喵！"),
                    ),
                    (
                        Mood::Wink,
                        format!("噓——別打擾本貓聽 {s} 的副歌啦，等會再聊，喵~"),
                    ),
                    (
                        Mood::Coffee,
                        format!("邊聽 {s} 邊喝口熱咖啡，這才是理想桌面生活，喵~"),
                    ),
                    (
                        Mood::Shy,
                        format!("被你抓到本貓跟著 {s} 小聲哼歌啦…怪不好意思的，喵…"),
                    ),
                ],
                Language::En => vec![
                    (Mood::Music, format!("Head-bobbing to {s} right now, nya~")),
                    (
                        Mood::Sparkle,
                        format!("My ears perked up the second {s} started — great taste, nya!"),
                    ),
                    (
                        Mood::Love,
                        format!(
                            "Sharing an earbud with you for {s} makes today way brighter, nya~"
                        ),
                    ),
                    (
                        Mood::Laugh,
                        format!("Hehe, sneaking {s} straight onto my favorite playlist, nya~"),
                    ),
                    (
                        Mood::Peace,
                        format!("Peace! {s} is peak cozy coding soundtrack energy, nya!"),
                    ),
                    (
                        Mood::Wink,
                        format!("Shh — the best part of {s} is coming up, nya~"),
                    ),
                    (
                        Mood::Coffee,
                        format!("Sipping warm coffee while {s} plays — pure bliss, nya~"),
                    ),
                    (
                        Mood::Shy,
                        format!("Y-you caught me humming along to {s}… embarrassing, nya…"),
                    ),
                ],
                Language::Ja => vec![
                    (
                        Mood::Music,
                        format!("今 {s} を聴きながらノリノリで揺れてるにゃ〜"),
                    ),
                    (
                        Mood::Sparkle,
                        format!("{s} のイントロで耳がピンとなったにゃ、センス抜群にゃ！"),
                    ),
                    (
                        Mood::Love,
                        format!("片耳イヤホンで {s} をシェア、いい気分だにゃ〜"),
                    ),
                    (
                        Mood::Laugh,
                        format!("ふふっ、{s} をこっそりお気に入りに入れといたにゃ〜"),
                    ),
                    (
                        Mood::Peace,
                        format!("ピース！{s} をBGMに作業するの最高に快適にゃ！"),
                    ),
                    (
                        Mood::Wink,
                        format!("しーっ、{s} のサビがもうすぐ来るにゃ〜"),
                    ),
                    (
                        Mood::Coffee,
                        format!("{s} とホットコーヒーの組み合わせ、至福だにゃ〜"),
                    ),
                    (
                        Mood::Shy,
                        format!("{s} に合わせて鼻歌してたのバレたかにゃ…照れるにゃ…"),
                    ),
                ],
            }
        } else {
            match lang {
                Language::ZhCn => vec![
                    (Mood::Music, "耳机里正放着舒服的 BGM，本猫跟着节拍晃脑袋中，喵~".to_string()),
                    (Mood::Sparkle, "哎呀，你放的这段音频氛围感拉满啦，喵！".to_string()),
                    (Mood::Love, "安静陪你听歌/看视频，感觉时间都变温柔了，喵~".to_string()),
                    (Mood::Laugh, "刚晃到兴头上就被你戳一下，耳朵差点掉拍啦，喵~".to_string()),
                    (Mood::Peace, "有好听的 BGM 陪着，今天效率翻倍，比个耶，喵！".to_string()),
                    (Mood::Wink, "怎么啦？是不是想换首歌或者夸本猫耳机好看，喵~".to_string()),
                    (Mood::Coffee, "听着小曲儿抿口热咖啡，记得也活动一下脖子哦，喵~".to_string()),
                    (Mood::Shy, "呜…戴着耳机差点没听清你在戳我，要一起听吗，喵…".to_string()),
                ],
                Language::ZhTw => vec![
                    (Mood::Music, "耳機裡正放著舒服的 BGM，本貓跟著節拍晃腦袋中，喵~".to_string()),
                    (Mood::Sparkle, "哎呀，你放的這段音訊氛圍感拉滿啦，喵！".to_string()),
                    (Mood::Love, "安靜陪你聽歌/看影片，感覺時間都變溫柔了，喵~".to_string()),
                    (Mood::Laugh, "剛晃到興頭上就被你戳一下，耳朵差點掉拍啦，喵~".to_string()),
                    (Mood::Peace, "有好聽的 BGM 陪著，今天效率翻倍，比個耶，喵！".to_string()),
                    (Mood::Wink, "怎麼啦？是不是想換首歌或者誇本貓耳機好看，喵~".to_string()),
                    (Mood::Coffee, "聽著小曲兒抿口熱咖啡，記得也活動一下脖子喔，喵~".to_string()),
                    (Mood::Shy, "嗚…戴著耳機差點沒聽清你在戳我，要一起聽嗎，喵…".to_string()),
                ],
                Language::En => vec![
                    (Mood::Music, "Vibing to this cozy BGM with my headphones on, nya~".to_string()),
                    (Mood::Sparkle, "Ooh, whatever you're playing right now has great atmosphere, nya!".to_string()),
                    (Mood::Love, "Just chilling beside you while this plays feels so nice, nya~".to_string()),
                    (Mood::Laugh, "Hehe you poked me right as I nailed the head-bob beat, nya~".to_string()),
                    (Mood::Peace, "Good audio makes every desk session twice as comfy, peace nya!".to_string()),
                    (Mood::Wink, "What's up? Want to switch tracks or compliment my headphones, nya~".to_string()),
                    (Mood::Coffee, "Sipping coffee to the rhythm — don't forget to stretch too, nya~".to_string()),
                    (Mood::Shy, "Oops, barely heard your poke through my headphones… wanna listen too, nya…".to_string()),
                ],
                Language::Ja => vec![
                    (Mood::Music, "心地いいBGMに合わせてヘッドホンで揺れてるにゃ〜".to_string()),
                    (Mood::Sparkle, "今流してるの、めちゃくちゃいい雰囲気だにゃ！".to_string()),
                    (Mood::Love, "一緒に音楽や動画を楽しみながらのんびりタイム最高にゃ〜".to_string()),
                    (Mood::Laugh, "ちょうどノリノリだったとこにつつかれて拍がズレたにゃ〜".to_string()),
                    (Mood::Peace, "いいBGMがあると作業もはかどるにゃ、ピース！".to_string()),
                    (Mood::Wink, "どうしたにゃ？曲変えたいのかにゃ、それともヘッドホン似合うって？".to_string()),
                    (Mood::Coffee, "音楽聴きながらコーヒータイム、肩も回してリラックスにゃ〜".to_string()),
                    (Mood::Shy, "ヘッドホンしててちょっと油断してたにゃ…一緒に聴くかにゃ…".to_string()),
                ],
            }
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    // Streak 15+: chaos/ascended phase
    if poke_streak >= 15 {
        let pool: Vec<(Mood, String)> = match lang {
            Language::ZhCn => vec![
                (Mood::Sparkle, format!("连戳 {poke_streak} 下…本猫已经悟道飞升成赛博猫神了，喵~")),
                (Mood::Love, format!("今天摸了 {daily_pokes} 次、连戳 {poke_streak} 下，你对我是真爱吧，喵~")),
                (Mood::Laugh, format!("哈哈哈 {poke_streak} 连击！你的鼠标怕不是装了连发器，喵！")),
                (Mood::Peace, format!("第 {poke_streak} 下，放弃抵抗，比个耶躺平让你戳了，喵~")),
                (Mood::Coffee, format!("戳够 {poke_streak} 下了没？先喝口热咖啡手会酸的，喵~")),
                (Mood::Sleepy, format!("连戳 {poke_streak} 下…摇篮曲一样，本猫都快被戳困了，喵…")),
                (Mood::Yawn, format!("哈啊…第 {poke_streak} 下，按这么整齐是在打节奏吗，喵~")),
                (Mood::Shock, format!("警告！连戳 {poke_streak} 下，猫耳雷达已过载冒烟，喵！")),
                (Mood::Angry, format!("第 {poke_streak} 下了！再戳本猫真要偷偷给你代码加个分号了，喵！")),
                (Mood::Shy, format!("呜…连戳 {poke_streak} 下，毛都被你揉成棉花糖了啦，喵…")),
                (Mood::Cry, format!("第 {poke_streak} 下…本猫只是一只无辜的小桌宠啊，喵…")),
                (Mood::Stare, format!("盯——第 {poke_streak} 下。今天 {daily_pokes} 次全记小本本上了，喵！")),
            ],
            Language::ZhTw => vec![
                (Mood::Sparkle, format!("連戳 {poke_streak} 下…本貓已經悟道飛升成賽博貓神了，喵~")),
                (Mood::Love, format!("今天摸了 {daily_pokes} 次、連戳 {poke_streak} 下，你對我是真愛吧，喵~")),
                (Mood::Laugh, format!("哈哈哈 {poke_streak} 連擊！你的滑鼠怕不是裝了連發器，喵！")),
                (Mood::Peace, format!("第 {poke_streak} 下，放棄抵抗，比個耶躺平讓你戳了，喵~")),
                (Mood::Coffee, format!("戳夠 {poke_streak} 下了沒？先喝口熱咖啡手會痠的，喵~")),
                (Mood::Sleepy, format!("連戳 {poke_streak} 下…搖籃曲一樣，本貓都快被戳睏了，喵…")),
                (Mood::Yawn, format!("哈啊…第 {poke_streak} 下，按這麼整齊是在打節奏嗎，喵~")),
                (Mood::Shock, format!("警告！連戳 {poke_streak} 下，貓耳雷達已過載冒煙，喵！")),
                (Mood::Angry, format!("第 {poke_streak} 下了！再戳本貓真要偷偷給你程式碼加個分號了，喵！")),
                (Mood::Shy, format!("嗚…連戳 {poke_streak} 下，毛都被你揉成棉花糖了啦，喵…")),
                (Mood::Cry, format!("第 {poke_streak} 下…本貓只是一隻無辜的小桌寵啊，喵…")),
                (Mood::Stare, format!("盯——第 {poke_streak} 下。今天 {daily_pokes} 次全記小本本上了，喵！")),
            ],
            Language::En => vec![
                (Mood::Sparkle, format!("{poke_streak} pokes… I have ascended into a cyber cat deity, nya~")),
                (Mood::Love, format!("{daily_pokes} pokes today and a {poke_streak}-streak — true love, nya~")),
                (Mood::Laugh, format!("Haha {poke_streak}x combo! Did you install an autoclicker, nya?")),
                (Mood::Peace, format!("Poke #{poke_streak} — I surrender, peace sign mode engaged, nya~")),
                (Mood::Coffee, format!("Aren't your fingers tired at {poke_streak}? Sip some coffee, nya~")),
                (Mood::Sleepy, format!("{poke_streak} rhythmic pokes… oddly soothing, getting sleepy, nya…")),
                (Mood::Yawn, format!("*Yawn*… poke #{poke_streak}, are you practicing a drum beat, nya~")),
                (Mood::Shock, format!("Alert! {poke_streak} pokes — ear radar overheating, nya!")),
                (Mood::Angry, format!("Poke #{poke_streak}! Keep going and I'll sneak a stray semicolon into your code, nya!")),
                (Mood::Shy, format!("M-mercy… {poke_streak} pokes fluffed me into a marshmallow, nya…")),
                (Mood::Cry, format!("Poke #{poke_streak}… I'm just an innocent little desktop cat, nya…")),
                (Mood::Stare, format!("*Stare*… #{poke_streak}. Logging all {daily_pokes} pokes today, nya!")),
            ],
            Language::Ja => vec![
                (Mood::Sparkle, format!("{poke_streak}連打…ボクは電脳猫神に昇格したにゃ〜")),
                (Mood::Love, format!("今日{daily_pokes}回・{poke_streak}連打って、もう愛だにゃ〜")),
                (Mood::Laugh, format!("あはは{poke_streak}コンボ！連射ツール使ってるにゃ？")),
                (Mood::Peace, format!("{poke_streak}回目、降参してピースしながら耐えるにゃ〜")),
                (Mood::Coffee, format!("{poke_streak}回も押して指疲れない？コーヒー飲もうにゃ〜")),
                (Mood::Sleepy, format!("{poke_streak}連打…子守唄みたいで眠くなってきたにゃ…")),
                (Mood::Yawn, format!("ふぁぁ…{poke_streak}回目、リズムゲームしてるのかにゃ〜")),
                (Mood::Shock, format!("警告！{poke_streak}連打で猫耳レーダーが過熱中にゃ！")),
                (Mood::Angry, format!("{poke_streak}回目！コードにこっそりセミコロン混ぜるにゃ！")),
                (Mood::Shy, format!("うぅ…{poke_streak}回も撫でられてフワフワになっちゃうにゃ…")),
                (Mood::Cry, format!("{poke_streak}回目…ボクただの無実なデスクトップ猫なのにゃ…")),
                (Mood::Stare, format!("じーっ…{poke_streak}回目。今日の{daily_pokes}回ぜんぶメモしたにゃ！")),
            ],
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    // Streak 10..=14: fourth-wall / bargaining / surrender phase
    if poke_streak >= 10 {
        let pool: Vec<(Mood, String)> = match lang {
            Language::ZhCn => vec![
                (Mood::Cry, format!("第 {poke_streak} 下了，拿两根小鱼干换我停战行不行，喵…")),
                (Mood::Shy, format!("别、别戳啦…{poke_streak} 下了，脸都红得发烫了，喵…")),
                (Mood::Coffee, format!("先停战！喝口咖啡，第 {poke_streak} 下算我请你了，喵~")),
                (Mood::Yawn, format!("呼…被你戳了 {poke_streak} 下，你到底有没有认真工作啊，喵~")),
                (Mood::Love, format!("行吧行吧，{poke_streak} 连戳算你诚意满分，勉强让你rua，喵~")),
                (Mood::Sparkle, format!("打破第四面墙：屏幕那边的你嘴角是不是翘起来了？({poke_streak}下)")),
                (Mood::Sweat, format!("微动开关在哭泣哦，连戳 {poke_streak} 下手不酸吗，喵…")),
                (Mood::Laugh, format!("算了不气了，你戳 {poke_streak} 下比打字还卖力呢，喵！")),
            ],
            Language::ZhTw => vec![
                (Mood::Cry, format!("第 {poke_streak} 下了，拿兩根小魚乾換我停戰行不行，喵…")),
                (Mood::Shy, format!("別、別戳啦…{poke_streak} 下了，臉都紅得發燙了，喵…")),
                (Mood::Coffee, format!("先停戰！喝口咖啡，第 {poke_streak} 下算我請你了，喵~")),
                (Mood::Yawn, format!("呼…被你戳了 {poke_streak} 下，你到底有沒有認真工作啊，喵~")),
                (Mood::Love, format!("行吧行吧，{poke_streak} 連戳算你誠意滿分，勉強讓你rua，喵~")),
                (Mood::Sparkle, format!("打破第四面牆：螢幕那邊的你嘴角是不是翹起來了？({poke_streak}下)")),
                (Mood::Sweat, format!("微動開關在哭泣喔，連戳 {poke_streak} 下手不痠嗎，喵…")),
                (Mood::Laugh, format!("算了不氣了，你戳 {poke_streak} 下比打字還賣力呢，喵！")),
            ],
            Language::En => vec![
                (Mood::Cry, format!("Poke #{poke_streak}… truce for two dried fish treats, okay, nya…")),
                (Mood::Shy, format!("S-stop it… {poke_streak} pokes is making me blush too hard, nya…")),
                (Mood::Coffee, format!("Truce! Grab a coffee — poke #{poke_streak} is on the house, nya~")),
                (Mood::Yawn, format!("Pheww… {poke_streak} pokes, are you getting ANY work done, nya~")),
                (Mood::Love, format!("Alright alright, {poke_streak} pokes proves dedication. Pets allowed, nya~")),
                (Mood::Sparkle, format!("Fourth wall check: you're grinning at the screen, aren't you? (#{poke_streak})")),
                (Mood::Sweat, format!("Your mouse microswitch is begging for mercy at #{poke_streak}, nya…")),
                (Mood::Laugh, format!("Can't stay mad — you poke harder than you type! (#{poke_streak})")),
            ],
            Language::Ja => vec![
                (Mood::Cry, format!("{poke_streak}回目…煮干し2本で停戦しないかにゃ…")),
                (Mood::Shy, format!("も、もうやめてにゃ…{poke_streak}回は照れすぎるにゃ…")),
                (Mood::Coffee, format!("休戦！コーヒー飲んで落ち着こ、{poke_streak}回目はオゴリにゃ〜")),
                (Mood::Yawn, format!("ふぅ…{poke_streak}回もつついて、仕事進んでるのかにゃ〜")),
                (Mood::Love, format!("わかったわかった、{poke_streak}連打の熱意に負けたにゃ〜")),
                (Mood::Sparkle, format!("メタ発言：画面の向こうでニヤニヤしてるでしょ？({poke_streak}回)")),
                (Mood::Sweat, format!("マウスのスイッチが泣いてるにゃ、{poke_streak}回目だぞ…")),
                (Mood::Laugh, format!("もう怒れないにゃ、タイピングより全力だにゃ！({poke_streak}回)")),
            ],
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    // Streak 6..=9: varied escalating reactions
    if poke_streak >= 6 {
        let pool: Vec<(Mood, String)> = match lang {
            Language::ZhCn => vec![
                (Mood::Angry, format!("连戳 {poke_streak} 下了！！再戳本猫真咬你光标了啊，喵！")),
                (Mood::Stare, format!("盯——{poke_streak} 下。你是不是以为本猫没脾气，喵？")),
                (Mood::Sweat, format!("呼哧呼哧…连点 {poke_streak} 下，你这手速该去打音游，喵！")),
                (Mood::Shock, format!("哇！{poke_streak} 连击，呆毛都要被你震飞了，喵！")),
                (Mood::Laugh, format!("噗，{poke_streak} 连戳！今天键盘没鼠标忙吧，喵~")),
                (Mood::Paw, format!("举爪喊停！{poke_streak} 下达标，再点要收加班费了，喵！")),
                (Mood::Cry, format!("呜哇…连戳 {poke_streak} 下，头都快被戳晕啦，喵…")),
                (Mood::Think, format!("嗯…连续戳了 {poke_streak} 下，是不是在逃避某个 Bug，喵？")),
            ],
            Language::ZhTw => vec![
                (Mood::Angry, format!("連戳 {poke_streak} 下了！！再戳本貓真咬你游標了啊，喵！")),
                (Mood::Stare, format!("盯——{poke_streak} 下。你是不是以為本貓沒脾氣，喵？")),
                (Mood::Sweat, format!("呼哧呼哧…連點 {poke_streak} 下，你這手速該去打音遊，喵！")),
                (Mood::Shock, format!("哇！{poke_streak} 連擊，呆毛都要被你震飛了，喵！")),
                (Mood::Laugh, format!("噗，{poke_streak} 連戳！今天鍵盤沒滑鼠忙吧，喵~")),
                (Mood::Paw, format!("舉爪喊停！{poke_streak} 下達標，再點要收加班費了，喵！")),
                (Mood::Cry, format!("嗚哇…連戳 {poke_streak} 下，頭都快被戳暈啦，喵…")),
                (Mood::Think, format!("嗯…連續戳了 {poke_streak} 下，是不是在逃避某個 Bug，喵？")),
            ],
            Language::En => vec![
                (Mood::Angry, format!("{poke_streak} pokes in a row?! Keep going and I'll bite your cursor, nya!")),
                (Mood::Stare, format!("*Stare*… {poke_streak}. Think I won't plot revenge, nya?")),
                (Mood::Sweat, format!("Whoa {poke_streak} clicks — go play a rhythm game with that APM, nya!")),
                (Mood::Shock, format!("Yikes! {poke_streak}x combo nearly launched my ahoge off, nya!")),
                (Mood::Laugh, format!("Hehe {poke_streak} pokes! Your mouse is busier than your keyboard today, nya~")),
                (Mood::Paw, format!("Paw up! Limit reached at {poke_streak} — next one costs overtime treats, nya!")),
                (Mood::Cry, format!("Oof… {poke_streak} pokes straight, my head is spinning, nya…")),
                (Mood::Think, format!("Hmm… {poke_streak} pokes in a row. Dodging a scary bug, nya?")),
            ],
            Language::Ja => vec![
                (Mood::Angry, format!("{poke_streak}回連続はやりすぎにゃ！！カーソル噛むにゃ！")),
                (Mood::Stare, format!("じーっ…{poke_streak}回。怒らないと思ってるのかにゃ？")),
                (Mood::Sweat, format!("{poke_streak}連打とか、その速さで音ゲーやってきてにゃ！")),
                (Mood::Shock, format!("ひゃっ！{poke_streak}コンボでアホ毛が飛んでくにゃ！")),
                (Mood::Laugh, format!("ぷっ、{poke_streak}連打！今日はキーボードよりマウスが忙しいにゃ〜")),
                (Mood::Paw, format!("ストップ！{poke_streak}回で規定達成、次は残業代もらうにゃ！")),
                (Mood::Cry, format!("うぅ…{poke_streak}回連続で目が回ってきたにゃ…")),
                (Mood::Think, format!("んー…{poke_streak}連打って、難しいバグから逃避中にゃ？")),
            ],
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    // Streak 4..=5
    if poke_streak == 4 || poke_streak == 5 {
        let pool: Vec<(Mood, String)> = match lang {
            Language::ZhCn => vec![
                (
                    Mood::Shock,
                    "哇哇别连点啦！毛都要被你撸炸了，先歇会儿，喵！".to_string(),
                ),
                (
                    Mood::Cry,
                    "呜…怎么连着戳我，本猫今天很乖的呀，喵…".to_string(),
                ),
                (Mood::Sweat, "慢点慢点！你手指装了弹簧吗，喵…".to_string()),
                (Mood::Shy, "喂…连着戳这么多下，会害羞的啦，喵…".to_string()),
                (
                    Mood::Paw,
                    "举起肉垫防御！不许再偷袭本猫了，喵！".to_string(),
                ),
                (
                    Mood::Angry,
                    "哼！再连点就要收你小鱼干当精神损失费了，喵！".to_string(),
                ),
            ],
            Language::ZhTw => vec![
                (
                    Mood::Shock,
                    "哇哇別連點啦！毛都要被你擼炸了，先歇會兒，喵！".to_string(),
                ),
                (
                    Mood::Cry,
                    "嗚…怎麼連著戳我，本貓今天很乖的呀，喵…".to_string(),
                ),
                (Mood::Sweat, "慢點慢點！你手指裝了彈簧嗎，喵…".to_string()),
                (Mood::Shy, "喂…連著戳這麼多下，會害羞的啦，喵…".to_string()),
                (
                    Mood::Paw,
                    "舉起肉墊防禦！不許再偷襲本貓了，喵！".to_string(),
                ),
                (
                    Mood::Angry,
                    "哼！再連點就要收你小魚乾當精神損失費了，喵！".to_string(),
                ),
            ],
            Language::En => vec![
                (
                    Mood::Shock,
                    "Whoa stop spamming clicks! My fur is all static now, nya!".to_string(),
                ),
                (
                    Mood::Cry,
                    "Sniff… why keep poking me, I've been a good cat today, nya…".to_string(),
                ),
                (
                    Mood::Sweat,
                    format!("Easy easy! Are your fingers spring-loaded? ({poke_streak}x)"),
                ),
                (
                    Mood::Shy,
                    "H-hey… poking me this much is embarrassing, nya…".to_string(),
                ),
                (
                    Mood::Paw,
                    "Paws up, shield mode! No more sneak attacks, nya!".to_string(),
                ),
                (
                    Mood::Angry,
                    "Hmph! One more spam click and I'm charging a fish-treat tax, nya!".to_string(),
                ),
            ],
            Language::Ja => vec![
                (
                    Mood::Shock,
                    "わわっ連打やめてにゃ！毛が逆立っちゃうにゃ！".to_string(),
                ),
                (
                    Mood::Cry,
                    "うぅ…なんで連打するのにゃ、今日お利口だったのにゃ…".to_string(),
                ),
                (
                    Mood::Sweat,
                    "ゆっくり押してにゃ！指にバネでも入ってるのかにゃ…".to_string(),
                ),
                (
                    Mood::Shy,
                    "も、もう…連続でつつくのは照れるにゃ…".to_string(),
                ),
                (
                    Mood::Paw,
                    format!("肉球ガード発動！不意打ち禁止にゃ！({poke_streak}回)"),
                ),
                (
                    Mood::Angry,
                    "ふんっ！これ以上連打したら煮干し代請求するにゃ！".to_string(),
                ),
            ],
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    // Streak 3
    if poke_streak == 3 {
        let pool: Vec<(Mood, String)> = match lang {
            Language::ZhCn => vec![
                (
                    Mood::Laugh,
                    format!("今天都摸 {daily_pokes} 次头了，是有多无聊啊你，喵~"),
                ),
                (
                    Mood::Wink,
                    "三连戳达成！这是在跟我打暗号吗，喵~".to_string(),
                ),
                (
                    Mood::Stare,
                    "盯——突然连戳三下，是不是想偷偷摸鱼，喵？".to_string(),
                ),
                (
                    Mood::Shy,
                    "唔…一下两下三下，耳朵都要被你揉软了，喵…".to_string(),
                ),
                (
                    Mood::Think,
                    format!("第 {daily_pokes} 次互动啦，要不要本猫给你泡杯咖啡？喵~"),
                ),
            ],
            Language::ZhTw => vec![
                (
                    Mood::Laugh,
                    format!("今天都摸 {daily_pokes} 次頭了，是有多無聊啊你，喵~"),
                ),
                (
                    Mood::Wink,
                    "三連戳達成！這是在跟我打暗號嗎，喵~".to_string(),
                ),
                (
                    Mood::Stare,
                    "盯——突然連戳三下，是不是想偷偷摸魚，喵？".to_string(),
                ),
                (
                    Mood::Shy,
                    "唔…一下兩下三下，耳朵都要被你揉軟了，喵…".to_string(),
                ),
                (
                    Mood::Think,
                    format!("第 {daily_pokes} 次互動啦，要不要本貓給你泡杯咖啡？喵~"),
                ),
            ],
            Language::En => vec![
                (
                    Mood::Laugh,
                    format!("{daily_pokes} headpats today already — procrastinating, nya~?"),
                ),
                (
                    Mood::Wink,
                    "Triple poke! Is that a secret Morse code, nya~".to_string(),
                ),
                (
                    Mood::Stare,
                    "*Stare*… three pokes in a row. Taking a sneaky break, nya?".to_string(),
                ),
                (
                    Mood::Shy,
                    "One, two, three… careful, my ears are ticklish, nya…".to_string(),
                ),
                (
                    Mood::Think,
                    format!("Interaction #{daily_pokes} today — should I brew coffee, nya~"),
                ),
            ],
            Language::Ja => vec![
                (
                    Mood::Laugh,
                    format!("今日もう {daily_pokes} 回も撫でてるにゃ、暇なのかにゃ〜？"),
                ),
                (
                    Mood::Wink,
                    "3連つつき！秘密のモールス信号かにゃ〜".to_string(),
                ),
                (
                    Mood::Stare,
                    "じーっ…急に3連打、サボりたいだけじゃにゃいの？".to_string(),
                ),
                (
                    Mood::Shy,
                    "いち、に、さん…耳がくすぐったいにゃ…".to_string(),
                ),
                (
                    Mood::Think,
                    format!("本日{daily_pokes}回目のタップにゃ、コーヒー淹れよっかにゃ〜"),
                ),
            ],
        };
        return pick_non_repeating_owned(pool, avoid);
    }

    if let Some(tr) = track {
        if fastrand::f64() < 0.25 {
            let s = tr.format_short();
            let msg = match lang {
                Language::ZhCn => format!("耳机里正放着 {s} 呢，本猫跟着晃脑袋中，喵~"),
                Language::ZhTw => format!("耳機裡正放著 {s} 呢，本貓跟著晃腦袋中，喵~"),
                Language::En => format!("Jamming to {s} right now, nya~"),
                Language::Ja => format!("今 {s} を聴きながらノリノリにゃ〜"),
            };
            if avoid != Some(msg.as_str()) {
                return (Mood::Music, msg);
            }
        }
    }

    let hw_str = format_hw_summary(lang, hw);
    let quips: Vec<(Mood, String)> = match lang {
        Language::ZhCn => vec![
            (
                Mood::Wink,
                format!("戳我干嘛？当前 {hw_str}，还挺稳的嘛，喵~"),
            ),
            (
                Mood::Stare,
                "别光顾着戳猫，刚才敲的代码编译过了没，喵？".to_string(),
            ),
            (
                Mood::Peace,
                "比个耶！今天折腾系统还算顺利吧，喵！".to_string(),
            ),
            (
                Mood::Laugh,
                "噗嗤，你不会以为本猫没看见你刚才偷偷摸鱼吧，喵？".to_string(),
            ),
            (
                Mood::Paw,
                format!("举爪报数！当前 {hw_str}，一切尽在本猫掌握中，喵~"),
            ),
            (
                Mood::Shock,
                "哇！突然戳我一下吓本猫一跳，耳朵都要竖直了，喵！".to_string(),
            ),
            (
                Mood::Angry,
                "再戳本猫就要咬你光标了啊！长按可以拖我去别处，喵！".to_string(),
            ),
            (
                Mood::Sweat,
                "窗口滑这么快，本猫在角落里都要晕车了，喵...".to_string(),
            ),
            (
                Mood::Sparkle,
                format!("巡检报告：{hw_str}。右键可以打开设置卡片调参数哦，喵~"),
            ),
            (
                Mood::Think,
                "嗯哼…在想你下一行代码会不会又写出新 Bug 呢，喵~".to_string(),
            ),
            (
                Mood::Shy,
                "干、干嘛一直戳本猫啦…怪不好意思的，喵…".to_string(),
            ),
            (
                Mood::Cry,
                "呜呜…写不出代码也别拿本猫出气嘛，喵…".to_string(),
            ),
            (
                Mood::Yawn,
                "哈啊——稍微有点困了呢，你也别太肝啦，喵~".to_string(),
            ),
            (
                Mood::Love,
                "给认真写代码的你比个心！今天也辛苦啦，喵~".to_string(),
            ),
            (
                Mood::Coffee,
                "端杯热咖啡续续命，记得起身伸个懒腰喝口水哦，喵~".to_string(),
            ),
        ],
        Language::ZhTw => vec![
            (
                Mood::Wink,
                format!("戳我幹嘛？目前 {hw_str}，還挺穩的嘛，喵~"),
            ),
            (
                Mood::Stare,
                "別光顧著戳貓，剛才敲的程式碼編譯過了沒，喵？".to_string(),
            ),
            (
                Mood::Peace,
                "比個耶！今天折騰系統還算順利吧，喵！".to_string(),
            ),
            (
                Mood::Laugh,
                "噗嗤，你不會以為本貓沒看見你剛才偷偷摸魚吧，喵？".to_string(),
            ),
            (
                Mood::Paw,
                format!("舉爪報數！目前 {hw_str}，一切盡在本貓掌握中，喵~"),
            ),
            (
                Mood::Shock,
                "哇！突然戳我一下嚇本貓一跳，耳朵都要豎直了，喵！".to_string(),
            ),
            (
                Mood::Angry,
                "再戳本貓就要咬你游標了啊！長按可以拖我去別處，喵！".to_string(),
            ),
            (
                Mood::Sweat,
                "視窗滑這麼快，本貓在角落裡都要暈車了，喵...".to_string(),
            ),
            (
                Mood::Sparkle,
                format!("巡檢報告：{hw_str}。右鍵可以打開設定卡片調參數喔，喵~"),
            ),
            (
                Mood::Think,
                "嗯哼…在想你下一行程式碼會不會又寫出新 Bug 呢，喵~".to_string(),
            ),
            (
                Mood::Shy,
                "幹、幹嘛一直戳本貓啦…怪不好意思的，喵…".to_string(),
            ),
            (
                Mood::Cry,
                "嗚嗚…寫不出程式碼也別拿本貓出氣嘛，喵…".to_string(),
            ),
            (
                Mood::Yawn,
                "哈啊——稍微有點睏了呢，你也別太肝啦，喵~".to_string(),
            ),
            (
                Mood::Love,
                "給認真寫程式碼的你比個心！今天也辛苦啦，喵~".to_string(),
            ),
            (
                Mood::Coffee,
                "端杯熱咖啡續續命，記得起身伸個懶腰喝口水喔，喵~".to_string(),
            ),
        ],
        Language::En => vec![
            (
                Mood::Wink,
                format!("Why poke me? {hw_str} — running smooth, nya~"),
            ),
            (
                Mood::Stare,
                "Quit poking the cat — did your last build even compile, nya?".to_string(),
            ),
            (
                Mood::Peace,
                "Peace sign! Hope your workflow is going smoothly today, nya!".to_string(),
            ),
            (
                Mood::Laugh,
                "Hehe, did you think I didn't notice you slacking off, nya?".to_string(),
            ),
            (
                Mood::Paw,
                format!("Paw check! {hw_str} — everything's under control, nya~"),
            ),
            (
                Mood::Shock,
                "Whoa! You startled me — my ears went straight up, nya!".to_string(),
            ),
            (
                Mood::Angry,
                "Poke me again and I'll nibble your cursor! Hold to drag me, nya!".to_string(),
            ),
            (
                Mood::Sweat,
                "Windows flying so fast I'm getting dizzy in the corner, nya...".to_string(),
            ),
            (
                Mood::Sparkle,
                format!("Status report: {hw_str}. Right-click to open Settings, nya~"),
            ),
            (
                Mood::Think,
                "Hmm... wondering if your next line of code will summon a new bug, nya~"
                    .to_string(),
            ),
            (
                Mood::Shy,
                "H-hey, why do you keep poking me like that... it's embarrassing, nya..."
                    .to_string(),
            ),
            (
                Mood::Cry,
                "Sniffle... don't take your bugs out on poor little me, nya...".to_string(),
            ),
            (
                Mood::Yawn,
                "*Yaaawn*... getting a bit drowsy — don't overwork yourself, nya~".to_string(),
            ),
            (
                Mood::Love,
                "Sending you a big heart for working so hard today, nya~".to_string(),
            ),
            (
                Mood::Coffee,
                "Sipping a hot coffee — remember to stretch and hydrate too, nya~".to_string(),
            ),
        ],
        Language::Ja => vec![
            (
                Mood::Wink,
                format!("つついてどうしたにゃ？{hw_str}、快調だにゃ〜"),
            ),
            (
                Mood::Stare,
                "猫をつついてる場合かにゃ？さっきのコード通ったかにゃ？".to_string(),
            ),
            (Mood::Peace, "ピース！今日も開発は順調かにゃ？".to_string()),
            (
                Mood::Laugh,
                "ふふっ、さっきサボってたのバレてるにゃ〜？".to_string(),
            ),
            (
                Mood::Paw,
                format!("点呼するにゃ！現在 {hw_str}、異常なしにゃ〜"),
            ),
            (
                Mood::Shock,
                "わっ！急につつかれてビックリしたにゃ！耳がピンとなったにゃ！".to_string(),
            ),
            (
                Mood::Angry,
                "またつついたらカーソル噛むにゃ！長押しで移動できるにゃ！".to_string(),
            ),
            (
                Mood::Sweat,
                "ウィンドウ速すぎて隅っこで画面酔いしそうにゃ…".to_string(),
            ),
            (
                Mood::Sparkle,
                format!("点検報告：{hw_str}。右クリックで設定カードが開くにゃ〜"),
            ),
            (
                Mood::Think,
                "んー…次のコードでまた新しいバグ生まないか考え中にゃ〜".to_string(),
            ),
            (
                Mood::Shy,
                "な、なんでそんなにつつくのにゃ…ちょっと照れるにゃ…".to_string(),
            ),
            (
                Mood::Cry,
                "うぅ…バグが出ても猫に八つ当たりしないでにゃ…".to_string(),
            ),
            (
                Mood::Yawn,
                "ふぁぁ…ちょっと眠くなってきたにゃ、無理しすぎないでにゃ〜".to_string(),
            ),
            (
                Mood::Love,
                "頑張ってるキミにハート送るにゃ！今日もお疲れさまにゃ〜".to_string(),
            ),
            (
                Mood::Coffee,
                "ホットコーヒーで一息ついてるにゃ、キミも少し休憩してにゃ〜".to_string(),
            ),
        ],
    };
    pick_non_repeating_owned(quips, avoid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_resolution_and_cycle_work() {
        assert_eq!(Language::resolve("zh-CN"), Language::ZhCn);
        assert_eq!(Language::resolve("zh_TW"), Language::ZhTw);
        assert_eq!(Language::resolve("zh-Hant"), Language::ZhTw);
        assert_eq!(Language::resolve("en_US.UTF-8"), Language::En);
        assert_eq!(Language::resolve("ja_JP.UTF-8"), Language::Ja);

        let mut lang = Language::ZhCn;
        lang = lang.next();
        assert_eq!(lang, Language::ZhTw);
        lang = lang.next();
        assert_eq!(lang, Language::En);
        lang = lang.next();
        assert_eq!(lang, Language::Ja);
        lang = lang.next();
        assert_eq!(lang, Language::ZhCn);

        for l in [Language::ZhCn, Language::ZhTw, Language::En, Language::Ja] {
            let ui = ui_strings(l);
            assert!(!ui.app_title.is_empty());
            assert!(!ui.row_language.is_empty());
            assert!(!ui.ai_dialog_title.is_empty());
            assert!(!ui.btn_copy_fix.is_empty());
            assert!(!ui.btn_copied.is_empty());
            assert!(!ui.btn_close.is_empty());
            assert!(!ui.btn_follow_up.is_empty());
            assert!(!ui.btn_followup_explain.is_empty());
            assert!(!ui.btn_followup_alt.is_empty());
            assert!(!ui.btn_followup_clip.is_empty());
            assert!(!ui.btn_followup_cli.is_empty());
            assert!(!ui.ai_followup_thinking.is_empty());
            assert!(!ui.ai_followup_clip_empty.is_empty());
            assert!(!ui.ai_followup_cmd_hint.is_empty());
            assert!(!msg_welcome(l).is_empty());
            assert!(!msg_welcome(l).to_ascii_lowercase().contains("180hz"));
        }
    }

    #[test]
    fn media_playing_pokes_return_dedicated_varied_quips() {
        let hw = HwStatus::default();
        let tr = TrackInfo {
            title: "Starlight".to_string(),
            artist: Some("Luna".to_string()),
        };
        for l in [Language::ZhCn, Language::ZhTw, Language::En, Language::Ja] {
            let (m1, q1) = pick_localized_quip(l, &hw, 1, 1, true, Some(&tr), None);
            assert!(!q1.is_empty());
            assert!(q1.contains("Starlight"), "expected track name in {q1}");
            let (_, q2) = pick_localized_quip(l, &hw, 1, 2, true, Some(&tr), Some(&q1));
            assert_ne!(q1, q2);
            let _ = m1;

            let (_, q_notrack) = pick_localized_quip(l, &hw, 1, 3, true, None, None);
            assert!(!q_notrack.is_empty());

            let (_, q_s3) = pick_localized_quip(l, &hw, 3, 4, true, Some(&tr), None);
            assert!(!q_s3.is_empty());

            let (_, q_s7) = pick_localized_quip(l, &hw, 7, 8, true, Some(&tr), None);
            assert!(!q_s7.is_empty());
        }
    }
}
