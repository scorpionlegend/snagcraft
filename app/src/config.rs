use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One saved capture preset with an optional hotkey (e.g. "ctrl+shift+1").
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetConfig {
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub hotkey: String,
}

/// One saved quick-style preset.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StyleConfig {
    pub name: String,
    pub color: [u8; 3],
    pub width: f32,
    pub font_size: f32,
    #[serde(default)]
    pub font_family: String,
    #[serde(default)]
    pub fill: bool,
}

/// Which AI provider to use (API keys live in the OS keychain, never here).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiConfig {
    /// "ollama" | "openai" | "anthropic" | "gemini" | "openrouter" | "custom"
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    /// Base URL override for "custom" (empty = provider default).
    #[serde(default)]
    pub endpoint: String,
}

fn default_provider() -> String {
    "ollama".into()
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            model: String::new(),
            endpoint: String::new(),
        }
    }
}

/// Persistent app settings (capture presets + shortcuts).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub presets: Vec<PresetConfig>,
    /// Hotkey that starts a region capture, e.g. "ctrl+shift+c".
    #[serde(default = "default_capture_hotkey")]
    pub capture_hotkey: String,
    #[serde(default)]
    pub styles: Vec<StyleConfig>,
    #[serde(default)]
    pub ai: AiConfig,
    /// UI theme: "dark" | "light" | "system".
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    /// Canvas background: "dark" (default), "light", or "checker".
    #[serde(default = "default_theme")]
    pub canvas_theme: String,
    /// What to do when a screenshot from a system tool lands on the clipboard:
    /// "ask" (show a prompt), "open" (always open it), or "ignore".
    #[serde(default = "default_clip_screenshot_action")]
    pub clip_screenshot_action: String,
}

fn default_theme_mode() -> String {
    "dark".into()
}

fn default_theme() -> String {
    "dark".into()
}

fn default_capture_hotkey() -> String {
    "ctrl+shift+c".into()
}

fn default_clip_screenshot_action() -> String {
    "ask".into()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            presets: Vec::new(),
            capture_hotkey: default_capture_hotkey(),
            styles: Vec::new(),
            ai: AiConfig::default(),
            theme_mode: default_theme_mode(),
            canvas_theme: default_theme(),
            clip_screenshot_action: default_clip_screenshot_action(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("SnagCraft")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".snagcraft")
    } else {
        std::env::temp_dir().join("SnagCraft")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load() -> Config {
    std::fs::read(config_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(config: &Config) {
    let dir = config_dir();
    if std::fs::create_dir_all(&dir).is_ok()
        && let Ok(text) = serde_json::to_string_pretty(config)
    {
        let _ = std::fs::write(config_path(), text);
    }
}

/// Parse "ctrl+shift+k" style text into (command, shift, alt, key).
pub fn parse_hotkey(text: &str) -> Option<(bool, bool, bool, egui::Key)> {
    let mut command = false;
    let mut shift = false;
    let mut alt = false;
    let mut key: Option<egui::Key> = None;
    for part in text.split('+') {
        let part = part.trim().to_ascii_lowercase();
        match part.as_str() {
            "" => return None,
            "ctrl" | "control" | "cmd" | "command" | "super" | "meta" => command = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            "space" => key = Some(egui::Key::Space),
            "tab" => key = Some(egui::Key::Tab),
            "enter" | "return" => key = Some(egui::Key::Enter),
            "escape" | "esc" => key = Some(egui::Key::Escape),
            "delete" | "del" => key = Some(egui::Key::Delete),
            "backspace" => key = Some(egui::Key::Backspace),
            _ => {
                if part.len() == 1 {
                    let c = part.chars().next().unwrap();
                    key = Some(match c {
                        'a' => egui::Key::A,
                        'b' => egui::Key::B,
                        'c' => egui::Key::C,
                        'd' => egui::Key::D,
                        'e' => egui::Key::E,
                        'f' => egui::Key::F,
                        'g' => egui::Key::G,
                        'h' => egui::Key::H,
                        'i' => egui::Key::I,
                        'j' => egui::Key::J,
                        'k' => egui::Key::K,
                        'l' => egui::Key::L,
                        'm' => egui::Key::M,
                        'n' => egui::Key::N,
                        'o' => egui::Key::O,
                        'p' => egui::Key::P,
                        'q' => egui::Key::Q,
                        'r' => egui::Key::R,
                        's' => egui::Key::S,
                        't' => egui::Key::T,
                        'u' => egui::Key::U,
                        'v' => egui::Key::V,
                        'w' => egui::Key::W,
                        'x' => egui::Key::X,
                        'y' => egui::Key::Y,
                        'z' => egui::Key::Z,
                        '0' => egui::Key::Num0,
                        '1' => egui::Key::Num1,
                        '2' => egui::Key::Num2,
                        '3' => egui::Key::Num3,
                        '4' => egui::Key::Num4,
                        '5' => egui::Key::Num5,
                        '6' => egui::Key::Num6,
                        '7' => egui::Key::Num7,
                        '8' => egui::Key::Num8,
                        '9' => egui::Key::Num9,
                        _ => return None,
                    });
                } else if part.starts_with('f') {
                    key = Some(match part.as_str() {
                        "f1" => egui::Key::F1,
                        "f2" => egui::Key::F2,
                        "f3" => egui::Key::F3,
                        "f4" => egui::Key::F4,
                        "f5" => egui::Key::F5,
                        "f6" => egui::Key::F6,
                        "f7" => egui::Key::F7,
                        "f8" => egui::Key::F8,
                        "f9" => egui::Key::F9,
                        "f10" => egui::Key::F10,
                        "f11" => egui::Key::F11,
                        "f12" => egui::Key::F12,
                        _ => return None,
                    });
                } else {
                    return None;
                }
            }
        }
    }
    key.map(|k| (command, shift, alt, k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_screenshot_action_defaults_to_ask() {
        let config: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(config.clip_screenshot_action, "ask");
        assert_eq!(Config::default().clip_screenshot_action, "ask");
    }

    #[test]
    fn parses_hotkeys() {
        let (c, s, a, k) = parse_hotkey("ctrl+shift+c").unwrap();
        assert!(c && s && !a && k == egui::Key::C);
        let (c, s, a, k) = parse_hotkey("alt+f5").unwrap();
        assert!(!c && !s && a && k == egui::Key::F5);
        assert!(parse_hotkey("nonsensekey").is_none());
        assert!(parse_hotkey("").is_none());
    }
}
