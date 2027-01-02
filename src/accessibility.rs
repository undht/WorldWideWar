//! Headless accessibility preferences, UI scale levels, and deterministic
//! keyboard cycling helpers (zero graphics dependencies).
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiScale {
    #[default]
    Normal,
    Large,
    ExtraLarge,
}

impl UiScale {
    pub fn factor(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Large => 1.15,
            Self::ExtraLarge => 1.30,
        }
    }

    pub fn percent(self) -> u16 {
        match self {
            Self::Normal => 100,
            Self::Large => 115,
            Self::ExtraLarge => 130,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Large,
            Self::Large => Self::ExtraLarge,
            Self::ExtraLarge => Self::Normal,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Normal => Self::ExtraLarge,
            Self::Large => Self::Normal,
            Self::ExtraLarge => Self::Large,
        }
    }

    pub fn from_cli(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "100" | "1.0" | "normal" => Some(Self::Normal),
            "115" | "1.15" | "large" => Some(Self::Large),
            "130" | "1.3" | "1.30" | "xlarge" | "xl" | "extra-large" => Some(Self::ExtraLarge),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessibilityPrefs {
    pub scale: UiScale,
    pub high_contrast: bool,
    pub non_color_cues: bool,
    pub keyboard_hints: bool,
}

impl Default for AccessibilityPrefs {
    fn default() -> Self {
        Self {
            scale: UiScale::Normal,
            high_contrast: false,
            non_color_cues: false,
            keyboard_hints: true,
        }
    }
}

impl AccessibilityPrefs {
    pub fn load_from(path: &Path) -> Option<Self> {
        let raw = fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }
}

/// Deterministically cycle forward or backward across sorted, deduplicated IDs.
pub fn cycle_sorted<T: Copy + Ord>(items: &[T], current: T, forward: bool) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    let mut sorted = items.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let Some(idx) = sorted.iter().position(|&x| x == current) else {
        return sorted.first().copied();
    };
    let len = sorted.len();
    let next = if forward {
        (idx + 1) % len
    } else {
        (idx + len - 1) % len
    };
    Some(sorted[next])
}
