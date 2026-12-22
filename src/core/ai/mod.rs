mod client;
mod memory;
mod protocol;
#[cfg(test)]
mod tests;

pub use client::*;
pub use memory::*;
#[cfg(test)]
pub use protocol::*;

use crate::core::config::AiConfig;
use crate::core::i18n::Language;
use crate::core::mood::Mood;

const ALL_MOOD_LIST: &str = "wink, stare, angry, sweat, sparkle, sleepy, peace, shock, paw, drag, laugh, music, think, shy, cry, yawn, love, coffee";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiReply {
    pub mood: Mood,
    pub bubble: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub enum AiTrigger {
    Poke {
        streak: u32,
        daily_pokes: u32,
        hw_summary: String,
        media_playing: bool,
        track: Option<String>,
    },
    MediaChanged {
        track: String,
    },
    GpuHot {
        temp_c: i32,
    },
    RamHigh {
        ram_pct: u8,
    },
    PomodoroDone {
        mins: u64,
    },
    LateNight {
        hour: u32,
        min: u32,
    },
    ConnectionTest,
    DiagnoseBubble {
        command: String,
        exit_code: i32,
        cwd: String,
        local_hint: Option<String>,
    },
    DiagnoseFollowUp {
        prompt: String,
    },
}

#[derive(Debug, Clone)]
pub struct AiRequest {
    pub id: u64,
    pub lang: Language,
    pub trigger: AiTrigger,
    pub fallback_text: String,
    pub fallback_mood: Mood,
    pub duration_secs: u64,
    pub showed_thinking: bool,
    pub config: AiConfig,
    pub history: Vec<ChatMessage>,
    pub summary: String,
    pub session_id: String,
    pub memory_gen: u64,
}

#[derive(Debug, Clone)]
pub struct AiResult {
    pub id: u64,
    pub reply: Result<AiReply, String>,
    pub fallback_text: String,
    pub fallback_mood: Mood,
    pub duration_secs: u64,
    pub showed_thinking: bool,
    pub is_test: bool,
    pub is_diagnose_bubble: bool,
    pub is_dialog_followup: bool,
    pub user_prompt: String,
    pub session_id: String,
    pub dialog_summary: String,
    pub memory_gen: u64,
}

pub struct DiagnoseInput<'a> {
    pub command: &'a str,
    pub exit_code: i32,
    pub cwd: &'a str,
    pub stderr_snippet: Option<&'a str>,
    pub user_note: Option<&'a str>,
}

fn lang_instruction(lang: Language) -> &'static str {
    match lang {
        Language::ZhCn => "Simplified Chinese (简体中文)",
        Language::ZhTw => "Traditional Chinese (繁體中文)",
        Language::En => "English",
        Language::Ja => "Japanese (日本語)",
    }
}

pub(super) fn persona_block(cfg: &AiConfig, lang: Language) -> String {
    let custom = cfg.persona.trim();
    if !custom.is_empty() {
        return format!("Persona: {custom}");
    }
    match lang {
        Language::ZhCn => "Persona: 你是“哈基米”，住在用户桌面上的紫发猫耳少女桌宠。性格灵动、有一点点傲娇但很关心主人，说话自然俏皮，经常带“喵~”。".to_string(),
        Language::ZhTw => "Persona: 妳是「哈基米」，住在用戶桌面上的紫髮貓耳少女桌寵。性格靈動、帶一點點傲嬌但很關心主人，說話自然俏皮，常帶「喵~」。".to_string(),
        Language::En => "Persona: You are Hakimi, a lively purple-haired catgirl desktop pet. Slightly tsundere yet caring, playful and natural, often ending with 'nya~'.".to_string(),
        Language::Ja => "Persona: あなたはデスクトップに住む紫髪の猫耳少女「ハキミ」。ちょっとツンデレだけど優しくてお茶目、語尾はよく「にゃ〜」。".to_string(),
    }
}

pub(super) fn build_ambient_prompts(
    cfg: &AiConfig,
    lang: Language,
    trigger: &AiTrigger,
) -> (String, String, Mood) {
    let persona = persona_block(cfg, lang);
    let system = format!(
        "{persona}\n\
Reply ONLY in {lang_name}.\n\
Output STRICT valid JSON with NO markdown fences and NO extra text:\n\
{{\"mood\":\"<one of: {ALL_MOOD_LIST}>\",\"text\":\"<one short lively line, <=34 CJK chars or <=80 English chars>\"}}\n\
Do not wrap the response in explanations.",
        lang_name = lang_instruction(lang)
    );

    let (raw_user, default_mood) = match trigger {
        AiTrigger::Poke {
            streak,
            daily_pokes,
            hw_summary,
            media_playing,
            track,
        } => {
            let track_info = track.as_deref().unwrap_or("unknown");
            if *media_playing {
                let streak_note = if *streak >= 4 {
                    "The user is tapping repeatedly to the beat — tease them playfully like a rhythm game or DJ session and pick a lively mood."
                } else {
                    "React specifically to the music/video listening vibe (head-bobbing, headphones, chorus, track title if known) instead of coding or hardware stats."
                };
                (
                    format!(
                        "Event: The user just poked/clicked you while media/audio is playing.\n\
Poke streak: {streak}, today's total pokes: {daily_pokes}.\n\
Now playing track: {track_info}.\n\
React in character. {streak_note}"
                    ),
                    Mood::Music,
                )
            } else {
                let streak_note = if *streak >= 5 {
                    "Since the user is spam-poking, vary your tone playfully (tease their mouse clicks, bargain for fish treats, pretend to surrender or counter-attack, or act smug/sleepy) and pick an expressive mood rather than repeating `angry`."
                } else {
                    "Acknowledge hardware lightly if interesting, don't recite raw stats robotically."
                };
                (
                    format!(
                        "Event: The user just poked/clicked you.\n\
Poke streak: {streak}, today's total pokes: {daily_pokes}.\n\
Hardware status: {hw_summary}.\n\
Now playing track: none.\n\
React in character. {streak_note}"
                    ),
                    Mood::Wink,
                )
            }
        }
        AiTrigger::MediaChanged { track } => (
            format!(
                "Event: The user started playing or switched music/video to: \"{track}\".\n\
Give a short playful remark about the track title/artist/vibe."
            ),
            Mood::Music,
        ),
        AiTrigger::GpuHot { temp_c } => (
            format!(
                "Event: GPU temperature spiked to {temp_c}°C.\n\
Warn the user playfully to check load/cooling."
            ),
            Mood::Angry,
        ),
        AiTrigger::RamHigh { ram_pct } => (
            format!(
                "Event: System memory usage reached {ram_pct}%.\n\
Tease or warn the user about heavy apps / browser tabs."
            ),
            Mood::Sweat,
        ),
        AiTrigger::PomodoroDone { mins } => (
            format!(
                "Event: The user finished a {mins}-minute Pomodoro focus session.\n\
Congratulate them warmly and tell them to take a short break."
            ),
            Mood::Sparkle,
        ),
        AiTrigger::LateNight { hour, min } => (
            format!(
                "Event: Local time is {hour:02}:{min:02} late at night and the user is still awake at the computer.\n\
Gently nudge them to rest."
            ),
            Mood::Yawn,
        ),
        AiTrigger::ConnectionTest
        | AiTrigger::DiagnoseBubble { .. }
        | AiTrigger::DiagnoseFollowUp { .. } => (
            "Event: The user just clicked the API Connection Test button and your connection succeeded!\n\
Give a cheerful, short 1-sentence greeting confirming you are online and ready.".to_string(),
            Mood::Sparkle,
        ),
    };

    let (hour, min) = crate::core::config::local_hour_minute();
    let day_part = match hour {
        0..=5 => "late-night",
        6..=11 => "morning",
        12..=17 => "afternoon",
        _ => "evening",
    };
    let user = if matches!(trigger, AiTrigger::ConnectionTest) {
        raw_user
    } else {
        format!("[Time: {hour:02}:{min:02} ({day_part})]\n{raw_user}")
    };

    (system, user, default_mood)
}

pub fn build_ask_user_prompt(prompt: &str, context: Option<&str>) -> String {
    match context.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ctx) => format!("Question:\n{prompt}\n\nStdin / Context:\n{ctx}"),
        None => prompt.to_string(),
    }
}

pub fn build_diagnose_user_prompt(input: &DiagnoseInput<'_>) -> String {
    let cmd = if input.command.trim().is_empty() {
        "(none)"
    } else {
        input.command.trim()
    };
    let mut user = format!(
        "Failed command: {cmd}\nExit code: {}\nWorking directory: {}",
        input.exit_code, input.cwd
    );
    if let Some(err) = input
        .stderr_snippet
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        user.push_str("\n\nError / Log output:\n");
        user.push_str(err);
    }
    if let Some(note) = input.user_note.map(str::trim).filter(|s| !s.is_empty()) {
        user.push_str("\n\nUser note:\n");
        user.push_str(note);
    }
    user
}

pub(super) fn diagnose_system_prompt(cfg: &AiConfig, lang: Language) -> String {
    let persona = persona_block(cfg, lang);
    let sections = match lang {
        Language::ZhCn => "## 原因\n## 修复步骤\n## 验证",
        Language::ZhTw => "## 原因\n## 修復步驟\n## 驗證",
        Language::En => "## Root Cause\n## Fix Steps\n## Verify",
        Language::Ja => "## 原因\n## 修正手順\n## 確認",
    };
    format!(
        "{persona}\n\
You are also an expert Linux/Wayland/Windows/DevOps shell troubleshooter.\n\
Reply ONLY in {lang_name}.\n\
Output STRICT valid JSON with NO outer markdown fences and NO extra text:\n\
{{\"mood\":\"<one of: {ALL_MOOD_LIST}>\",\"bubble\":\"<one punchy summary <=42 CJK chars or <=90 English chars>\",\"detail\":\"<well-structured Markdown answer>\"}}\n\
Format `detail` cleanly using Markdown:\n\
- Use short section headings:\n{sections}\n\
- Use concise `- ` bullet points with **bold** key terms and inline `code`.\n\
- Put exact runnable shell commands inside fenced ```bash code blocks.\n\
- Avoid long walls of text or repetitive preamble.",
        lang_name = lang_instruction(lang)
    )
}
