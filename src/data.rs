use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};

use crate::models::{AmbienceSettings, AudioFxSettings, EqSettings};

#[derive(Clone, Copy)]
pub struct ThemePreset {
    pub name: &'static str,
    pub bg: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub mode: &'static str,
    pub accent_auto: bool,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset { name: "Obsidian Studio", bg: "#090a0d", surface: "#12141a", accent: "#e11d48", text: "#f4f4f5", muted: "#9ca3af", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Adaptive Artwork", bg: "#090a0e", surface: "#13151d", accent: "#e11d48", text: "#f4f4f5", muted: "#9ca3af", mode: "adaptive", accent_auto: true },
    ThemePreset { name: "Pure OLED", bg: "#000000", surface: "#0c0d10", accent: "#f43f5e", text: "#fafafa", muted: "#8e8e93", mode: "oled", accent_auto: false },
    ThemePreset { name: "Zinc Matte", bg: "#0c0d10", surface: "#16181e", accent: "#f43f5e", text: "#f4f4f5", muted: "#a1a1aa", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Midnight Indigo", bg: "#090f1d", surface: "#111a2e", accent: "#3b82f6", text: "#f1f5f9", muted: "#94a3b8", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Tokyo Night", bg: "#0f101a", surface: "#171928", accent: "#8b5cf6", text: "#eef0ff", muted: "#9aa0c2", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Catppuccin Mocha", bg: "#11111b", surface: "#1e1e2e", accent: "#cba6f7", text: "#cdd6f4", muted: "#a6adc8", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Dracula Velvet", bg: "#151621", surface: "#212232", accent: "#ff79c6", text: "#f8f8f2", muted: "#9ea4c7", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Nordic Frost", bg: "#131720", surface: "#1d2330", accent: "#88c0d0", text: "#eceff4", muted: "#9aa7b8", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Rose Noir", bg: "#130a0f", surface: "#1f1119", accent: "#f43f5e", text: "#fdf2f8", muted: "#b89aa8", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Crimson Velvet", bg: "#12090b", surface: "#1d1014", accent: "#dc2626", text: "#fef2f2", muted: "#b5969c", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Royal Amethyst", bg: "#0e0a16", surface: "#181226", accent: "#a855f7", text: "#faf5ff", muted: "#a695ba", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Forest Emerald", bg: "#08100d", surface: "#101c17", accent: "#10b981", text: "#ecfdf5", muted: "#8ca89c", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Spotify Carbon", bg: "#0a0a0a", surface: "#151515", accent: "#1db954", text: "#ffffff", muted: "#a3a3a3", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Oceanic Teal", bg: "#071116", surface: "#0f1e27", accent: "#06b6d4", text: "#ecfeff", muted: "#89aab5", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Cyberpunk Neon", bg: "#0a0814", surface: "#141026", accent: "#ec4899", text: "#f5f3ff", muted: "#9f94c4", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Warm Espresso", bg: "#110e0c", surface: "#1c1714", accent: "#f59e0b", text: "#f5f0eb", muted: "#a89f96", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Sunset Copper", bg: "#130f0e", surface: "#201917", accent: "#f97316", text: "#fff7ed", muted: "#b59d92", mode: "obsidian", accent_auto: false },
    ThemePreset { name: "Clean Snow", bg: "#eef1f6", surface: "#ffffff", accent: "#2563eb", text: "#0f172a", muted: "#475569", mode: "frosted_light", accent_auto: false },
    ThemePreset { name: "Warm Paper", bg: "#f4f0e8", surface: "#fffdf9", accent: "#b45309", text: "#1c1917", muted: "#57534e", mode: "frosted_light", accent_auto: false },
];

pub const LOADER_STYLES: &[(&str, &str, &str)] = &[
    ("snake", "Neon Snake", "Glowing coiling ring"),
    ("bars", "Equalizer Bars", "4-bar bouncing audio wave"),
    ("orbit", "Dual Orbit", "Two luminous satellites"),
    ("pulse", "Sonar Pulse", "Expanding ripple rings"),
    ("dots", "Wave Dots", "Three rising wave dots"),
    ("minimal", "Studio Arc", "Clean minimalist arc"),
];

pub const PROGRESS_BAR_STYLES: &[(&str, &str, &str)] = &[
    ("wavy", "Wavy Squiggle", "Animated Material You wave"),
    ("waveform", "Audio Waveform", "SoundCloud-style amplitude bars"),
    ("line", "Sleek Line", "Classic clean minimal bar"),
    ("capsule", "Chunky Pill", "Bold rounded capsule bar"),
    ("dots", "Dotted Track", "Luminous dot trail with swell"),
    ("segmented", "Studio Blocks", "Precision segmented meter"),
];

pub const PROGRESS_THUMB_SHAPES: &[(&str, &str)] = &[
    ("circle", "Classic Dot"),
    ("pill", "Vertical Pill"),
    ("diamond", "Diamond"),
    ("heart", "Heart"),
    ("star", "Sparkle Star"),
    ("note", "Music Note"),
    ("none", "Minimal (None)"),
];

pub const EQ_LABELS: [&str; 10] = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

pub const EQ_PRESETS: &[(&str, [f32; 10])] = &[
    ("Flat", [0.0; 10]),
    ("Bass Boost", [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.5, 1.0, 1.5, 1.0]),
    ("Studio Reference", [0.5, 0.5, 0.0, 0.0, -0.5, 0.0, 0.5, 1.0, 1.5, 1.0]),
    ("Vocal Clarity", [-2.0, -1.5, -0.5, 1.0, 3.0, 4.0, 3.5, 2.0, 0.5, -1.0]),
    ("Electronic", [5.0, 4.0, 1.5, 0.0, -1.5, 0.5, 2.0, 3.5, 4.5, 4.0]),
    ("Rock", [4.0, 3.0, 1.5, -1.0, -2.0, -0.5, 2.0, 3.5, 4.0, 3.5]),
    ("Late Night", [3.5, 2.5, 1.0, 0.0, -1.0, -0.5, 0.5, 1.5, 2.0, 1.0]),
    ("Acoustic", [2.0, 1.5, 1.0, 0.5, 1.0, 1.0, 2.0, 2.5, 2.0, 1.5]),
];

pub struct AutoEqProfile {
    pub name: &'static str,
    pub brand: &'static str,
    pub category: &'static str,
    pub preamp_db: f32,
    pub bands: [f32; 10],
}

pub const AUTOEQ_PROFILES: &[AutoEqProfile] = &[
    AutoEqProfile { name: "AirPods Pro (2nd Gen)", brand: "Apple", category: "In-Ear", preamp_db: -2.5, bands: [1.5, 0.5, -1.0, -1.5, 0.0, 1.0, 2.0, 1.5, -1.0, 0.5] },
    AutoEqProfile { name: "AirPods Max", brand: "Apple", category: "Over-Ear", preamp_db: -3.5, bands: [1.0, 0.5, -1.5, -1.0, 0.5, 1.5, 3.0, 3.5, -1.5, 1.0] },
    AutoEqProfile { name: "WH-1000XM5", brand: "Sony", category: "Over-Ear", preamp_db: -4.0, bands: [-2.5, -3.5, -4.0, -2.5, 0.5, 1.5, 3.5, 3.0, 1.0, 2.0] },
    AutoEqProfile { name: "WH-1000XM4", brand: "Sony", category: "Over-Ear", preamp_db: -4.5, bands: [-3.5, -4.5, -4.5, -3.0, 0.5, 2.0, 4.0, 3.5, 0.5, 2.5] },
    AutoEqProfile { name: "WF-1000XM5", brand: "Sony", category: "In-Ear", preamp_db: -3.0, bands: [-1.5, -2.0, -2.5, -1.5, 0.5, 1.0, 2.5, 2.5, 1.0, 1.5] },
    AutoEqProfile { name: "MDR-7506", brand: "Sony", category: "Over-Ear", preamp_db: -3.5, bands: [3.5, 2.0, -1.0, -2.5, -1.5, 0.0, 1.5, -3.0, -2.5, 1.5] },
    AutoEqProfile { name: "HD 600", brand: "Sennheiser", category: "Over-Ear", preamp_db: -5.5, bands: [5.5, 4.0, 1.0, -1.5, -1.0, -0.5, 0.0, -1.0, 1.0, 2.0] },
    AutoEqProfile { name: "HD 650 / HD 6XX", brand: "Sennheiser", category: "Over-Ear", preamp_db: -5.5, bands: [5.5, 3.5, 0.5, -2.0, -1.0, 0.0, 1.0, 1.5, 1.5, 2.5] },
    AutoEqProfile { name: "HD 560S", brand: "Sennheiser", category: "Over-Ear", preamp_db: -4.0, bands: [4.0, 2.5, 0.5, -0.5, 0.0, 0.0, -0.5, -2.0, 0.5, 1.0] },
    AutoEqProfile { name: "Momentum 4 Wireless", brand: "Sennheiser", category: "Over-Ear", preamp_db: -3.5, bands: [-2.0, -2.5, -3.0, -1.5, 1.0, 1.5, 2.5, 2.0, 0.5, 1.5] },
    AutoEqProfile { name: "ATH-M50x", brand: "Audio-Technica", category: "Over-Ear", preamp_db: -3.5, bands: [-1.0, -2.0, -2.5, -1.5, 1.0, 1.0, 2.5, -1.5, -1.0, 2.0] },
    AutoEqProfile { name: "ATH-M40x", brand: "Audio-Technica", category: "Over-Ear", preamp_db: -3.0, bands: [1.0, -0.5, -1.5, -1.0, 1.0, 1.0, 2.0, -1.0, -1.5, 1.5] },
    AutoEqProfile { name: "DT 770 Pro (80/250 Ohm)", brand: "Beyerdynamic", category: "Over-Ear", preamp_db: -4.0, bands: [2.5, 1.0, -1.0, 1.5, 1.0, 0.0, 2.5, 3.5, -4.5, -1.0] },
    AutoEqProfile { name: "DT 990 Pro (250 Ohm)", brand: "Beyerdynamic", category: "Over-Ear", preamp_db: -5.0, bands: [5.0, 2.5, -2.0, -3.0, 0.0, 1.0, 2.0, 1.5, -5.5, -2.0] },
    AutoEqProfile { name: "QuietComfort 45 / Ultra", brand: "Bose", category: "Over-Ear", preamp_db: -3.0, bands: [0.5, -0.5, -2.0, -1.5, 0.5, 1.5, 2.5, 1.0, -2.0, 1.0] },
    AutoEqProfile { name: "Cloud II / Alpha", brand: "HyperX", category: "Gaming", preamp_db: -4.0, bands: [2.0, 0.5, -1.5, -2.0, 1.0, 1.5, 3.5, 2.0, -2.5, 1.5] },
    AutoEqProfile { name: "Arctis Nova Pro", brand: "SteelSeries", category: "Gaming", preamp_db: -3.0, bands: [1.5, 0.5, -1.0, -1.5, 0.5, 1.0, 2.0, 2.5, -1.0, 1.0] },
    AutoEqProfile { name: "G Pro X", brand: "Logitech", category: "Gaming", preamp_db: -3.5, bands: [1.0, -1.0, -2.5, -2.0, 1.0, 1.5, 3.0, 3.5, -1.0, 2.0] },
    AutoEqProfile { name: "BlackShark V2", brand: "Razer", category: "Gaming", preamp_db: -4.0, bands: [-1.5, -2.5, -3.5, -2.5, 1.0, 2.0, 3.5, 2.5, 1.0, 2.0] },
    AutoEqProfile { name: "Galaxy Buds2 Pro", brand: "Samsung", category: "In-Ear", preamp_db: -2.0, bands: [0.5, 0.0, -1.0, -1.0, 0.5, 0.5, 1.0, -1.5, -2.0, 0.5] },
    AutoEqProfile { name: "Aria / Chu II", brand: "Moondrop", category: "In-Ear", preamp_db: -2.0, bands: [1.0, 0.5, -0.5, -0.5, 0.5, 0.5, 0.0, -1.0, 1.5, 1.0] },
    AutoEqProfile { name: "ZSN Pro / ZS10 Pro", brand: "KZ", category: "In-Ear", preamp_db: -3.5, bands: [-1.0, -1.5, -2.0, -1.0, 1.5, 1.5, -2.5, -3.5, -2.5, 1.0] },
    AutoEqProfile { name: "SHP9500", brand: "Philips", category: "Over-Ear", preamp_db: -5.5, bands: [5.5, 4.0, 1.5, -0.5, -0.5, 0.0, 1.0, -2.5, -1.5, 1.0] },
    AutoEqProfile { name: "Sundara", brand: "HiFiMAN", category: "Over-Ear", preamp_db: -4.5, bands: [4.5, 2.5, 0.5, 0.0, 0.0, -0.5, 2.5, 0.5, -1.5, 0.5] },
    AutoEqProfile { name: "Studio Pro", brand: "Beats", category: "Over-Ear", preamp_db: -3.0, bands: [-1.0, -1.5, -2.0, -1.5, 1.0, 1.5, 2.5, 2.0, 0.5, 1.5] },
    AutoEqProfile { name: "Tune 760NC / 770NC", brand: "JBL", category: "Over-Ear", preamp_db: -2.5, bands: [-0.5, -1.0, -1.5, -1.0, 0.5, 1.0, 2.0, 1.5, -0.5, 1.0] },
    AutoEqProfile { name: "Major IV", brand: "Marshall", category: "Over-Ear", preamp_db: -3.5, bands: [-2.0, -3.0, -3.0, -1.5, 1.5, 2.0, 3.0, 2.5, -1.0, 1.5] },
    AutoEqProfile { name: "Clear / Utopia", brand: "Focal", category: "Over-Ear", preamp_db: -3.5, bands: [3.5, 2.0, 0.0, -1.0, -0.5, -1.0, 1.5, 1.0, -1.0, 1.0] },
];

pub struct FxPresetDef {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub reverb_mix: f32,
    pub spatial_8d: bool,
    pub lofi_warmth: bool,
    pub sub_bass_boost: f32,
    pub suggested_speed: Option<f32>,
    pub suggested_preserve_pitch: Option<bool>,
}

pub const FX_PRESETS: &[FxPresetDef] = &[
    FxPresetDef { id: "off", label: "Studio Clean", desc: "Bit-transparent dry signal", reverb_mix: 0.0, spatial_8d: false, lofi_warmth: false, sub_bass_boost: 0.0, suggested_speed: Some(1.0), suggested_preserve_pitch: Some(true) },
    FxPresetDef { id: "slowed_reverb", label: "Slowed + Reverb", desc: "0.85x tape pitch + hall reverb", reverb_mix: 0.42, spatial_8d: false, lofi_warmth: false, sub_bass_boost: 0.25, suggested_speed: Some(0.85), suggested_preserve_pitch: Some(false) },
    FxPresetDef { id: "concert_hall", label: "Concert Hall", desc: "Spacious stereo reflections", reverb_mix: 0.34, spatial_8d: false, lofi_warmth: false, sub_bass_boost: 0.1, suggested_speed: None, suggested_preserve_pitch: None },
    FxPresetDef { id: "lofi_vinyl", label: "Lo-Fi Vinyl", desc: "Warm tape rolloff + texture", reverb_mix: 0.16, spatial_8d: false, lofi_warmth: true, sub_bass_boost: 0.2, suggested_speed: None, suggested_preserve_pitch: None },
    FxPresetDef { id: "8d_spatial", label: "8D Spatial", desc: "Slow 360 binaural panning", reverb_mix: 0.28, spatial_8d: true, lofi_warmth: false, sub_bass_boost: 0.15, suggested_speed: None, suggested_preserve_pitch: None },
    FxPresetDef { id: "sub_bass", label: "Sub-Bass Club", desc: "Deep 55 Hz low-shelf boost", reverb_mix: 0.08, spatial_8d: false, lofi_warmth: false, sub_bass_boost: 0.75, suggested_speed: None, suggested_preserve_pitch: None },
];

pub struct AmbiencePresetDef {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
    pub rain: f32,
    pub fireplace: f32,
    pub ocean: f32,
    pub brown_noise: f32,
    pub thunder: f32,
}

pub const AMBIENCE_PRESETS: &[AmbiencePresetDef] = &[
    AmbiencePresetDef { id: "off", label: "Off", enabled: false, rain: 0.0, fireplace: 0.0, ocean: 0.0, brown_noise: 0.0, thunder: 0.0 },
    AmbiencePresetDef { id: "rainy_study", label: "Rainy Study", enabled: true, rain: 0.55, fireplace: 0.0, ocean: 0.0, brown_noise: 0.18, thunder: 0.25 },
    AmbiencePresetDef { id: "cozy_fireplace", label: "Cozy Fireplace", enabled: true, rain: 0.22, fireplace: 0.65, ocean: 0.0, brown_noise: 0.0, thunder: 0.0 },
    AmbiencePresetDef { id: "ocean_breeze", label: "Ocean Waves", enabled: true, rain: 0.0, fireplace: 0.0, ocean: 0.6, brown_noise: 0.12, thunder: 0.0 },
    AmbiencePresetDef { id: "focus_noise", label: "Deep Focus", enabled: true, rain: 0.0, fireplace: 0.0, ocean: 0.0, brown_noise: 0.52, thunder: 0.0 },
];

pub const TASTE_VIBES: &[(&str, &str, &str)] = &[
    ("your_mix", "Your Mix", ""),
    ("chill", "Chill & Lo-Fi", "chill lofi mellow"),
    ("hype", "Hype & Energy", "hype upbeat energy"),
    ("late_night", "Late Night", "late night moody vibes"),
    ("focus", "Focus & Study", "focus instrumental study"),
    ("workout", "Workout", "workout high energy"),
    ("acoustic", "Acoustic & Indie", "acoustic indie chill"),
];

pub const BUILTIN_RADIO: &[(&str, &str, &str, &str)] = &[
    ("lofi_girl", "Lofi Girl — Beats to Relax/Study", "Lo-Fi / Chill", "https://www.youtube.com/watch?v=jfKfPfyJRdk"),
    ("synthwave", "Lofi Girl — Synthwave Radio", "Synthwave", "https://www.youtube.com/watch?v=4xDzrJKXOOY"),
    ("soma_groove", "SomaFM — Groove Salad", "Ambient / Downtempo", "https://ice1.somafm.com/groovesalad-128-mp3"),
    ("soma_defcon", "SomaFM — DEF CON Radio", "Electronic / Hacker", "https://ice1.somafm.com/defcon-128-mp3"),
    ("soma_space", "SomaFM — Space Station", "Ambient / Space", "https://ice1.somafm.com/spacestation-128-mp3"),
    ("soma_jazz", "SomaFM — Sonic Universe", "Nu-Jazz / Fusion", "https://ice1.somafm.com/sonicuniverse-128-mp3"),
    ("soma_lush", "SomaFM — Lush", "Dream Pop / Vocals", "https://ice1.somafm.com/lush-128-mp3"),
    ("soma_vapor", "SomaFM — Vaporwaves", "Vaporwave / Future Funk", "https://ice1.somafm.com/vaporwaves-128-mp3"),
];

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareablePresetPayload {
    pub eq: EqSettings,
    pub fx: AudioFxSettings,
    pub ambience: AmbienceSettings,
    pub speed: f32,
    pub pitch: f32,
}

pub fn encode_preset_code(payload: &ShareablePresetPayload) -> String {
    let json = serde_json::to_string(payload).unwrap_or_default();
    format!("LYTM1:{}", B64.encode(json.as_bytes()))
}

pub fn decode_preset_code(code: &str) -> Result<ShareablePresetPayload, String> {
    let clean = code.trim();
    let b64 = clean
        .strip_prefix("LYTM1:")
        .ok_or_else(|| "Code must start with LYTM1:".to_string())?;
    let raw = B64.decode(b64).map_err(|e| format!("Invalid base64: {e}"))?;
    serde_json::from_slice(&raw).map_err(|e| format!("Invalid preset JSON: {e}"))
}
