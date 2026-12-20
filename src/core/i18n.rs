use crate::core::mood::Mood;
use crate::platform::{HwStatus, TrackInfo};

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
        Language::ZhCn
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
                if !s.is_empty() && !s.eq_ignore_ascii_case("C") && !s.eq_ignore_ascii_case("POSIX") {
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
        },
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
        Language::ZhCn => "✨ Material 3 焕新界面 + 180Hz 丝滑拖动上线！右键可打开⚙️设置卡片，喵~",
        Language::ZhTw => "✨ Material 3 煥新介面 + 180Hz 絲滑拖動上線！右鍵可開啟⚙️設定卡片，喵~",
        Language::En => "✨ Material 3 UI & 180Hz smooth drag ready! Right-click for ⚙️ Settings, nya~",
        Language::Ja => "✨ Material 3 UI＆180Hz 滑らかドラッグ実装！右クリックで⚙️設定を開けるにゃ〜",
    }
}

pub fn msg_drag_drop(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "就蹲这儿了，视野还挺不错嘛，喵~",
        Language::ZhTw => "就蹲這兒了，視野還挺不錯嘛，喵~",
        Language::En => "I'll perch right here — nice view, nya~",
        Language::Ja => "ここにするにゃ、なかなか見晴らしいいにゃ〜",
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
        Language::En => format!("🔥 GPU hit {gpu}°C! Your rig could fry cat treats right now, nya!"),
        Language::Ja => format!("🔥 GPUが {gpu}°C まで上がったにゃ！ケースでカリカリ焼けそうにゃ！"),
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
        Language::ZhCn => format!("🌙 都 {hour:02}:{min:02} 了还在肝啊？早点睡吧，头发和猫都很珍贵，喵~"),
        Language::ZhTw => format!("🌙 都 {hour:02}:{min:02} 了還在肝啊？早點睡吧，頭髮和貓都很珍貴，喵~"),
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

pub fn pick_localized_quip(
    lang: Language,
    hw: &HwStatus,
    poke_streak: u32,
    daily_pokes: u32,
    track: Option<&TrackInfo>,
) -> (Mood, String) {
    if poke_streak >= 6 {
        return (
            Mood::Angry,
            match lang {
                Language::ZhCn => format!("连戳 {poke_streak} 下了！！再戳本猫真咬你光标了啊，喵！"),
                Language::ZhTw => format!("連戳 {poke_streak} 下了！！再戳本貓真咬你游標了啊，喵！"),
                Language::En => format!("{poke_streak} pokes in a row?! Keep going and I'll bite your cursor, nya!"),
                Language::Ja => format!("{poke_streak}回連続はやりすぎにゃ！！カーソル噛むにゃ！"),
            },
        );
    }
    if poke_streak == 4 || poke_streak == 5 {
        let mood = if fastrand::bool() {
            Mood::Shock
        } else {
            Mood::Cry
        };
        return (
            mood,
            match lang {
                Language::ZhCn => "哇哇别连点啦！毛都要被你撸炸了，先歇会儿，喵！".to_string(),
                Language::ZhTw => "哇哇別連點啦！毛都要被你擼炸了，先歇會兒，喵！".to_string(),
                Language::En => "Whoa stop spamming clicks! My fur is all static now, nya!".to_string(),
                Language::Ja => "わわっ連打やめてにゃ！毛が逆立っちゃうにゃ！".to_string(),
            },
        );
    }
    if poke_streak == 3 {
        return (
            Mood::Laugh,
            match lang {
                Language::ZhCn => format!("今天都摸 {daily_pokes} 次头了，是有多无聊啊你，喵~"),
                Language::ZhTw => format!("今天都摸 {daily_pokes} 次頭了，是有多無聊啊你，喵~"),
                Language::En => format!("{daily_pokes} headpats today already — procrastinating, nya~?"),
                Language::Ja => format!("今日もう {daily_pokes} 回も撫でてるにゃ、暇なのかにゃ〜？"),
            },
        );
    }

    if let Some(tr) = track {
        if fastrand::f64() < 0.25 {
            let s = tr.format_short();
            return (
                Mood::Music,
                match lang {
                    Language::ZhCn => format!("耳机里正放着 {s} 呢，本猫跟着晃脑袋中，喵~"),
                    Language::ZhTw => format!("耳機裡正放著 {s} 呢，本貓跟著晃腦袋中，喵~"),
                    Language::En => format!("Jamming to {s} right now, nya~"),
                    Language::Ja => format!("今 {s} を聴きながらノリノリにゃ〜"),
                },
            );
        }
    }

    let hw_str = format_hw_summary(lang, hw);
    let quips: [(Mood, String); 15] = match lang {
        Language::ZhCn => [
            (Mood::Wink, format!("戳我干嘛？当前 {hw_str}，还挺稳的嘛，喵~")),
            (Mood::Stare, "别光顾着戳猫，刚才敲的代码编译过了没，喵？".to_string()),
            (Mood::Peace, "比个耶！今天折腾系统还算顺利吧，喵！".to_string()),
            (Mood::Laugh, "噗嗤，你不会以为本猫没看见你刚才偷偷摸鱼吧，喵？".to_string()),
            (Mood::Paw, format!("举爪报数！当前 {hw_str}，一切尽在本猫掌握中，喵~")),
            (Mood::Shock, "哇！突然戳我一下吓本猫一跳，耳朵都要竖直了，喵！".to_string()),
            (Mood::Angry, "再戳本猫就要咬你光标了啊！长按可以拖我去别处，喵！".to_string()),
            (Mood::Sweat, "窗口滑这么快，本猫在角落里都要晕车了，喵...".to_string()),
            (Mood::Sparkle, format!("巡检报告：{hw_str}。右键可以打开设置卡片调参数哦，喵~")),
            (Mood::Think, "嗯哼…在想你下一行代码会不会又写出新 Bug 呢，喵~".to_string()),
            (Mood::Shy, "干、干嘛一直戳本猫啦…怪不好意思的，喵…".to_string()),
            (Mood::Cry, "呜呜…写不出代码也别拿本猫出气嘛，喵…".to_string()),
            (Mood::Yawn, "哈啊——稍微有点困了呢，你也别太肝啦，喵~".to_string()),
            (Mood::Love, "给认真写代码的你比个心！今天也辛苦啦，喵~".to_string()),
            (Mood::Coffee, "端杯热咖啡续续命，记得起身伸个懒腰喝口水哦，喵~".to_string()),
        ],
        Language::ZhTw => [
            (Mood::Wink, format!("戳我幹嘛？目前 {hw_str}，還挺穩的嘛，喵~")),
            (Mood::Stare, "別光顧著戳貓，剛才敲的程式碼編譯過了沒，喵？".to_string()),
            (Mood::Peace, "比個耶！今天折騰系統還算順利吧，喵！".to_string()),
            (Mood::Laugh, "噗嗤，你不會以為本貓沒看見你剛才偷偷摸魚吧，喵？".to_string()),
            (Mood::Paw, format!("舉爪報數！目前 {hw_str}，一切盡在本貓掌握中，喵~")),
            (Mood::Shock, "哇！突然戳我一下嚇本貓一跳，耳朵都要豎直了，喵！".to_string()),
            (Mood::Angry, "再戳本貓就要咬你游標了啊！長按可以拖我去別處，喵！".to_string()),
            (Mood::Sweat, "視窗滑這麼快，本貓在角落裡都要暈車了，喵...".to_string()),
            (Mood::Sparkle, format!("巡檢報告：{hw_str}。右鍵可以打開設定卡片調參數喔，喵~")),
            (Mood::Think, "嗯哼…在想你下一行程式碼會不會又寫出新 Bug 呢，喵~".to_string()),
            (Mood::Shy, "幹、幹嘛一直戳本貓啦…怪不好意思的，喵…".to_string()),
            (Mood::Cry, "嗚嗚…寫不出程式碼也別拿本貓出氣嘛，喵…".to_string()),
            (Mood::Yawn, "哈啊——稍微有點睏了呢，你也別太肝啦，喵~".to_string()),
            (Mood::Love, "給認真寫程式碼的你比個心！今天也辛苦啦，喵~".to_string()),
            (Mood::Coffee, "端杯熱咖啡續續命，記得起身伸個懶腰喝口水喔，喵~".to_string()),
        ],
        Language::En => [
            (Mood::Wink, format!("Why poke me? {hw_str} — running smooth, nya~")),
            (Mood::Stare, "Quit poking the cat — did your last build even compile, nya?".to_string()),
            (Mood::Peace, "Peace sign! Hope your workflow is going smoothly today, nya!".to_string()),
            (Mood::Laugh, "Hehe, did you think I didn't notice you slacking off, nya?".to_string()),
            (Mood::Paw, format!("Paw check! {hw_str} — everything's under control, nya~")),
            (Mood::Shock, "Whoa! You startled me — my ears went straight up, nya!".to_string()),
            (Mood::Angry, "Poke me again and I'll nibble your cursor! Hold to drag me, nya!".to_string()),
            (Mood::Sweat, "Windows flying so fast I'm getting dizzy in the corner, nya...".to_string()),
            (Mood::Sparkle, format!("Status report: {hw_str}. Right-click to open Settings, nya~")),
            (Mood::Think, "Hmm... wondering if your next line of code will summon a new bug, nya~".to_string()),
            (Mood::Shy, "H-hey, why do you keep poking me like that... it's embarrassing, nya...".to_string()),
            (Mood::Cry, "Sniffle... don't take your bugs out on poor little me, nya...".to_string()),
            (Mood::Yawn, "*Yaaawn*... getting a bit drowsy — don't overwork yourself, nya~".to_string()),
            (Mood::Love, "Sending you a big heart for working so hard today, nya~".to_string()),
            (Mood::Coffee, "Sipping a hot coffee — remember to stretch and hydrate too, nya~".to_string()),
        ],
        Language::Ja => [
            (Mood::Wink, format!("つついてどうしたにゃ？{hw_str}、快調だにゃ〜")),
            (Mood::Stare, "猫をつついてる場合かにゃ？さっきのコード通ったかにゃ？".to_string()),
            (Mood::Peace, "ピース！今日も開発は順調かにゃ？".to_string()),
            (Mood::Laugh, "ふふっ、さっきサボってたのバレてるにゃ〜？".to_string()),
            (Mood::Paw, format!("点呼するにゃ！現在 {hw_str}、異常なしにゃ〜")),
            (Mood::Shock, "わっ！急につつかれてビックリしたにゃ！耳がピンとなったにゃ！".to_string()),
            (Mood::Angry, "またつついたらカーソル噛むにゃ！長押しで移動できるにゃ！".to_string()),
            (Mood::Sweat, "ウィンドウ速すぎて隅っこで画面酔いしそうにゃ…".to_string()),
            (Mood::Sparkle, format!("点検報告：{hw_str}。右クリックで設定カードが開くにゃ〜")),
            (Mood::Think, "んー…次のコードでまた新しいバグ生まないか考え中にゃ〜".to_string()),
            (Mood::Shy, "な、なんでそんなにつつくのにゃ…ちょっと照れるにゃ…".to_string()),
            (Mood::Cry, "うぅ…バグが出ても猫に八つ当たりしないでにゃ…".to_string()),
            (Mood::Yawn, "ふぁぁ…ちょっと眠くなってきたにゃ、無理しすぎないでにゃ〜".to_string()),
            (Mood::Love, "頑張ってるキミにハート送るにゃ！今日もお疲れさまにゃ〜".to_string()),
            (Mood::Coffee, "ホットコーヒーで一息ついてるにゃ、キミも少し休憩してにゃ〜".to_string()),
        ],
    };
    let idx = fastrand::usize(..quips.len());
    quips[idx].clone()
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
            assert!(!msg_welcome(l).is_empty());
        }
    }
}
