use crate::core::mood::Mood;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedCmdContext {
    pub cmd: String,
    pub exit_code: i32,
    pub cwd: String,
    pub local_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IpcRequest {
    Quit,
    ResetPos,
    Mood(Mood),
    Say {
        text: String,
        mood: Mood,
        duration: u64,
        err_ctx: Option<FailedCmdContext>,
    },
    Stealth(Option<bool>),
    Pomodoro {
        action: String,
        mins: Option<u64>,
    },
    ReloadConfig,
    ClearAiMemory {
        scope: Option<String>,
    },
    SetScale(f32),
    SetLanguage(String),
    Status,
    Ping,
}

#[derive(Debug, Clone, Deserialize)]
struct RawIpcPayload {
    cmd: Option<String>,
    text: Option<String>,
    mood: Option<String>,
    duration: Option<i64>,
    enabled: Option<bool>,
    action: Option<String>,
    mins: Option<u64>,
    scale: Option<f32>,
    language: Option<String>,
    scope: Option<String>,
    err_cmd: Option<String>,
    err_code: Option<i32>,
    err_cwd: Option<String>,
    err_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatusResponse {
    pub running: bool,
    pub pid: u32,
    pub uptime_secs: u64,
    pub mood: String,
    pub stealth: bool,
    pub media_playing: bool,
    pub right: i32,
    pub bottom: i32,
    pub gpu_temp: Option<i32>,
    pub cpu_temp: Option<i32>,
    pub ram_pct: Option<u8>,
    pub dgpu_asleep: bool,
    #[serde(default)]
    pub scale: f32,
    #[serde(default)]
    pub normal_opacity: f32,
    #[serde(default)]
    pub stealth_opacity: f32,
    #[serde(default)]
    pub track_title: Option<String>,
    #[serde(default)]
    pub pomodoro_remaining_secs: Option<u64>,
    #[serde(default)]
    pub daily_pokes: u32,
    #[serde(default)]
    pub fullscreen_hidden: bool,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub ai_enabled: bool,
    #[serde(default)]
    pub ai_ready: bool,
}

impl IpcRequest {
    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("empty IPC payload".to_string());
        }
        let p: RawIpcPayload =
            serde_json::from_str(trimmed).map_err(|e| format!("invalid JSON: {e}"))?;

        if let Some(cmd) = p.cmd.as_deref() {
            match cmd {
                "quit" => return Ok(IpcRequest::Quit),
                "reset_pos" => return Ok(IpcRequest::ResetPos),
                "status" => return Ok(IpcRequest::Status),
                "ping" => return Ok(IpcRequest::Ping),
                "reload_config" => return Ok(IpcRequest::ReloadConfig),
                "clear_ai_memory" => {
                    let norm_scope = match p.scope.as_deref().map(str::trim) {
                        None | Some("") | Some("all") => None,
                        Some("chat") => Some("chat".to_string()),
                        Some("ambient") => Some("ambient".to_string()),
                        Some(other) => {
                            return Err(format!("unknown clear_ai_memory scope: {other}"));
                        }
                    };
                    return Ok(IpcRequest::ClearAiMemory { scope: norm_scope });
                }
                "set_scale" => {
                    let s = p.scale.ok_or_else(|| "missing scale".to_string())?;
                    if !s.is_finite() {
                        return Err("invalid non-finite scale".to_string());
                    }
                    return Ok(IpcRequest::SetScale(s));
                }
                "set_language" => {
                    let l = p.language.ok_or_else(|| "missing language".to_string())?;
                    return Ok(IpcRequest::SetLanguage(l));
                }
                "pomodoro" => {
                    let action = p.action.unwrap_or_else(|| "toggle".to_string());
                    if !matches!(action.as_str(), "start" | "stop" | "toggle" | "status") {
                        return Err(format!("unknown pomodoro action: {action}"));
                    }
                    return Ok(IpcRequest::Pomodoro {
                        action,
                        mins: p.mins,
                    });
                }
                "stealth" => return Ok(IpcRequest::Stealth(p.enabled)),
                "mood" => {
                    let raw = p
                        .mood
                        .as_deref()
                        .ok_or_else(|| "missing mood".to_string())?;
                    let mood = Mood::from_str(raw).map_err(|_| format!("unknown mood: {raw}"))?;
                    return Ok(IpcRequest::Mood(mood));
                }
                "say" => {
                    let text = p.text.unwrap_or_default().trim().to_string();
                    if text.is_empty() {
                        return Err("empty say text".to_string());
                    }
                    let mood = p
                        .mood
                        .as_deref()
                        .and_then(|s| Mood::from_str(s).ok())
                        .unwrap_or(Mood::Wink);
                    let duration = p.duration.unwrap_or(6).clamp(2, 60) as u64;
                    let err_ctx = p
                        .err_cmd
                        .map(|c| c.trim().to_string())
                        .filter(|c| !c.is_empty())
                        .map(|cmd| FailedCmdContext {
                            cmd,
                            exit_code: p.err_code.unwrap_or(1),
                            cwd: p
                                .err_cwd
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| ".".to_string()),
                            local_hint: p
                                .err_detail
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty()),
                        });
                    return Ok(IpcRequest::Say {
                        text,
                        mood,
                        duration,
                        err_ctx,
                    });
                }
                other => return Err(format!("unknown cmd: {other}")),
            }
        }

        if let Some(text) = p.text {
            let text = text.trim().to_string();
            if text.is_empty() {
                return Err("empty text".to_string());
            }
            let mood = p
                .mood
                .as_deref()
                .and_then(|s| Mood::from_str(s).ok())
                .unwrap_or(Mood::Wink);
            let duration = p.duration.unwrap_or(6).clamp(2, 60) as u64;
            let err_ctx = p
                .err_cmd
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .map(|cmd| FailedCmdContext {
                    cmd,
                    exit_code: p.err_code.unwrap_or(1),
                    cwd: p
                        .err_cwd
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| ".".to_string()),
                    local_hint: p
                        .err_detail
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                });
            return Ok(IpcRequest::Say {
                text,
                mood,
                duration,
                err_ctx,
            });
        }

        Err("missing cmd or text".to_string())
    }

    pub fn to_json(&self) -> String {
        match self {
            IpcRequest::Quit => r#"{"cmd":"quit"}"#.to_string(),
            IpcRequest::ResetPos => r#"{"cmd":"reset_pos"}"#.to_string(),
            IpcRequest::Status => r#"{"cmd":"status"}"#.to_string(),
            IpcRequest::Ping => r#"{"cmd":"ping"}"#.to_string(),
            IpcRequest::ReloadConfig => r#"{"cmd":"reload_config"}"#.to_string(),
            IpcRequest::ClearAiMemory { scope } => match scope {
                Some(sc) => serde_json::json!({"cmd": "clear_ai_memory", "scope": sc}).to_string(),
                None => r#"{"cmd":"clear_ai_memory"}"#.to_string(),
            },
            IpcRequest::SetScale(s) => {
                serde_json::json!({"cmd": "set_scale", "scale": s}).to_string()
            }
            IpcRequest::SetLanguage(l) => {
                serde_json::json!({"cmd": "set_language", "language": l}).to_string()
            }
            IpcRequest::Pomodoro { action, mins } => {
                serde_json::json!({"cmd": "pomodoro", "action": action, "mins": mins}).to_string()
            }
            IpcRequest::Stealth(enabled) => match enabled {
                Some(val) => format!(r#"{{"cmd":"stealth","enabled":{val}}}"#),
                None => r#"{"cmd":"stealth"}"#.to_string(),
            },
            IpcRequest::Mood(m) => {
                serde_json::json!({ "cmd": "mood", "mood": m.as_str() }).to_string()
            }
            IpcRequest::Say {
                text,
                mood,
                duration,
                err_ctx,
            } => {
                let mut val = serde_json::json!({
                    "text": text,
                    "mood": mood.as_str(),
                    "duration": duration,
                });
                if let (Some(ctx), Some(obj)) = (err_ctx, val.as_object_mut()) {
                    obj.insert(
                        "err_cmd".to_string(),
                        serde_json::Value::String(ctx.cmd.clone()),
                    );
                    obj.insert("err_code".to_string(), serde_json::json!(ctx.exit_code));
                    obj.insert(
                        "err_cwd".to_string(),
                        serde_json::Value::String(ctx.cwd.clone()),
                    );
                    if let Some(h) = &ctx.local_hint {
                        obj.insert(
                            "err_detail".to_string(),
                            serde_json::Value::String(h.clone()),
                        );
                    }
                }
                val.to_string()
            }
        }
    }

    pub fn expects_reply(&self) -> bool {
        matches!(
            self,
            IpcRequest::Status | IpcRequest::Ping | IpcRequest::Pomodoro { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_and_new_ipc_payloads() {
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"quit"}"#),
            Ok(IpcRequest::Quit)
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"reset_pos"}"#),
            Ok(IpcRequest::ResetPos)
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"music"}"#),
            Ok(IpcRequest::Mood(Mood::Music))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"think"}"#),
            Ok(IpcRequest::Mood(Mood::Think))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"shy"}"#),
            Ok(IpcRequest::Mood(Mood::Shy))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"cry"}"#),
            Ok(IpcRequest::Mood(Mood::Cry))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"yawn"}"#),
            Ok(IpcRequest::Mood(Mood::Yawn))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"love"}"#),
            Ok(IpcRequest::Mood(Mood::Love))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"mood","mood":"coffee"}"#),
            Ok(IpcRequest::Mood(Mood::Coffee))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"text":"喵！","mood":"sparkle","duration":5}"#),
            Ok(IpcRequest::Say {
                text: "喵！".to_string(),
                mood: Mood::Sparkle,
                duration: 5,
                err_ctx: None,
            })
        );
        let err_req = IpcRequest::Say {
            text: "cargo test failed".to_string(),
            mood: Mood::Cry,
            duration: 10,
            err_ctx: Some(FailedCmdContext {
                cmd: "cargo test".to_string(),
                exit_code: 101,
                cwd: "/tmp/proj".to_string(),
                local_hint: Some("red assertion".to_string()),
            }),
        };
        assert_eq!(IpcRequest::parse_json(&err_req.to_json()), Ok(err_req));
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"stealth"}"#),
            Ok(IpcRequest::Stealth(None))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"stealth","enabled":true}"#),
            Ok(IpcRequest::Stealth(Some(true)))
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"pomodoro","action":"start","mins":25}"#),
            Ok(IpcRequest::Pomodoro {
                action: "start".to_string(),
                mins: Some(25)
            })
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"reload_config"}"#),
            Ok(IpcRequest::ReloadConfig)
        );
        assert_eq!(
            IpcRequest::parse_json(r#"{"cmd":"status"}"#),
            Ok(IpcRequest::Status)
        );
        // Strict validation rejects unknown scope/action/mood
        assert!(IpcRequest::parse_json(r#"{"cmd":"clear_ai_memory","scope":"invalid"}"#).is_err());
        assert!(IpcRequest::parse_json(r#"{"cmd":"pomodoro","action":"boom"}"#).is_err());
        assert!(IpcRequest::parse_json(r#"{"cmd":"mood","mood":"nope"}"#).is_err());
        assert!(IpcRequest::parse_json(r#"{"cmd":"mood"}"#).is_err());
    }
}
