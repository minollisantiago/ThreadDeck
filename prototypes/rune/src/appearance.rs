//! Tokens copied from src/styles.css, not a separate native palette.
use rune::Color;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Dark, Light }
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette { #[default] Pink, Lavender, Blue, Green, Peach }
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dark { #[default] Original, Charcoal, Midnight, Graphite }
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Light { #[default] Original, Porcelain, Paper, Slate }
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter { Active, #[default] All, Working, Attention, Recent, Later }
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SceneChoice { #[default] MoonlitGrove, Wispwood }

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub mode: Mode, pub palette: Palette, pub dark: Dark, pub light: Light,
    pub filter: Filter, pub state_groups: bool, pub sidebar_hidden: bool,
    pub collapsed: HashSet<String>, pub diagnostics: bool, pub profile: String,
    // Missing in legacy Rust preferences means on, matching Electron's default.
    // Never read or modify Electron localStorage.
    pub vim: Option<bool>,
    pub sidebar_width: Option<f32>,
    pub scene: SceneChoice,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub ground: Color, pub surface: Color, pub row: Color, pub hover: Color,
    pub text: Color, pub muted: Color, pub subtle: Color, pub rule: Color,
    pub accent: Color, pub ink: Color, pub working: Color, pub warning: Color, pub danger: Color,
}
pub(crate) struct LightCards {
    pub edge: Color, pub neutral: Color, pub neutral_ink: Color, pub neutral_edge: Color,
    pub selection: Color, pub selection_ink: Color,
}
pub fn hex(value: &str) -> Color { rune::color::hex(value).expect("source design token") }
impl Palette {
    pub fn css(self) -> &'static str { match self { Self::Pink => "#f77c9d", Self::Lavender => "#b1a7f2", Self::Blue => "#88c1f2", Self::Green => "#8fd9af", Self::Peach => "#f2be7e" } }
    pub fn color(self) -> Color { hex(self.css()) }
}
pub fn mix(a: Color, b: Color, amount: f32) -> Color {
    // Rune stores linear channels; CSS color-mix(in srgb) mixes encoded channels.
    let channel = |a, b| rune::color::srgb_decode(rune::color::srgb_encode(a) * amount + rune::color::srgb_encode(b) * (1.0 - amount));
    Color { r: channel(a.r, b.r), g: channel(a.g, b.g), b: channel(a.b, b.b), a: a.a * amount + b.a * (1.0 - amount) }
}
impl Preferences {
    /// Shared lifted-card tokens from src/light-card-contrast.css.
    pub(crate) fn light_cards(&self) -> LightCards {
        let [edge, neutral, neutral_ink, neutral_edge] = match self.light {
            Light::Original => ["#c9c2d2", "#e6e1ed", "#51465e", "#a698b5"],
            Light::Porcelain => ["#bdc6d0", "#e1e6ec", "#354253", "#929eac"],
            Light::Paper => ["#c7bcaa", "#e9e0cf", "#514536", "#aa977b"],
            Light::Slate => ["#a4b7ca", "#dce6f1", "#30465e", "#8ba0b7"],
        }.map(hex);
        let [selection_ink, selection] = match self.palette {
            Palette::Pink => ["#92294f", "#f8dce7"], Palette::Lavender => ["#6235a0", "#e9dff8"],
            Palette::Blue => ["#075d89", "#dceef9"], Palette::Green => ["#21613c", "#dcf0e2"], Palette::Peach => ["#91401a", "#fae6d6"],
        }.map(hex);
        LightCards { edge, neutral, neutral_ink, neutral_edge, selection, selection_ink }
    }
    pub fn vim_enabled(&self) -> bool { self.vim != Some(false) }
    pub fn badge(&self, state: &str) -> (Color, Color) {
        let t = self.theme();
        if self.mode == Mode::Light {
            let (ink, fill) = match state {
                "working" => (hex("#166534"), hex("#d6f5e3")),
                "input" | "permission" => (hex("#854d0e"), hex("#ffebc5")),
                "error" => (hex("#9f1239"), hex("#ffe0e7")),
                "unread" => (hex(match self.palette { Palette::Pink => "#9d174d", Palette::Lavender => "#5b21b6", Palette::Blue => "#075985", Palette::Green => "#166534", Palette::Peach => "#9a3412" }), mix(t.accent, hex("#ffffff"), 0.36)),
                _ => (t.muted, hex(match self.light { Light::Original => "#e6e1ed", Light::Porcelain => "#e1e6ec", Light::Paper => "#e8e0d1", Light::Slate => "#dce6f1" })),
            };
            return (ink, fill);
        }
        match state {
            "working" => (t.working, mix(t.working, t.surface, 0.08)),
            "input" | "permission" => (t.warning, mix(t.warning, t.surface, 0.09)),
            "error" => (t.danger, mix(t.danger, t.surface, 0.08)),
            "unread" => (t.accent, mix(t.accent, t.surface, 0.12)),
            _ => (t.muted, t.row),
        }
    }
    pub fn theme(&self) -> Theme {
        let values = match self.mode {
            Mode::Dark => match self.dark {
                // src/dark-card-contrast.css lifts Original's shared rule to 15%.
                Dark::Original => ["#101014", "#17171e", "#24232b", "#2c2b35", "#eeeeef", "#a4a2b2", "#797786", "#ffffff26"],
                Dark::Charcoal => ["#131114", "#1e1a20", "#2a242e", "#352d39", "#f1ebf2", "#b6aaba", "#998c9f", "#ffffff19"],
                Dark::Midnight => ["#0b101b", "#121c2b", "#1c2a3d", "#26374f", "#ecf1fa", "#a8b7ca", "#8393aa", "#91acd224"],
                Dark::Graphite => ["#19191e", "#222229", "#2d2d36", "#373742", "#f4f4f6", "#c1becd", "#a39fad", "#ffffff28"],
            },
            Mode::Light => match self.light {
                Light::Original => ["#f4f3f6", "#ffffff", "#f0edf4", "#e9e5ee", "#25212e", "#625d70", "#797183", "#211b3012"],
                Light::Porcelain => ["#e8ebee", "#ffffff", "#edf0f3", "#e0e5ea", "#171c24", "#424d5c", "#596675", "#bdc6d0"],
                Light::Paper => ["#e9e3d7", "#fffdf7", "#f1ecdf", "#e7dfce", "#29261f", "#514b40", "#686052", "#c7bcaa"],
                Light::Slate => ["#d7e1ea", "#f8fbff", "#e5edf5", "#d8e4ef", "#142438", "#354b61", "#4f657a", "#a4b7ca"],
            },
        };
        let [ground, surface, row, hover, text, muted, subtle, rule] = values.map(hex);
        let light = self.mode == Mode::Light;
        let accent = self.palette.color();
        Theme { ground, surface, row, hover, text, muted, subtle, rule, accent,
            ink: if light { mix(accent, hex("#261c2a"), 0.4) } else { accent },
            working: hex(if light { "#237947" } else { "#8fd9af" }),
            warning: hex(if light { "#94601c" } else { "#f2be7e" }),
            danger: hex(if light { "#c52b3b" } else { "#ff8e98" }) }
    }
}
pub fn state_directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"))
        .join("ThreadDeckRunePrototype")
}
pub fn load(demo: bool) -> (Preferences, Option<String>) {
    if demo { return (Preferences::default(), None); }
    match std::fs::read(state_directory().join("preferences.json")) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(prefs) => (prefs, None), Err(e) => (Preferences::default(), Some(format!("Preferences unreadable; using defaults: {e}"))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Preferences::default(), None),
        Err(e) => (Preferences::default(), Some(format!("Preferences unavailable: {e}"))),
    }
}
pub fn save(prefs: &Preferences) -> Result<(), String> {
    let directory = state_directory();
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let temporary = directory.join(format!("preferences-{}.tmp", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?;
    std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, directory.join("preferences.json")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn invalid_enum_is_not_silently_accepted() { assert!(serde_json::from_str::<Preferences>(r#"{"palette":"unknown"}"#).is_err()); }
    #[test] fn pills_follow_source_light_contrast_tokens() {
        let p = Preferences { mode: Mode::Light, palette: Palette::Blue, ..Default::default() };
        assert_eq!(p.badge("working"), (hex("#166534"), hex("#d6f5e3")));
        assert_eq!(p.badge("unread").0, hex("#075985"));
        assert_eq!(p.badge("idle").1, hex("#e6e1ed"));
    }
    #[test] fn idle_pill_uses_row_not_a_muted_color_wash() {
        let p = Preferences::default();
        assert_eq!(p.badge("idle"), (p.theme().muted, p.theme().row));
    }
    #[test] fn modes_remember_independent_backgrounds() {
        let mut p = Preferences { dark: Dark::Midnight, light: Light::Paper, ..Default::default() };
        assert_eq!(p.theme().ground, hex("#0b101b"));
        p.mode = Mode::Light; assert_eq!(p.theme().ground, hex("#e9e3d7"));
        assert_ne!(p.theme().accent, p.theme().ink);
        p.mode = Mode::Dark; assert_eq!(p.theme().ground, hex("#0b101b"));
    }
}
