use crate::core::i18n::Language;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
#[cfg(unix)]
use std::time::{Duration, Instant};

pub const AVATAR_BASE_SIZE: i32 = 136;
pub const DEFAULT_MARGIN_RIGHT: i32 = 16;
pub const DEFAULT_MARGIN_BOTTOM: i32 = 12;
pub const LONG_PRESS_MS: u64 = 220;
pub const MANUAL_POSE_GRACE_SEC: u64 = 45;
pub const HW_ALERT_COOLDOWN_SEC: u64 = 600;
pub const LATE_NIGHT_COOLDOWN_SEC: u64 = 2700;
pub const FLOAT_AMP_NORMAL: f64 = 6.0;
pub const FLOAT_AMP_STEALTH: f64 = 4.0;
pub const FLOAT_PERIOD_NORMAL: f64 = 2.8;
pub const FLOAT_PERIOD_STEALTH: f64 = 4.5;
pub const FLOAT_PERIOD_MUSIC: f64 = 1.9;
pub const BUBBLE_FADE_IN_MS: u64 = 160;
pub const BUBBLE_FADE_OUT_MS: u64 = 220;
pub const DRAG_CANCEL_DIST_PX: f64 = 10.0;
pub const TILT_PAD_X: i32 = 12;

fn clamp_finite_2dp(val: f32, default: f32, min: f32, max: f32) -> f32 {
    let v = if val.is_finite() { val } else { default };
    (v.clamp(min, max) * 100.0).round() / 100.0
}

fn serialize_f32_2dp<S>(val: &f32, s: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let v = if val.is_finite() {
        ((*val as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };
    s.serialize_f64(v)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub language: String,
    pub active_pack: String,
    #[serde(serialize_with = "serialize_f32_2dp")]
    pub scale: f32,
    #[serde(serialize_with = "serialize_f32_2dp")]
    pub normal_opacity: f32,
    #[serde(serialize_with = "serialize_f32_2dp")]
    pub stealth_opacity: f32,
    pub idle_sleep_sec: u64,
    pub gpu_alert_temp: i32,
    pub ram_alert_pct: u8,
    pub pomodoro_mins: u64,
    pub auto_hide_fullscreen: bool,
    pub media_toast: bool,
    pub late_night_care: bool,
    pub animations: bool,
    pub hw_monitor: bool,
    pub hw_poll_sec: u64,
    pub hw_alert_cooldown_sec: u64,
    pub hw_gpu_alert: bool,
    pub hw_ram_alert: bool,
    pub custom_quips: Vec<String>,
    #[serde(default)]
    pub ai: AiConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProtocol {
    OpenAi,
    OpenAiResponses,
    Anthropic,
    Gemini,
    Ollama,
}

impl AiProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            AiProtocol::OpenAi => "openai",
            AiProtocol::OpenAiResponses => "openai-responses",
            AiProtocol::Anthropic => "anthropic",
            AiProtocol::Gemini => "gemini",
            AiProtocol::Ollama => "ollama",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            AiProtocol::OpenAi => "OpenAI",
            AiProtocol::OpenAiResponses => "Resp",
            AiProtocol::Anthropic => "Claude",
            AiProtocol::Gemini => "Gemini",
            AiProtocol::Ollama => "Ollama",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeySource {
    Config,
    Env(&'static str),
    LoopbackNoKey,
    Missing,
}

pub struct AiProviderPreset {
    pub id: &'static str,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub base_url: &'static str,
    pub api_format: &'static str,
    pub models: &'static [&'static str],
    pub env_vars: &'static [&'static str],
}

pub const AI_FORMAT_OPTIONS: &[&str] = &[
    "auto",
    "openai",
    "openai-responses",
    "anthropic",
    "gemini",
    "ollama",
];

pub const AI_MEMORY_TURN_PRESETS: &[usize] = &[0, 8, 16, 32, 64, 128, 256];
pub const AI_MEMORY_CONTEXT_PRESETS: &[usize] =
    &[12_000, 24_000, 48_000, 96_000, 192_000, 384_000, 512_000];
pub const AI_MEMORY_SUMMARY_PRESETS: &[usize] = &[800, 1_600, 3_200, 6_400, 12_000, 24_000, 32_000];
pub const AI_MEMORY_COMPACT_RATIO_PRESETS: &[u8] = &[60, 70, 80, 90, 100];

pub const AI_PROVIDERS: &[AiProviderPreset] = &[
    AiProviderPreset {
        id: "opencode-go",
        label_zh: "OpenCode Go",
        label_en: "OpenCode Go",
        base_url: "https://opencode.ai/inference/go/openai/v1",
        api_format: "auto",
        models: &[
            "deepseek-v4.1-flash",
            "glm-5.3-flash",
            "minimax-m3.1-flash",
            "kimi-k3.1-pro",
            "glm-5.4",
            "qwen3.8-flash",
            "claude-haiku-5-5",
            "gpt-6-luna",
        ],
        env_vars: &["OPENCODE_API_KEY"],
    },
    AiProviderPreset {
        id: "opencode-zen",
        label_zh: "OpenCode Zen",
        label_en: "OpenCode Zen",
        base_url: "https://opencode.ai/inference/openai/v1",
        api_format: "auto",
        models: &[
            "deepseek-v4.1-flash-free",
            "mimo-v2.6-flash-free",
            "hy4-flash-free",
            "deepseek-v4.1-flash",
            "claude-haiku-5-5",
            "gpt-6-luna",
            "gemini-3.8-flash",
        ],
        env_vars: &["OPENCODE_API_KEY"],
    },
    AiProviderPreset {
        id: "zhipu-coding",
        label_zh: "智谱 Coding",
        label_en: "Zhipu Code",
        base_url: "https://open.bigmodel.cn/api/coding/paas/v4",
        api_format: "openai",
        models: &["glm-5.3-flash", "glm-5.3", "glm-4-flash", "glm-4-plus"],
        env_vars: &["ZHIPU_API_KEY"],
    },
    AiProviderPreset {
        id: "dashscope-coding",
        label_zh: "百炼 Coding",
        label_en: "Qwen Code",
        base_url: "https://coding.dashscope.aliyuncs.com/v1",
        api_format: "openai",
        models: &["qwen3.8-flash", "qwen4-max", "qwen-plus", "qwen-coder-plus"],
        env_vars: &["DASHSCOPE_API_KEY"],
    },
    AiProviderPreset {
        id: "kimi-coding",
        label_zh: "Kimi Coding",
        label_en: "Kimi Code",
        base_url: "https://api.kimi.com/coding/v1",
        api_format: "openai",
        models: &["kimi-for-coding", "kimi-k2.7-code", "kimi-k3.1-pro"],
        env_vars: &["KIMI_API_KEY", "MOONSHOT_API_KEY"],
    },
    AiProviderPreset {
        id: "minimax",
        label_zh: "MiniMax",
        label_en: "MiniMax",
        base_url: "https://api.minimaxi.com/v1",
        api_format: "openai",
        models: &["minimax-m3.1-flash", "MiniMax-M2.5", "MiniMax-Text-01"],
        env_vars: &["MINIMAX_API_KEY"],
    },
    AiProviderPreset {
        id: "openai",
        label_zh: "OpenAI",
        label_en: "OpenAI",
        base_url: "https://api.openai.com/v1",
        api_format: "openai",
        models: &["gpt-4o-mini", "gpt-4.1-mini", "gpt-4o", "o4-mini"],
        env_vars: &["OPENAI_API_KEY"],
    },
    AiProviderPreset {
        id: "deepseek",
        label_zh: "DeepSeek",
        label_en: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        api_format: "openai",
        models: &["deepseek-chat", "deepseek-reasoner"],
        env_vars: &["DEEPSEEK_API_KEY"],
    },
    AiProviderPreset {
        id: "gemini",
        label_zh: "Gemini",
        label_en: "Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        api_format: "gemini",
        models: &["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"],
        env_vars: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
    },
    AiProviderPreset {
        id: "anthropic",
        label_zh: "Claude",
        label_en: "Claude",
        base_url: "https://api.anthropic.com/v1",
        api_format: "anthropic",
        models: &[
            "claude-haiku-4-5",
            "claude-sonnet-4-5",
            "claude-3-5-haiku-latest",
        ],
        env_vars: &["ANTHROPIC_API_KEY"],
    },
    AiProviderPreset {
        id: "openrouter",
        label_zh: "OpenRouter",
        label_en: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        api_format: "openai",
        models: &[
            "google/gemini-2.5-flash",
            "deepseek/deepseek-chat-v3-0324",
            "anthropic/claude-haiku-4.5",
            "openai/gpt-4o-mini",
        ],
        env_vars: &["OPENROUTER_API_KEY"],
    },
    AiProviderPreset {
        id: "github-models",
        label_zh: "GitHub Models",
        label_en: "GitHub Models",
        base_url: "https://models.github.ai/inference",
        api_format: "openai",
        models: &[
            "openai/gpt-4o-mini",
            "deepseek/DeepSeek-V3",
            "meta/Llama-3.3-70B-Instruct",
        ],
        env_vars: &["GITHUB_TOKEN"],
    },
    AiProviderPreset {
        id: "siliconflow",
        label_zh: "硅基流动",
        label_en: "SiliconFlow",
        base_url: "https://api.siliconflow.cn/v1",
        api_format: "openai",
        models: &[
            "Qwen/Qwen2.5-7B-Instruct",
            "deepseek-ai/DeepSeek-V3",
            "deepseek-ai/DeepSeek-R1",
        ],
        env_vars: &["SILICONFLOW_API_KEY"],
    },
    AiProviderPreset {
        id: "zhipu",
        label_zh: "智谱 GLM",
        label_en: "Zhipu GLM",
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        api_format: "openai",
        models: &["glm-4-flash", "glm-4-air", "glm-4-plus"],
        env_vars: &["ZHIPU_API_KEY"],
    },
    AiProviderPreset {
        id: "moonshot",
        label_zh: "Kimi",
        label_en: "Kimi",
        base_url: "https://api.moonshot.cn/v1",
        api_format: "openai",
        models: &["moonshot-v1-8k", "kimi-k2-0711-preview"],
        env_vars: &["MOONSHOT_API_KEY"],
    },
    AiProviderPreset {
        id: "dashscope",
        label_zh: "通义千问",
        label_en: "Qwen",
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        api_format: "openai",
        models: &["qwen-plus", "qwen-turbo", "qwen-max"],
        env_vars: &["DASHSCOPE_API_KEY"],
    },
    AiProviderPreset {
        id: "volcengine",
        label_zh: "火山方舟",
        label_en: "Volc Ark",
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
        api_format: "openai",
        models: &["doubao-1-5-pro-32k-250115", "deepseek-v3-250324"],
        env_vars: &["ARK_API_KEY"],
    },
    AiProviderPreset {
        id: "xai",
        label_zh: "xAI Grok",
        label_en: "xAI Grok",
        base_url: "https://api.x.ai/v1",
        api_format: "openai",
        models: &["grok-3-mini", "grok-3"],
        env_vars: &["XAI_API_KEY"],
    },
    AiProviderPreset {
        id: "groq",
        label_zh: "Groq",
        label_en: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        api_format: "openai",
        models: &[
            "llama-3.3-70b-versatile",
            "qwen-qwq-32b",
            "llama-3.1-8b-instant",
        ],
        env_vars: &["GROQ_API_KEY"],
    },
    AiProviderPreset {
        id: "ollama",
        label_zh: "Ollama 本地",
        label_en: "Ollama",
        base_url: "http://127.0.0.1:11434/v1",
        api_format: "openai",
        models: &["qwen2.5:7b", "deepseek-r1:8b", "llama3.2", "gemma3:4b"],
        env_vars: &[],
    },
    AiProviderPreset {
        id: "lmstudio",
        label_zh: "LM Studio",
        label_en: "LM Studio",
        base_url: "http://127.0.0.1:1234/v1",
        api_format: "openai",
        models: &["local-model"],
        env_vars: &[],
    },
    AiProviderPreset {
        id: "custom",
        label_zh: "自定义",
        label_en: "Custom",
        base_url: "",
        api_format: "auto",
        models: &[],
        env_vars: &[],
    },
];

pub fn normalize_provider_id(raw: &str) -> &'static str {
    let lower = raw.trim().to_ascii_lowercase();
    let canonical = match lower.as_str() {
        "opencode-go" | "opencode_go" | "opencode" => "opencode-go",
        "opencode-zen" | "opencode_zen" | "zen" => "opencode-zen",
        "zhipu-coding" | "zhipu_coding" | "glm-coding" | "glm-code" => "zhipu-coding",
        "dashscope-coding" | "dashscope_coding" | "bailian-coding" | "qwen-coding" => {
            "dashscope-coding"
        }
        "kimi-coding" | "kimi_coding" | "kimi-code" => "kimi-coding",
        "minimax" | "minimaxi" => "minimax",
        "openai" => "openai",
        "deepseek" => "deepseek",
        "gemini" | "google" => "gemini",
        "anthropic" | "claude" => "anthropic",
        "openrouter" => "openrouter",
        "github-models" | "github_models" | "github" => "github-models",
        "siliconflow" => "siliconflow",
        "zhipu" | "glm" => "zhipu",
        "moonshot" | "kimi" => "moonshot",
        "dashscope" | "qwen" | "aliyun" | "bailian" => "dashscope",
        "volcengine" | "volc" | "ark" | "doubao" => "volcengine",
        "xai" | "grok" => "xai",
        "groq" => "groq",
        "ollama" => "ollama",
        "lmstudio" | "lm-studio" => "lmstudio",
        _ => "custom",
    };
    canonical
}

pub fn normalize_api_format(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "openai" | "chat" | "chat-completions" => "openai",
        "openai-responses" | "responses" => "openai-responses",
        "anthropic" | "claude" | "messages" => "anthropic",
        "gemini" | "google" => "gemini",
        "ollama" => "ollama",
        _ => "auto",
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: String,
    pub api_format: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub persona: String,
    pub timeout_ms: u64,
    pub cooldown_sec: u64,
    #[serde(serialize_with = "serialize_f32_2dp")]
    pub poke_chance: f32,
    #[serde(default = "default_true")]
    pub persist_context: bool,
    pub memory_turns: usize,
    pub memory_unlimited: bool,
    pub memory_context_chars: usize,
    pub memory_summary_chars: usize,
    pub memory_compact_ratio: u8,
    pub memory_ttl_mins: u64,
    pub react_to_poke: bool,
    pub react_to_media: bool,
    pub react_to_alerts: bool,
    pub react_to_pomodoro: bool,
    pub react_to_late_night: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "openai".to_string(),
            api_format: "auto".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: String::new(),
            model: "gpt-4o-mini".to_string(),
            persona: String::new(),
            timeout_ms: 12_000,
            cooldown_sec: 45,
            poke_chance: 0.35,
            persist_context: true,
            memory_turns: 8,
            memory_unlimited: false,
            memory_context_chars: 48_000,
            memory_summary_chars: 1_600,
            memory_compact_ratio: 80,
            memory_ttl_mins: 120,
            react_to_poke: true,
            react_to_media: true,
            react_to_alerts: true,
            react_to_pomodoro: true,
            react_to_late_night: true,
        }
    }
}

impl AiConfig {
    pub fn clamp(&mut self) {
        self.provider = normalize_provider_id(&self.provider).to_string();
        self.api_format = normalize_api_format(&self.api_format).to_string();
        self.base_url = self.base_url.trim().trim_end_matches('/').to_string();
        self.model = self.model.trim().to_string();
        self.timeout_ms = self.timeout_ms.clamp(2_000, 60_000);
        self.cooldown_sec = self.cooldown_sec.clamp(10, 600);
        self.poke_chance = clamp_finite_2dp(self.poke_chance, 0.35, 0.0, 1.0);
        self.memory_turns = self.memory_turns.min(500);
        self.memory_context_chars = self.memory_context_chars.clamp(4_000, 512_000);
        self.memory_summary_chars = self.memory_summary_chars.clamp(400, 32_000);
        self.memory_compact_ratio = self.memory_compact_ratio.clamp(50, 100);
        self.memory_ttl_mins = self.memory_ttl_mins.min(10_080);
    }

    pub fn memory_enabled(&self) -> bool {
        self.memory_unlimited || self.memory_turns > 0
    }

    pub fn effective_memory_turns(&self) -> usize {
        if self.memory_unlimited {
            usize::MAX
        } else {
            self.memory_turns
        }
    }

    pub fn effective_context_limits(&self, scope: &str) -> (usize, usize, u8) {
        if scope == "ambient" {
            (
                (self.memory_context_chars / 4).max(2_400),
                (self.memory_summary_chars / 2).max(480),
                self.memory_compact_ratio,
            )
        } else {
            (
                self.memory_context_chars,
                self.memory_summary_chars,
                self.memory_compact_ratio,
            )
        }
    }

    pub fn set_memory_turns_preset(&mut self, turns: Option<usize>) {
        match turns {
            Some(n) => {
                self.memory_unlimited = false;
                self.memory_turns = n;
            }
            None => {
                self.memory_unlimited = true;
                if self.memory_turns == 0 {
                    self.memory_turns = 8;
                }
            }
        }
        self.clamp();
    }

    pub fn cycle_memory_turns(&mut self, forward: bool) {
        let total = AI_MEMORY_TURN_PRESETS.len() + 1; // last slot is unlimited
        if self.memory_unlimited {
            if forward {
                self.set_memory_turns_preset(Some(AI_MEMORY_TURN_PRESETS[0]));
            } else {
                self.set_memory_turns_preset(Some(*AI_MEMORY_TURN_PRESETS.last().unwrap()));
            }
            return;
        }
        let cur = self.memory_turns;
        if let Some(idx) = AI_MEMORY_TURN_PRESETS.iter().position(|&v| v == cur) {
            let ni = if forward {
                (idx + 1) % total
            } else {
                (idx + total - 1) % total
            };
            if ni == AI_MEMORY_TURN_PRESETS.len() {
                self.set_memory_turns_preset(None);
            } else {
                self.set_memory_turns_preset(Some(AI_MEMORY_TURN_PRESETS[ni]));
            }
        } else if forward {
            match AI_MEMORY_TURN_PRESETS.iter().copied().find(|&v| v > cur) {
                Some(v) => self.set_memory_turns_preset(Some(v)),
                None => self.set_memory_turns_preset(None),
            }
        } else {
            match AI_MEMORY_TURN_PRESETS
                .iter()
                .rev()
                .copied()
                .find(|&v| v < cur)
            {
                Some(v) => self.set_memory_turns_preset(Some(v)),
                None => self.set_memory_turns_preset(None),
            }
        }
    }

    pub fn is_opencode_endpoint(&self) -> bool {
        let lower = self.base_url.trim().to_ascii_lowercase();
        lower.contains("opencode.ai")
            || matches!(
                normalize_provider_id(&self.provider),
                "opencode-go" | "opencode-zen"
            )
    }

    pub fn is_opencode_go(&self) -> bool {
        let lower = self.base_url.trim().to_ascii_lowercase();
        lower.contains("opencode.ai/zen/go")
            || lower.contains("opencode.ai/inference/go")
            || normalize_provider_id(&self.provider) == "opencode-go"
    }

    pub fn opencode_model_protocol(model: &str, is_go: bool) -> AiProtocol {
        let mut m = model.trim().to_ascii_lowercase();
        if let Some(rest) = m.strip_prefix("opencode-go/") {
            m = rest.to_string();
        } else if let Some(rest) = m.strip_prefix("opencode/") {
            m = rest.to_string();
        }
        if m.starts_with("claude-")
            || m.starts_with("qwen3.5-")
            || m.starts_with("qwen3.6-")
            || m.starts_with("qwen3.7-")
            || m == "qwen3.8-flash"
            || m.starts_with("qwen4-")
        {
            return AiProtocol::Anthropic;
        }
        if is_go && (m == "minimax-m3" || m == "qwen3.8-max") {
            return AiProtocol::Anthropic;
        }
        if m.starts_with("gpt-")
            || m == "o1"
            || m.starts_with("o1-")
            || m == "o3"
            || m.starts_with("o3-")
            || m.starts_with("o4-")
            || m.starts_with("grok-4")
            || m.starts_with("subq-")
            || m.starts_with("muse-")
        {
            return AiProtocol::OpenAiResponses;
        }
        if m.starts_with("gemini-") {
            return AiProtocol::Gemini;
        }
        AiProtocol::OpenAi
    }

    pub fn preset(&self) -> &'static AiProviderPreset {
        let id = normalize_provider_id(&self.provider);
        AI_PROVIDERS
            .iter()
            .find(|p| p.id == id)
            .unwrap_or(&AI_PROVIDERS[AI_PROVIDERS.len() - 1])
    }

    pub fn provider_label(&self, lang: Language) -> &'static str {
        let p = self.preset();
        match lang {
            Language::ZhCn | Language::ZhTw => p.label_zh,
            Language::En | Language::Ja => p.label_en,
        }
    }

    pub fn format_badge(&self) -> String {
        if self.api_format == "auto" {
            format!("Auto·{}", self.resolved_protocol().short_label())
        } else {
            self.resolved_protocol().short_label().to_string()
        }
    }

    pub fn apply_provider_preset(&mut self, id: &str) {
        let prev = normalize_provider_id(&self.provider);
        let norm = normalize_provider_id(id);
        let preset = AI_PROVIDERS
            .iter()
            .find(|p| p.id == norm)
            .unwrap_or(&AI_PROVIDERS[AI_PROVIDERS.len() - 1]);
        if prev != preset.id {
            self.api_key.clear();
        }
        self.provider = preset.id.to_string();
        if preset.id == "custom" {
            self.api_format = "auto".to_string();
        } else {
            self.base_url = preset.base_url.to_string();
            self.api_format = preset.api_format.to_string();
            if !preset.models.is_empty() && !preset.models.contains(&self.model.as_str()) {
                self.model = preset.models[0].to_string();
            }
        }
        self.clamp();
    }

    pub fn cycle_provider(&mut self, forward: bool) {
        let norm = normalize_provider_id(&self.provider);
        let cur = AI_PROVIDERS.iter().position(|p| p.id == norm).unwrap_or(0);
        let len = AI_PROVIDERS.len();
        let next = if forward {
            (cur + 1) % len
        } else {
            (cur + len - 1) % len
        };
        self.apply_provider_preset(AI_PROVIDERS[next].id);
    }

    pub fn cycle_api_format(&mut self, forward: bool) {
        let norm = normalize_api_format(&self.api_format);
        let cur = AI_FORMAT_OPTIONS
            .iter()
            .position(|&f| f == norm)
            .unwrap_or(0);
        let len = AI_FORMAT_OPTIONS.len();
        let next = if forward {
            (cur + 1) % len
        } else {
            (cur + len - 1) % len
        };
        self.api_format = AI_FORMAT_OPTIONS[next].to_string();
        self.clamp();
    }

    pub fn selectable_models(&self) -> Vec<String> {
        let base: &[&str] = if self.preset().models.is_empty() {
            &[
                "deepseek-v4.1-flash",
                "deepseek-chat",
                "gpt-4o-mini",
                "gemini-2.5-flash",
                "claude-haiku-4-5",
                "qwen-plus",
            ]
        } else {
            self.preset().models
        };
        let mut list: Vec<String> = base.iter().map(|s| (*s).to_string()).collect();
        let cur = self.model.trim();
        if !cur.is_empty() && !list.iter().any(|m| m == cur) {
            list.insert(0, cur.to_string());
        }
        list
    }

    pub fn set_model(&mut self, model: impl Into<String>) {
        let m = model.into();
        if self.is_opencode_endpoint()
            && self.api_format != "auto"
            && Self::opencode_model_protocol(&m, self.is_opencode_go()) != self.resolved_protocol()
        {
            self.api_format = "auto".to_string();
        }
        self.model = m;
        self.clamp();
    }

    pub fn cycle_model(&mut self, forward: bool) -> bool {
        let models = self.preset().models;
        if models.len() <= 1 {
            return false;
        }
        let cur = models
            .iter()
            .position(|&m| m == self.model.trim())
            .unwrap_or(0);
        let len = models.len();
        let next = if forward {
            (cur + 1) % len
        } else {
            (cur + len - 1) % len
        };
        self.set_model(models[next]);
        true
    }

    pub fn resolved_protocol(&self) -> AiProtocol {
        match normalize_api_format(&self.api_format) {
            "openai" => return AiProtocol::OpenAi,
            "openai-responses" => return AiProtocol::OpenAiResponses,
            "anthropic" => return AiProtocol::Anthropic,
            "gemini" => return AiProtocol::Gemini,
            "ollama" => return AiProtocol::Ollama,
            _ => {}
        }

        let lower_full = self.base_url.trim().to_ascii_lowercase();
        let lower = lower_full
            .split('?')
            .next()
            .unwrap_or(&lower_full)
            .trim_end_matches('/');
        if self.is_opencode_endpoint() {
            if lower.ends_with("/responses") {
                return AiProtocol::OpenAiResponses;
            }
            if lower.ends_with("/messages") {
                return AiProtocol::Anthropic;
            }
            if lower.contains(":generatecontent") {
                return AiProtocol::Gemini;
            }
            if lower.contains("chat/completions") {
                return AiProtocol::OpenAi;
            }
            return Self::opencode_model_protocol(&self.model, self.is_opencode_go());
        }
        if lower.ends_with("/responses") {
            return AiProtocol::OpenAiResponses;
        }
        if lower.ends_with("/api/chat") {
            return AiProtocol::Ollama;
        }
        if lower.contains("/openai") || lower.contains("chat/completions") {
            return AiProtocol::OpenAi;
        }
        if lower.contains("anthropic.com")
            || lower.contains("/anthropic")
            || lower.ends_with("/messages")
        {
            return AiProtocol::Anthropic;
        }
        if lower.contains("generativelanguage.googleapis.com") || lower.contains(":generatecontent")
        {
            return AiProtocol::Gemini;
        }
        if lower.contains(":11434") && !lower.contains("/v1") {
            return AiProtocol::Ollama;
        }
        match normalize_provider_id(&self.provider) {
            "anthropic" => AiProtocol::Anthropic,
            "gemini" => AiProtocol::Gemini,
            _ => AiProtocol::OpenAi,
        }
    }

    pub fn is_loopback_endpoint(&self) -> bool {
        extract_url_host(&self.base_url).is_some_and(|h| {
            let h = h.trim_end_matches('.');
            if h == "localhost" {
                return true;
            }
            if let Ok(ip) = h.parse::<std::net::Ipv4Addr>() {
                return ip.is_loopback() || ip.is_unspecified();
            }
            if let Some(inner) = h.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                if let Ok(ip) = inner.parse::<std::net::Ipv6Addr>() {
                    return ip.is_loopback()
                        || ip.is_unspecified()
                        || ip
                            .to_ipv4_mapped()
                            .is_some_and(|v4| v4.is_loopback() || v4.is_unspecified());
                }
            }
            false
        })
    }

    pub fn is_remote_plaintext_http(&self) -> bool {
        self.base_url
            .trim()
            .to_ascii_lowercase()
            .starts_with("http://")
            && !self.is_loopback_endpoint()
    }

    pub fn resolved_api_key_with_source(&self) -> (Option<String>, ApiKeySource) {
        if let Ok(v) = std::env::var("HAKIMI_AI_API_KEY") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return (
                    Some(trimmed.to_string()),
                    ApiKeySource::Env("HAKIMI_AI_API_KEY"),
                );
            }
        }
        let cfg_key = self.api_key.trim();
        if !cfg_key.is_empty() {
            return (Some(cfg_key.to_string()), ApiKeySource::Config);
        }
        for &env_var in self.preset().env_vars {
            if let Ok(v) = std::env::var(env_var) {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    return (Some(trimmed.to_string()), ApiKeySource::Env(env_var));
                }
            }
        }
        let prov = normalize_provider_id(&self.provider);
        if prov == "openai"
            && matches!(
                self.resolved_protocol(),
                AiProtocol::OpenAi | AiProtocol::OpenAiResponses
            )
        {
            if let Ok(v) = std::env::var("OPENAI_API_KEY") {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    return (
                        Some(trimmed.to_string()),
                        ApiKeySource::Env("OPENAI_API_KEY"),
                    );
                }
            }
        }
        if self.is_loopback_endpoint() {
            (None, ApiKeySource::LoopbackNoKey)
        } else {
            (None, ApiKeySource::Missing)
        }
    }

    pub fn resolved_api_key(&self) -> Option<String> {
        self.resolved_api_key_with_source().0
    }

    pub fn masked_key_preview(key: &str) -> String {
        let trimmed = key.trim();
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() >= 10 {
            let head: String = chars[..4].iter().collect();
            let tail: String = chars[chars.len() - 2..].iter().collect();
            format!("{head}***{tail}")
        } else {
            "***".to_string()
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.base_url.trim().is_empty()
            && !self.model.trim().is_empty()
            && (self.resolved_api_key().is_some() || self.is_loopback_endpoint())
    }

    pub fn is_ambient_ready(&self) -> bool {
        self.enabled && self.is_configured()
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            active_pack: crate::core::packs::DEFAULT_PACK_ID.to_string(),
            scale: 1.0,
            normal_opacity: 1.0,
            stealth_opacity: 0.36,
            idle_sleep_sec: 180,
            gpu_alert_temp: 80,
            ram_alert_pct: 90,
            pomodoro_mins: 25,
            auto_hide_fullscreen: true,
            media_toast: true,
            late_night_care: true,
            animations: true,
            hw_monitor: true,
            hw_poll_sec: 20,
            hw_alert_cooldown_sec: HW_ALERT_COOLDOWN_SEC,
            hw_gpu_alert: true,
            hw_ram_alert: true,
            custom_quips: Vec::new(),
            ai: AiConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn clamp(&mut self) {
        self.language = Language::normalize_config_spec(&self.language);
        let pack_trimmed = self.active_pack.trim().to_ascii_lowercase();
        if pack_trimmed.is_empty() || crate::core::packs::validate_pack_id(&pack_trimmed).is_err() {
            self.active_pack = crate::core::packs::DEFAULT_PACK_ID.to_string();
        } else {
            self.active_pack = pack_trimmed;
        }
        self.scale = clamp_finite_2dp(self.scale, 1.0, 0.6, 1.8);
        self.normal_opacity = clamp_finite_2dp(self.normal_opacity, 1.0, 0.40, 1.0);
        self.stealth_opacity = clamp_finite_2dp(self.stealth_opacity, 0.36, 0.15, 0.70);
        self.idle_sleep_sec = self.idle_sleep_sec.clamp(30, 3600);
        self.gpu_alert_temp = self.gpu_alert_temp.clamp(55, 105);
        self.ram_alert_pct = self.ram_alert_pct.clamp(50, 99);
        self.hw_poll_sec = self.hw_poll_sec.clamp(5, 120);
        self.hw_alert_cooldown_sec = self.hw_alert_cooldown_sec.clamp(60, 3600);
        self.pomodoro_mins = self.pomodoro_mins.clamp(1, 120);
        self.ai.clamp();
    }

    pub fn redacted_clone(&self) -> Self {
        let mut copy = self.clone();
        if !copy.ai.api_key.trim().is_empty() {
            copy.ai.api_key = "***".to_string();
        }
        copy.ai.base_url = redact_url_secrets(&copy.ai.base_url);
        copy
    }

    pub fn avatar_size(&self) -> i32 {
        ((AVATAR_BASE_SIZE as f32) * self.scale)
            .round()
            .clamp(72.0, 260.0) as i32
    }

    pub fn resolved_language(&self) -> Language {
        Language::resolve(&self.language)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPos {
    pub right: i32,
    pub bottom: i32,
}

impl Default for SavedPos {
    fn default() -> Self {
        Self {
            right: DEFAULT_MARGIN_RIGHT,
            bottom: DEFAULT_MARGIN_BOTTOM,
        }
    }
}

static CONFIG_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();
static STATE_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

fn set_dir_override(cell: &OnceLock<PathBuf>, path: PathBuf) -> Result<(), PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(path);
    }
    if let Some(existing) = cell.get() {
        return if existing == &path { Ok(()) } else { Err(path) };
    }
    cell.set(path)
}

/// Inject an explicit configuration directory (e.g. Android `Context.filesDir`).
pub fn init_config_dir(path: PathBuf) -> Result<(), PathBuf> {
    set_dir_override(&CONFIG_DIR_OVERRIDE, path)
}

/// Inject an explicit state/data directory (defaults to injected `config_dir` when set).
pub fn init_state_dir(path: PathBuf) -> Result<(), PathBuf> {
    set_dir_override(&STATE_DIR_OVERRIDE, path)
}

#[cfg(any(all(unix, not(target_os = "android")), test))]
fn resolve_state_dir_with(
    injected: Option<&PathBuf>,
    xdg_state_home: Option<&str>,
    home: Option<&str>,
    fallback: PathBuf,
) -> PathBuf {
    if let Some(dir) = injected {
        return dir.clone();
    }
    if let Some(xdg) = xdg_state_home {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg);
        }
    }
    if let Some(home) = home {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local").join("state");
        }
    }
    fallback
}

#[cfg(any(all(unix, not(target_os = "android")), test))]
fn resolve_config_dir_with(
    injected: Option<&PathBuf>,
    xdg_config_home: Option<&str>,
    home: Option<&str>,
    fallback: PathBuf,
) -> PathBuf {
    if let Some(dir) = injected {
        return dir.clone();
    }
    if let Some(xdg) = xdg_config_home {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("hakimi-pet");
        }
    }
    if let Some(home) = home {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".config").join("hakimi-pet");
        }
    }
    fallback
}

pub fn state_dir() -> PathBuf {
    if let Some(dir) = STATE_DIR_OVERRIDE
        .get()
        .or_else(|| CONFIG_DIR_OVERRIDE.get())
    {
        return dir.clone();
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("hakimi-pet");
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("hakimi-pet");
        }
        std::env::temp_dir().join("hakimi-pet")
    }

    #[cfg(target_os = "android")]
    {
        std::env::temp_dir().join("hakimi-pet")
    }

    #[cfg(all(unix, not(target_os = "android")))]
    {
        let xdg = std::env::var("XDG_STATE_HOME").ok();
        let home = std::env::var("HOME").ok();
        resolve_state_dir_with(None, xdg.as_deref(), home.as_deref(), std::env::temp_dir())
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        std::env::temp_dir().join("hakimi-pet")
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(dir) = CONFIG_DIR_OVERRIDE.get() {
        return dir.clone();
    }

    #[cfg(target_os = "windows")]
    {
        state_dir()
    }

    #[cfg(target_os = "android")]
    {
        std::env::temp_dir().join("hakimi-pet")
    }

    #[cfg(all(unix, not(target_os = "android")))]
    {
        let xdg = std::env::var("XDG_CONFIG_HOME").ok();
        let home = std::env::var("HOME").ok();
        resolve_config_dir_with(
            None,
            xdg.as_deref(),
            home.as_deref(),
            std::env::temp_dir().join("hakimi-pet"),
        )
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        std::env::temp_dir().join("hakimi-pet")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

static CONFIG_PARSE_FAILED: AtomicBool = AtomicBool::new(false);

pub fn format_insecure_http_key_warning(cfg: &AiConfig) -> Option<String> {
    if cfg.is_remote_plaintext_http() && cfg.resolved_api_key().is_some() {
        Some(format!(
            "[hakimi-pet] warning: sending API key over plaintext http:// endpoint ({})",
            redact_url_secrets(cfg.base_url.trim())
        ))
    } else {
        None
    }
}

pub fn warn_once_if_insecure_http_key(cfg: &AiConfig) {
    let Some(msg) = format_insecure_http_key_warning(cfg) else {
        return;
    };
    static WARNED: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let set = WARNED.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    let key = redact_url_secrets(cfg.base_url.trim());
    let should_warn = set.lock().unwrap_or_else(|e| e.into_inner()).insert(key);
    if should_warn {
        eprintln!("{msg}");
    }
}

pub fn is_config_write_protected() -> bool {
    CONFIG_PARSE_FAILED.load(Ordering::Acquire)
}

#[cfg(test)]
pub fn clear_config_write_protection() {
    CONFIG_PARSE_FAILED.store(false, Ordering::Release);
}

fn config_io_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct ConfigLockGuard {
    _in_proc: std::sync::MutexGuard<'static, ()>,
    #[cfg(unix)]
    file: Option<fs::File>,
    #[cfg(target_os = "windows")]
    mutex: windows_sys::Win32::Foundation::HANDLE,
    #[cfg(target_os = "windows")]
    owned: bool,
}

#[cfg(unix)]
impl Drop for ConfigLockGuard {
    fn drop(&mut self) {
        if let Some(f) = &self.file {
            use std::os::fd::AsRawFd;
            unsafe {
                libc::flock(f.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ConfigLockGuard {
    fn drop(&mut self) {
        if !self.mutex.is_null() {
            unsafe {
                if self.owned {
                    windows_sys::Win32::System::Threading::ReleaseMutex(self.mutex);
                }
                windows_sys::Win32::Foundation::CloseHandle(self.mutex);
            }
        }
    }
}

fn acquire_config_lock() -> ConfigLockGuard {
    let in_proc = config_io_lock().lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(unix)]
    let file = {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        let lock_path = dir.join(".config.lock");
        let f_opt = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&lock_path)
            .ok();
        f_opt.and_then(|f| {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
                if rc == 0 {
                    return Some(f);
                }
                if Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    #[cfg(target_os = "windows")]
    let (mutex, owned) = {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
        let name: Vec<u16> = OsStr::new(r"Local\HakimiPetConfig")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let h = unsafe {
            windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr())
        };
        let owned = if !h.is_null() {
            let rc =
                unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(h, 3_000) };
            rc == WAIT_OBJECT_0 || rc == WAIT_ABANDONED
        } else {
            false
        };
        (h, owned)
    };
    ConfigLockGuard {
        _in_proc: in_proc,
        #[cfg(unix)]
        file,
        #[cfg(target_os = "windows")]
        mutex,
        #[cfg(target_os = "windows")]
        owned,
    }
}

fn write_atomic_private(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path
        .parent()
        .ok_or_else(|| format!("invalid path: {}", path.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let tmp_path = dir.join(format!(
        ".{stem}.{}.{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = opts
        .open(&tmp_path)
        .map_err(|e| format!("failed to open temp file {}: {e}", tmp_path.display()))?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to write {}: {e}", tmp_path.display()));
    }
    drop(file);
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("failed to rename to {}: {e}", path.display()));
    }
    Ok(())
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        CONFIG_PARSE_FAILED.store(false, Ordering::Release);
        return AppConfig::default();
    };
    let mut cfg: AppConfig = match toml::from_str(&raw) {
        Ok(parsed) => {
            CONFIG_PARSE_FAILED.store(false, Ordering::Release);
            parsed
        }
        Err(err) => {
            CONFIG_PARSE_FAILED.store(true, Ordering::Release);
            let backup = path.with_extension("toml.bak");
            let _ = write_atomic_private(&backup, raw.as_bytes());
            eprintln!(
                "[hakimi-pet] warning: failed to parse {}: {err} (backed up to {} [0600 on Unix], using defaults in read-only mode; fix config.toml or run `hakimi-pet config reset`)",
                path.display(),
                backup.display()
            );
            AppConfig::default()
        }
    };
    cfg.clamp();
    cfg
}

pub fn validate_api_key(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("API key cannot be empty".to_string());
    }
    if trimmed
        .chars()
        .any(|c| !c.is_ascii() || c.is_ascii_control() || c.is_ascii_whitespace())
    {
        return Err(
            "API key contains invalid characters (whitespace, control chars, or non-ASCII)"
                .to_string(),
        );
    }
    Ok(trimmed.to_string())
}

pub fn redact_secrets_in_text(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for &sec in secrets {
        let s = sec.trim();
        if s.len() >= 4 {
            out = out.replace(s, "***");
        }
    }
    if out.contains("://") {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find("http://").or_else(|| rest.find("https://")) {
            let start = match (rest.find("http://"), rest.find("https://")) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                _ => pos,
            };
            rebuilt.push_str(&rest[..start]);
            let after_scheme = &rest[start..];
            let end = after_scheme
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | ',')
                })
                .unwrap_or(after_scheme.len());
            let url = &after_scheme[..end];
            rebuilt.push_str(&redact_url_secrets(url));
            rest = &after_scheme[end..];
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    out
}

pub fn extract_url_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = if lower.starts_with("http://") {
        &trimmed[7..]
    } else if lower.starts_with("https://") {
        &trimmed[8..]
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if let Some(ipv6_rest) = authority.strip_prefix('[') {
        let end = ipv6_rest.find(']')?;
        let after = &ipv6_rest[end + 1..];
        if !after.is_empty() && !after.starts_with(':') {
            return None;
        }
        &authority[..end + 2]
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

fn is_sensitive_param_key(k: &str) -> bool {
    let kl = k.to_ascii_lowercase();
    matches!(
        kl.as_str(),
        "key"
            | "api_key"
            | "apikey"
            | "token"
            | "access_token"
            | "auth"
            | "secret"
            | "sig"
            | "signature"
            | "password"
            | "passwd"
            | "pwd"
            | "client_secret"
            | "x-api-key"
            | "x-goog-api-key"
    )
}

pub fn redact_url_secrets(raw: &str) -> String {
    let mut changed = false;

    // 1. Redact userinfo in scheme://userinfo@host...
    let after_userinfo = if let Some(scheme_end) = raw.find("://") {
        let auth_start = scheme_end + 3;
        let rest = &raw[auth_start..];
        let auth_len = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..auth_len];
        if let Some(at_pos) = authority.rfind('@') {
            changed = true;
            format!("{}***@{}", &raw[..auth_start], &rest[at_pos + 1..])
        } else {
            raw.to_string()
        }
    } else {
        raw.to_string()
    };

    let (no_frag, frag) = match after_userinfo.split_once('#') {
        Some((b, f)) => {
            let fl = f.to_ascii_lowercase();
            if f.contains('=')
                || fl.contains("token")
                || fl.contains("key")
                || fl.contains("secret")
                || fl.contains("auth")
                || fl.contains("sig")
                || fl.contains("pass")
            {
                changed = true;
                (b, Some("***"))
            } else {
                (b, Some(f))
            }
        }
        None => (after_userinfo.as_str(), None),
    };

    let (before_query, query_opt) = match no_frag.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (no_frag, None),
    };

    let redacted_query = query_opt.map(|query_part| {
        query_part
            .split('&')
            .map(|pair| {
                if let Some((k, v)) = pair.split_once('=') {
                    if !v.is_empty() && is_sensitive_param_key(k) {
                        changed = true;
                        return format!("{k}=***");
                    }
                }
                pair.to_string()
            })
            .collect::<Vec<_>>()
            .join("&")
    });

    if !changed {
        return raw.to_string();
    }

    let mut out = before_query.to_string();
    if let Some(q) = redacted_query {
        out.push('?');
        out.push_str(&q);
    }
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

pub fn url_matches_domain(raw: &str, domain: &str) -> bool {
    let Some(host) = extract_url_host(raw) else {
        return false;
    };
    let target = domain.to_ascii_lowercase();
    host == target
        || (host.len() > target.len()
            && host.ends_with(&target)
            && host.as_bytes()[host.len() - target.len() - 1] == b'.')
}

fn save_config_inner(cfg: &AppConfig, force: bool) -> Result<(), String> {
    if !force && is_config_write_protected() {
        return Err(
            "config.toml failed to parse; refusing to overwrite with defaults (fix config.toml or run `hakimi-pet config reset`)"
                .to_string(),
        );
    }
    let mut clamped = cfg.clone();
    clamped.clamp();
    let _lock = acquire_config_lock();
    let path = config_path();
    let toml_str =
        toml::to_string_pretty(&clamped).map_err(|e| format!("failed to serialize config: {e}"))?;
    write_atomic_private(&path, toml_str.as_bytes())?;
    if force {
        CONFIG_PARSE_FAILED.store(false, Ordering::Release);
    }
    Ok(())
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_config_inner(cfg, false)
}

pub fn save_config_force(cfg: &AppConfig) -> Result<(), String> {
    save_config_inner(cfg, true)
}

pub fn pos_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("pos.json")
    }
    #[cfg(not(target_os = "windows"))]
    {
        state_dir().join("hakimi-pet-pos.json")
    }
}

pub fn roast_off_path() -> PathBuf {
    state_dir().join("hakimi-roast.off")
}

pub fn ai_memory_path_for_pack(pack_id: &str, scope: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    let filename = format!("ai-{scope}.json");
    #[cfg(not(target_os = "windows"))]
    let filename = format!("hakimi-ai-{scope}.json");

    let norm = pack_id.trim();
    if norm.is_empty()
        || norm == crate::core::packs::DEFAULT_PACK_ID
        || crate::core::packs::validate_pack_id(norm).is_err()
    {
        state_dir().join(filename)
    } else {
        state_dir().join("memories").join(norm).join(filename)
    }
}

pub fn ai_memory_path(scope: &str) -> PathBuf {
    ai_memory_path_for_pack(&crate::core::packs::active_pack_id(), scope)
}

pub fn ai_diagnose_hint_seen_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("ai-diagnose-hint.seen")
    }
    #[cfg(not(target_os = "windows"))]
    {
        state_dir().join("hakimi-ai-diagnose-hint.seen")
    }
}

#[cfg(unix)]
fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn runtime_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        config_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            let path = PathBuf::from(dir);
            if !path.as_os_str().is_empty() && path.is_dir() {
                return path;
            }
        }
        let uid = current_uid();
        let fallback = std::env::temp_dir().join(format!("hakimi-pet-{uid}"));
        let _ = fs::DirBuilder::new().mode(0o700).create(&fallback);
        if let Ok(meta) = fs::symlink_metadata(&fallback) {
            if !meta.file_type().is_symlink() && meta.is_dir() && meta.uid() == uid {
                let _ = fs::set_permissions(&fallback, fs::Permissions::from_mode(0o700));
                return fallback;
            }
        }
        state_dir()
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn pid_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("hakimi_pet.pid")
    }
    #[cfg(unix)]
    {
        runtime_dir().join(format!("hakimi_pet_{}.pid", current_uid()))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        state_dir().join("hakimi_pet.pid")
    }
}

pub fn sock_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let user = std::env::var("USERNAME")
            .unwrap_or_else(|_| "user".to_string())
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(32)
            .collect::<String>()
            .to_ascii_lowercase();
        let suffix = if user.is_empty() { "user" } else { &user };
        PathBuf::from(format!(r"\\.\pipe\hakimi_pet_{suffix}"))
    }
    #[cfg(unix)]
    {
        runtime_dir().join(format!("hakimi_pet_{}.sock", current_uid()))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        state_dir().join("hakimi_pet.sock")
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn log_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("hakimi-pet.log")
    }
    #[cfg(unix)]
    {
        runtime_dir().join(format!("hakimi_pet_{}.log", current_uid()))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        state_dir().join("hakimi-pet.log")
    }
}

pub fn load_saved_pos() -> SavedPos {
    let path = pos_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return SavedPos::default();
    };
    serde_json::from_str::<SavedPos>(&raw).unwrap_or_default()
}

pub fn save_pos(right: i32, bottom: i32) {
    let dir = state_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = pos_path();
    let tmp_path = dir.join(format!(
        ".hakimi-pet-pos.{}.{:08x}.tmp",
        std::process::id(),
        fastrand::u32(..)
    ));
    let data = SavedPos { right, bottom };
    let Ok(json) = serde_json::to_string(&data) else {
        return;
    };
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    if let Ok(mut file) = opts.open(&tmp_path) {
        if file.write_all(json.as_bytes()).is_ok() && file.sync_all().is_ok() {
            let _ = fs::rename(&tmp_path, &path);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

pub fn is_roast_disabled() -> bool {
    roast_off_path().exists()
}

pub fn is_ai_diagnose_hint_seen() -> bool {
    ai_diagnose_hint_seen_path().exists()
}

pub fn mark_ai_diagnose_hint_seen() {
    let path = ai_diagnose_hint_seen_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::File::create(&path);
}

pub fn toggle_roast_disabled() -> bool {
    let path = roast_off_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
        false
    } else {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::File::create(&path);
        true
    }
}

pub fn local_hour_minute() -> (u32, u32) {
    #[cfg(unix)]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&now, &mut tm).is_null() {
            return (
                tm.tm_hour.clamp(0, 23) as u32,
                tm.tm_min.clamp(0, 59) as u32,
            );
        }
        (12, 0)
    }

    #[cfg(target_os = "windows")]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        (st.wHour as u32, st.wMinute as u32)
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        (12, 0)
    }
}

pub fn local_date_key() -> u32 {
    #[cfg(unix)]
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&now, &mut tm).is_null() {
            let y = (tm.tm_year + 1900).max(0) as u32;
            let m = (tm.tm_mon + 1).clamp(1, 12) as u32;
            let d = tm.tm_mday.clamp(1, 31) as u32;
            return y * 10_000 + m * 100 + d;
        }
        0
    }

    #[cfg(target_os = "windows")]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        (st.wYear as u32) * 10_000 + (st.wMonth as u32) * 100 + (st.wDay as u32)
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_toml_roundtrip_and_clamp() {
        let mut cfg = AppConfig {
            language: "ja_JP".to_string(),
            active_pack: "hakimi".to_string(),
            scale: 9.0,
            normal_opacity: 0.1,
            stealth_opacity: 0.99,
            idle_sleep_sec: 5,
            gpu_alert_temp: 150,
            ram_alert_pct: 10,
            pomodoro_mins: 0,
            auto_hide_fullscreen: false,
            media_toast: false,
            late_night_care: true,
            animations: true,
            hw_monitor: true,
            hw_poll_sec: 1,
            hw_alert_cooldown_sec: 99999,
            hw_gpu_alert: true,
            hw_ram_alert: false,
            custom_quips: vec!["测试自定义台词，喵~".to_string()],
            ai: AiConfig {
                enabled: true,
                base_url: " http://127.0.0.1:11434/v1/ ".to_string(),
                api_key: String::new(),
                model: " qwen2.5:7b ".to_string(),
                persona: "傲娇猫娘".to_string(),
                timeout_ms: 100,
                cooldown_sec: 1,
                poke_chance: 2.5,
                ..AiConfig::default()
            },
        };
        cfg.clamp();
        assert_eq!(cfg.language, "ja");
        assert!((cfg.scale - 1.8).abs() < 0.001);
        assert!((cfg.normal_opacity - 0.40).abs() < 0.001);
        assert!((cfg.stealth_opacity - 0.70).abs() < 0.001);
        assert_eq!(cfg.idle_sleep_sec, 30);
        assert_eq!(cfg.gpu_alert_temp, 105);
        assert_eq!(cfg.ram_alert_pct, 50);
        assert_eq!(cfg.pomodoro_mins, 1);
        assert_eq!(cfg.ai.base_url, "http://127.0.0.1:11434/v1");
        assert_eq!(cfg.ai.model, "qwen2.5:7b");
        assert_eq!(cfg.ai.timeout_ms, 2_000);
        assert_eq!(cfg.ai.cooldown_sec, 10);
        assert!((cfg.ai.poke_chance - 1.0).abs() < 0.001);
        assert!(cfg.ai.is_loopback_endpoint());
        assert!(cfg.ai.is_configured());
        assert!(cfg.ai.is_ambient_ready());

        let mut keyed = cfg.clone();
        keyed.ai.api_key = "sk-secret-123".to_string();
        let redacted = keyed.redacted_clone();
        assert_eq!(redacted.ai.api_key, "***");

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn ai_loopback_detection_handles_local_hosts() {
        let mut ai = AiConfig::default();
        assert!(!ai.is_loopback_endpoint());

        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234/v1",
            "http://[::1]:8080/v1",
            "https://LOCALHOST:8443/v1",
        ] {
            ai.base_url = url.to_string();
            assert!(ai.is_loopback_endpoint(), "expected loopback for {url}");
        }

        ai.base_url = "https://api.deepseek.com/v1".to_string();
        assert!(!ai.is_loopback_endpoint());
    }

    #[test]
    fn ai_presets_protocols_and_masking_work() {
        assert_eq!(AI_PROVIDERS.len(), 22);
        let mut ai = AiConfig::default();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);

        ai.apply_provider_preset("opencode-go");
        assert_eq!(ai.provider, "opencode-go");
        assert_eq!(ai.base_url, "https://opencode.ai/inference/go/openai/v1");
        assert_eq!(ai.api_format, "auto");
        assert_eq!(ai.model, "deepseek-v4.1-flash");
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);

        ai.model = "claude-haiku-5-5".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.model = "qwen3.8-flash".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.model = "qwen3.8-max".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.model = "minimax-m3".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.model = "gpt-6-luna".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAiResponses);
        ai.model = "gemini-4-argon".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Gemini);
        ai.model = "opencode-go/claude-haiku-5-5".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.model = "opencode-go/deepseek-v4.1-flash".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);

        // set_model auto-syncs api_format back to "auto" on OpenCode when protocol differs
        ai.api_format = "openai".to_string();
        ai.set_model("claude-haiku-5-5");
        assert_eq!(ai.api_format, "auto");
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.api_format = "openai".to_string();
        ai.set_model("gpt-6-luna");
        assert_eq!(ai.api_format, "auto");
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAiResponses);
        ai.api_format = "openai".to_string();
        ai.model = "qwen3.8-flash".to_string();
        assert!(ai.cycle_model(true));
        assert_eq!(ai.model, "claude-haiku-5-5");
        assert_eq!(ai.api_format, "auto");
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);

        ai.apply_provider_preset("opencode-zen");
        assert_eq!(ai.provider, "opencode-zen");
        assert_eq!(ai.base_url, "https://opencode.ai/inference/openai/v1");
        assert_eq!(ai.api_format, "auto");
        ai.model = "minimax-m3".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);
        ai.model = "qwen3.8-max".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);
        ai.model = "gemini-3.8-flash".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Gemini);

        ai.memory_turns = 999;
        ai.memory_context_chars = 999_999;
        ai.memory_summary_chars = 99_999;
        ai.memory_compact_ratio = 10;
        ai.memory_ttl_mins = 99_999;
        ai.clamp();
        assert_eq!(ai.memory_turns, 500);
        assert_eq!(ai.memory_context_chars, 512_000);
        assert_eq!(ai.memory_summary_chars, 32_000);
        assert_eq!(ai.memory_compact_ratio, 50);
        assert_eq!(ai.memory_ttl_mins, 10_080);
        ai.set_memory_turns_preset(Some(256));
        ai.cycle_memory_turns(true);
        assert!(ai.memory_unlimited);
        assert_eq!(ai.effective_memory_turns(), usize::MAX);
        ai.cycle_memory_turns(true);
        assert!(!ai.memory_unlimited);
        assert_eq!(ai.memory_turns, 0);
        ai.cycle_memory_turns(false);
        assert!(ai.memory_unlimited);
        ai.set_memory_turns_preset(Some(5));
        ai.cycle_memory_turns(true);
        assert_eq!(ai.memory_turns, 8);
        ai.cycle_memory_turns(false);
        assert_eq!(ai.memory_turns, 0);

        ai.api_key = "sk-old-secret".to_string();
        ai.apply_provider_preset("zhipu-coding");
        assert_eq!(ai.provider, "zhipu-coding");
        assert!(ai.api_key.is_empty());
        assert_eq!(ai.base_url, "https://open.bigmodel.cn/api/coding/paas/v4");

        // Re-applying same provider preserves api_key
        ai.api_key = "sk-zhipu-keep".to_string();
        ai.apply_provider_preset("zhipu-coding");
        assert_eq!(ai.api_key, "sk-zhipu-keep");

        // NaN floats fall back to safe defaults and serialize cleanly without f32 noise
        let mut nan_cfg = AppConfig {
            scale: f32::NAN,
            normal_opacity: f32::INFINITY,
            stealth_opacity: 0.38,
            ..AppConfig::default()
        };
        nan_cfg.ai.poke_chance = f32::NAN;
        nan_cfg.clamp();
        assert_eq!(nan_cfg.scale, 1.0);
        assert_eq!(nan_cfg.normal_opacity, 1.0);
        assert_eq!(nan_cfg.ai.poke_chance, 0.35);
        let toml_out = toml::to_string_pretty(&nan_cfg).unwrap();
        assert!(toml_out.contains("stealth_opacity = 0.38\n"));

        ai.apply_provider_preset("gemini");
        assert_eq!(ai.provider, "gemini");
        assert_eq!(ai.api_format, "gemini");
        assert_eq!(ai.resolved_protocol(), AiProtocol::Gemini);
        assert!(ai.cycle_model(true));
        assert_eq!(ai.model, "gemini-2.5-pro");

        ai.apply_provider_preset("claude");
        assert_eq!(ai.provider, "anthropic");
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);

        // Auto inference tests across all 5 protocols including coding Anthropic proxies
        ai.provider = "custom".to_string();
        ai.api_format = "auto".to_string();
        ai.base_url = "https://example.com/v1/responses".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAiResponses);
        ai.base_url = "https://generativelanguage.googleapis.com/v1beta/openai".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);
        ai.base_url = "https://generativelanguage.googleapis.com/v1beta".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Gemini);
        ai.base_url = "https://open.bigmodel.cn/api/anthropic".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.base_url = "https://api.anthropic.com/v1".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Anthropic);
        ai.base_url = "http://127.0.0.1:11434".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::Ollama);
        ai.base_url = "http://127.0.0.1:11434/v1".to_string();
        assert_eq!(ai.resolved_protocol(), AiProtocol::OpenAi);

        ai.model = "my-custom-model".to_string();
        assert_eq!(ai.selectable_models()[0], "my-custom-model");

        ai.cycle_api_format(true);
        assert_eq!(ai.api_format, "openai");
        ai.cycle_provider(true);
        assert_eq!(ai.provider, "opencode-go");

        assert_eq!(AiConfig::masked_key_preview("sk-1234567890ab"), "sk-1***ab");
        assert_eq!(AiConfig::masked_key_preview("short"), "***");
    }

    #[test]
    fn api_key_validation_redaction_and_loopback_ipv6_work() {
        assert!(validate_api_key("sk-valid-key_123").is_ok());
        assert!(validate_api_key("bad\r\nInjected: 1").is_err());
        assert!(validate_api_key("has space").is_err());
        assert!(validate_api_key("   ").is_err());

        let r1 = redact_url_secrets(
            "https://user:s3cret@api.example.com/v1?api_key=abc&auth=xyz&sig=999#access_token=tok",
        );
        assert!(!r1.contains("s3cret"));
        assert!(!r1.contains("abc"));
        assert!(!r1.contains("xyz"));
        assert!(!r1.contains("999"));
        assert!(!r1.contains("tok"));
        assert!(r1.contains("***@api.example.com"));

        let r2 = redact_secrets_in_text(
            "failed calling https://u:p@example.com?token=secret123 with key sk-abcdef1234",
            &["sk-abcdef1234"],
        );
        assert!(!r2.contains("sk-abcdef1234"));
        assert!(!r2.contains("secret123"));
        assert!(!r2.contains("u:p@"));

        let mut ai = AiConfig {
            base_url: "http://[0::1]:11434".to_string(),
            ..Default::default()
        };
        assert!(ai.is_loopback_endpoint());
        assert!(!ai.is_remote_plaintext_http());
        ai.base_url = "http://[::ffff:127.0.0.1]:8080".to_string();
        assert!(ai.is_loopback_endpoint());
        assert!(!ai.is_remote_plaintext_http());
        ai.base_url = "http://api.example.com/v1".to_string();
        assert!(!ai.is_loopback_endpoint());
        assert!(ai.is_remote_plaintext_http());
    }

    #[test]
    fn config_write_protection_blocks_save_until_cleared() {
        struct ResetGuard;
        impl Drop for ResetGuard {
            fn drop(&mut self) {
                clear_config_write_protection();
            }
        }
        let _guard = ResetGuard;
        CONFIG_PARSE_FAILED.store(true, Ordering::Release);
        assert!(is_config_write_protected());
        assert!(save_config(&AppConfig::default()).is_err());
        clear_config_write_protection();
        assert!(!is_config_write_protected());
    }

    #[test]
    fn insecure_http_key_warning_redacts_secrets_and_skips_loopback() {
        let mut ai = AiConfig {
            base_url: "http://user:pw@api.example.com/v1?api_key=sk-secret123#token=frag"
                .to_string(),
            api_key: "sk-configured".to_string(),
            ..Default::default()
        };
        let warn = format_insecure_http_key_warning(&ai).expect("expected warning");
        assert!(!warn.contains("pw"));
        assert!(!warn.contains("sk-secret123"));
        assert!(!warn.contains("frag"));
        assert!(!warn.contains("sk-configured"));
        assert!(warn.contains("***@api.example.com"));

        ai.base_url = "https://api.example.com/v1".to_string();
        assert!(format_insecure_http_key_warning(&ai).is_none());
        ai.base_url = "http://127.0.0.1:11434/v1".to_string();
        assert!(format_insecure_http_key_warning(&ai).is_none());
        ai.base_url = "http://localhost:11434/v1".to_string();
        assert!(format_insecure_http_key_warning(&ai).is_none());
        ai.base_url = "http://[::1]:11434/v1".to_string();
        assert!(format_insecure_http_key_warning(&ai).is_none());
    }

    #[test]
    fn dir_override_rejects_empty_is_idempotent_and_rejects_conflict() {
        let cell: OnceLock<PathBuf> = OnceLock::new();
        assert!(set_dir_override(&cell, PathBuf::new()).is_err());

        let first = PathBuf::from("/data/user/0/hakimi/files");
        assert!(set_dir_override(&cell, first.clone()).is_ok());
        assert!(set_dir_override(&cell, first.clone()).is_ok());

        let other = PathBuf::from("/data/user/0/other/files");
        assert_eq!(set_dir_override(&cell, other.clone()), Err(other));
        assert_eq!(cell.get(), Some(&first));
    }

    #[test]
    fn resolve_dirs_respects_priority_order() {
        let injected = PathBuf::from("/injected");
        let fallback = PathBuf::from("/fallback");

        assert_eq!(
            resolve_config_dir_with(
                Some(&injected),
                Some("/xdg"),
                Some("/home/u"),
                fallback.clone()
            ),
            injected
        );
        assert_eq!(
            resolve_config_dir_with(None, Some("/xdg"), Some("/home/u"), fallback.clone()),
            PathBuf::from("/xdg/hakimi-pet")
        );
        assert_eq!(
            resolve_config_dir_with(None, Some("   "), Some("/home/u"), fallback.clone()),
            PathBuf::from("/home/u/.config/hakimi-pet")
        );
        assert_eq!(
            resolve_config_dir_with(None, None, None, fallback.clone()),
            fallback
        );

        assert_eq!(
            resolve_state_dir_with(
                Some(&injected),
                Some("/xdg-state"),
                Some("/home/u"),
                fallback.clone()
            ),
            injected
        );
        assert_eq!(
            resolve_state_dir_with(None, Some("/xdg-state"), Some("/home/u"), fallback.clone()),
            PathBuf::from("/xdg-state")
        );
        assert_eq!(
            resolve_state_dir_with(None, None, Some("/home/u"), fallback.clone()),
            PathBuf::from("/home/u/.local/state")
        );
        assert_eq!(
            resolve_state_dir_with(None, Some(""), Some(""), fallback.clone()),
            fallback
        );
    }
}
