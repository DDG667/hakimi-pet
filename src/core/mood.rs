use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Wink,
    Stare,
    Angry,
    Sweat,
    Sparkle,
    Sleepy,
    Peace,
    Shock,
    Paw,
    Drag,
    Laugh,
    Music,
    Think,
    Shy,
    Cry,
    Yawn,
    Love,
    Coffee,
    #[serde(rename = "thinking_drag")]
    ThinkingDrag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BubbleStyle {
    Normal,
    Roast,
    Angry,
}

pub const ALL_MOODS: [Mood; 19] = [
    Mood::Wink,
    Mood::Stare,
    Mood::Angry,
    Mood::Sweat,
    Mood::Sparkle,
    Mood::Sleepy,
    Mood::Peace,
    Mood::Shock,
    Mood::Paw,
    Mood::Drag,
    Mood::Laugh,
    Mood::Music,
    Mood::Think,
    Mood::Shy,
    Mood::Cry,
    Mood::Yawn,
    Mood::Love,
    Mood::Coffee,
    Mood::ThinkingDrag,
];

pub const AWAKE_IDLE_MOODS: [Mood; 10] = [
    Mood::Wink,
    Mood::Paw,
    Mood::Peace,
    Mood::Think,
    Mood::Sparkle,
    Mood::Stare,
    Mood::Shy,
    Mood::Love,
    Mood::Coffee,
    Mood::Yawn,
];

impl Mood {
    pub const fn as_str(self) -> &'static str {
        match self {
            Mood::Wink => "wink",
            Mood::Stare => "stare",
            Mood::Angry => "angry",
            Mood::Sweat => "sweat",
            Mood::Sparkle => "sparkle",
            Mood::Sleepy => "sleepy",
            Mood::Peace => "peace",
            Mood::Shock => "shock",
            Mood::Paw => "paw",
            Mood::Drag => "drag",
            Mood::Laugh => "laugh",
            Mood::Music => "music",
            Mood::Think => "think",
            Mood::Shy => "shy",
            Mood::Cry => "cry",
            Mood::Yawn => "yawn",
            Mood::Love => "love",
            Mood::Coffee => "coffee",
            Mood::ThinkingDrag => "thinking_drag",
        }
    }

    pub const fn bubble_style(self) -> BubbleStyle {
        match self {
            Mood::Angry => BubbleStyle::Angry,
            Mood::Stare | Mood::Sweat | Mood::Shock | Mood::Laugh => BubbleStyle::Roast,
            _ => BubbleStyle::Normal,
        }
    }
}

impl fmt::Display for Mood {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Mood {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "wink" => Ok(Mood::Wink),
            "stare" => Ok(Mood::Stare),
            "angry" => Ok(Mood::Angry),
            "sweat" => Ok(Mood::Sweat),
            "sparkle" => Ok(Mood::Sparkle),
            "sleepy" => Ok(Mood::Sleepy),
            "peace" => Ok(Mood::Peace),
            "shock" => Ok(Mood::Shock),
            "paw" => Ok(Mood::Paw),
            "drag" => Ok(Mood::Drag),
            "laugh" => Ok(Mood::Laugh),
            "music" => Ok(Mood::Music),
            "think" => Ok(Mood::Think),
            "shy" => Ok(Mood::Shy),
            "cry" => Ok(Mood::Cry),
            "yawn" => Ok(Mood::Yawn),
            "love" => Ok(Mood::Love),
            "coffee" => Ok(Mood::Coffee),
            "thinking_drag" | "think_drag" => Ok(Mood::ThinkingDrag),
            other => Err(format!("unknown mood: {other}")),
        }
    }
}
