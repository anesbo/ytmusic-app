use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use crate::models::GlassSettings;

#[derive(Clone, Copy)]
pub struct ThemePreset {
    pub name: &'static str,
    pub bg: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub mode: &'static str,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset { name: "Zinc Studio", bg: "#0c0d10", surface: "#15171c", accent: "#e11d48", text: "#f4f4f5", muted: "#a1a1aa", mode: "obsidian" },
    ThemePreset { name: "Midnight Slate", bg: "#0b1120", surface: "#131c31", accent: "#3b82f6", text: "#f1f5f9", muted: "#94a3b8", mode: "obsidian" },
    ThemePreset { name: "Tokyo Night", bg: "#0f101a", surface: "#181a2a", accent: "#8b5cf6", text: "#eef0ff", muted: "#9aa0c2", mode: "obsidian" },
    ThemePreset { name: "Rose Noir", bg: "#140b10", surface: "#21121a", accent: "#f43f5e", text: "#fdf2f8", muted: "#b89aa8", mode: "obsidian" },
    ThemePreset { name: "Warm Espresso", bg: "#120f0d", surface: "#1c1714", accent: "#d97706", text: "#f5f0eb", muted: "#a89f96", mode: "obsidian" },
    ThemePreset { name: "Forest Dark", bg: "#0a110e", surface: "#121d18", accent: "#10b981", text: "#ecfdf5", muted: "#8ca89c", mode: "obsidian" },
    ThemePreset { name: "Oceanic Teal", bg: "#081217", surface: "#102029", accent: "#06b6d4", text: "#ecfeff", muted: "#89aab5", mode: "obsidian" },
    ThemePreset { name: "Sunset Copper", bg: "#14100f", surface: "#201917", accent: "#ea580c", text: "#fff7ed", muted: "#b59d92", mode: "obsidian" },
    ThemePreset { name: "Pure OLED", bg: "#000000", surface: "#0e0e11", accent: "#f43f5e", text: "#fafafa", muted: "#8e8e93", mode: "oled" },
    ThemePreset { name: "Nordic Light", bg: "#eef1f6", surface: "#ffffff", accent: "#2563eb", text: "#111827", muted: "#4b5563", mode: "frosted_light" },
    ThemePreset { name: "Warm Paper", bg: "#f5f2eb", surface: "#fffdf9", accent: "#b45309", text: "#1c1917", muted: "#57534e", mode: "frosted_light" },
];

pub const LOADER_STYLES: &[(&str, &str, &str)] = &[
    ("snake", "Neon Snake", "Glowing coiling ring"),
    ("bars", "Equalizer Bars", "4-bar bouncing audio wave"),
    ("orbit", "Dual Orbit", "Two luminous satellites"),
    ("pulse", "Sonar Pulse", "Expanding ripple rings"),
    ("dots", "Wave Dots", "Three rising wave dots"),
    ("minimal", "Studio Arc", "Clean minimalist arc"),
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

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub is_light: bool,
    pub radius: f32,
}

pub fn parse_hex(hex: &str, fallback: Color32) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fallback
}

pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn blend_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn palette_from_settings(g: &GlassSettings) -> Palette {
    let is_light = g.theme_mode == "frosted_light";
    let (bg, surface, text, muted) = if g.custom_colors_enabled {
        (
            parse_hex(&g.bg_color, Color32::from_rgb(12, 13, 16)),
            parse_hex(&g.surface_color, Color32::from_rgb(21, 23, 28)),
            parse_hex(&g.text_color, Color32::from_rgb(244, 244, 245)),
            parse_hex(&g.muted_text_color, Color32::from_rgb(161, 161, 170)),
        )
    } else if is_light {
        (
            Color32::from_rgb(238, 241, 246),
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(17, 24, 39),
            Color32::from_rgb(75, 85, 99),
        )
    } else if g.theme_mode == "oled" {
        (
            Color32::from_rgb(0, 0, 0),
            Color32::from_rgb(14, 14, 17),
            Color32::from_rgb(250, 250, 250),
            Color32::from_rgb(142, 142, 147),
        )
    } else {
        (
            Color32::from_rgb(12, 13, 16),
            Color32::from_rgb(21, 23, 28),
            Color32::from_rgb(244, 244, 245),
            Color32::from_rgb(161, 161, 170),
        )
    };

    let accent = parse_hex(&g.accent_color, Color32::from_rgb(225, 29, 72));
    let card = if is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 235)
    } else {
        blend_color(surface, Color32::WHITE, 0.03)
    };
    let card_hover = if is_light {
        Color32::from_rgb(243, 246, 252)
    } else {
        blend_color(surface, Color32::WHITE, 0.075)
    };
    let border = if g.border_style == "borderless" {
        Color32::TRANSPARENT
    } else if is_light {
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    } else if g.border_style == "crisp" {
        Color32::from_rgba_unmultiplied(255, 255, 255, 48)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    };
    let border_strong = if is_light {
        Color32::from_rgba_unmultiplied(15, 23, 42, 46)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    };

    Palette {
        bg,
        surface,
        card,
        card_hover,
        border,
        border_strong,
        accent,
        accent_soft: with_alpha(accent, 44),
        text,
        text_muted: muted,
        is_light,
        radius: (g.border_radius as f32).clamp(6.0, 22.0),
    }
}

pub fn apply_egui_style(ctx: &egui::Context, pal: Palette, ui_scale: u32) {
    let mut visuals = if pal.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visuals.window_fill = pal.surface;
    visuals.panel_fill = pal.bg;
    visuals.faint_bg_color = pal.card;
    visuals.extreme_bg_color = pal.bg;
    visuals.override_text_color = Some(pal.text);
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, pal.accent);

    let cr = CornerRadius::same(8);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.weak_bg_fill = pal.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.noninteractive.corner_radius = cr;

    visuals.widgets.inactive.bg_fill = pal.card;
    visuals.widgets.inactive.weak_bg_fill = pal.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.inactive.corner_radius = cr;

    visuals.widgets.hovered.bg_fill = pal.card_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.hovered.corner_radius = cr;
    visuals.widgets.hovered.expansion = 0.5;

    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.weak_bg_fill = pal.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = cr;

    visuals.slider_trailing_fill = true;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        bar_width: 6.0,
        handle_min_length: 28.0,
        ..Default::default()
    };
    ctx.set_style(style);

    let zoom = ((ui_scale as f32) / 100.0).clamp(0.85, 1.2);
    if (ctx.zoom_factor() - zoom).abs() > 0.01 {
        ctx.set_zoom_factor(zoom);
    }
}

pub fn format_time_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

/// GPU-painted bespoke LiquidYTM geometric vector logo.
pub fn paint_brand_logo(painter: &egui::Painter, rect: Rect, accent: Color32) {
    let bg = Color32::from_rgb(20, 18, 30);
    let rim = Color32::from_rgba_unmultiplied(255, 255, 255, 58);
    let radius = rect.width() * 0.28;
    painter.rect(rect, CornerRadius::same(radius as u8), bg, Stroke::new(1.1, rim), egui::StrokeKind::Inside);

    let c = rect.center();
    let r = rect.width() * 0.32;
    painter.circle_stroke(c, r, Stroke::new(1.6, with_alpha(accent, 95)));

    // Acoustic side equalizer pillars
    let bar_w = (rect.width() * 0.065).max(1.8);
    let left_h = rect.height() * 0.19;
    let right_h = rect.height() * 0.25;
    let soft = blend_color(accent, Color32::WHITE, 0.55);
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(rect.left() + rect.width() * 0.21, c.y), Vec2::new(bar_w, left_h)),
        CornerRadius::same(2),
        with_alpha(soft, 210),
    );
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(rect.right() - rect.width() * 0.21, c.y), Vec2::new(bar_w, right_h)),
        CornerRadius::same(2),
        soft,
    );

    // Center play prism
    let tri = vec![
        Pos2::new(c.x - rect.width() * 0.10, c.y - rect.height() * 0.17),
        Pos2::new(c.x + rect.width() * 0.17, c.y),
        Pos2::new(c.x - rect.width() * 0.10, c.y + rect.height() * 0.17),
    ];
    painter.add(egui::Shape::convex_polygon(tri, accent, Stroke::NONE));
}

/// GPU-painted customizable 6-style animated Loader (zero DOM/CSS overhead, smooth natural speed).
pub fn paint_app_loader(ui: &mut egui::Ui, size: f32, style: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = size * 0.39;

    // Request smooth repaint only while loader is visibly drawn
    ui.ctx().request_repaint();

    match style {
        "bars" => {
            let count = 4;
            let gap = size * 0.09;
            let bar_w = (size * 0.72 - gap * (count - 1) as f32) / count as f32;
            let start_x = c.x - (bar_w * count as f32 + gap * (count - 1) as f32) * 0.5;
            for i in 0..count {
                let phase = t * 4.2 - i as f32 * 0.65;
                let h_frac = 0.28 + 0.72 * (0.5 + 0.5 * phase.sin());
                let h = size * 0.78 * h_frac;
                let x = start_x + i as f32 * (bar_w + gap);
                let bar_rect = Rect::from_min_max(
                    Pos2::new(x, rect.bottom() - size * 0.12 - h),
                    Pos2::new(x + bar_w, rect.bottom() - size * 0.12),
                );
                painter.rect_filled(bar_rect, CornerRadius::same(3), with_alpha(color, (150.0 + 105.0 * h_frac) as u8));
            }
        }
        "dots" => {
            let dot_r = (size * 0.13).max(2.0);
            let spacing = size * 0.30;
            for i in 0..3 {
                let phase = t * 4.5 - i as f32 * 0.7;
                let lift = (phase.sin().max(0.0)) * size * 0.22;
                let x = c.x + (i as f32 - 1.0) * spacing;
                let alpha = (115.0 + 140.0 * (phase.sin() * 0.5 + 0.5)) as u8;
                painter.circle_filled(Pos2::new(x, c.y - lift + size * 0.06), dot_r, with_alpha(color, alpha));
            }
        }
        "pulse" => {
            for i in 0..2 {
                let p = (t * 0.55 + i as f32 * 0.5).fract();
                let rad = r * (0.2 + 0.95 * p);
                let alpha = ((1.0 - p).powf(1.3) * 235.0) as u8;
                painter.circle_stroke(c, rad, Stroke::new((size * 0.08).max(1.6), with_alpha(color, alpha)));
            }
            painter.circle_filled(c, r * 0.18, color);
        }
        "orbit" => {
            painter.circle_stroke(c, r, Stroke::new(1.0, with_alpha(color, 36)));
            painter.circle_filled(c, r * 0.24, color);
            let a1 = t * 3.0;
            let a2 = a1 + std::f32::consts::PI;
            let sat_r = (size * 0.115).max(2.0);
            painter.circle_filled(Pos2::new(c.x + a1.cos() * r, c.y + a1.sin() * r), sat_r, color);
            painter.circle_filled(Pos2::new(c.x + a2.cos() * r, c.y + a2.sin() * r), sat_r * 0.85, with_alpha(color, 165));
        }
        "minimal" => {
            painter.circle_stroke(c, r, Stroke::new((size * 0.09).max(1.8), with_alpha(color, 40)));
            let start = t * 4.2;
            let span = std::f32::consts::FRAC_PI_2 * 1.15;
            paint_arc(painter, c, r, start, start + span, Stroke::new((size * 0.10).max(2.0), color));
        }
        _ => {
            // "snake": smooth glowing coiling ring (~2.3s cycle)
            painter.circle_stroke(c, r, Stroke::new((size * 0.095).max(2.0), with_alpha(color, 34)));
            let base = t * 2.7;
            let wave = (t * 2.85).sin() * 0.5 + 0.5;
            let span = 0.65 + wave * 3.2;
            let tail = base + (1.0 - wave) * 1.1;
            // Subtle outer glow
            paint_arc(painter, c, r, tail, tail + span, Stroke::new((size * 0.16).max(3.4), with_alpha(color, 55)));
            paint_arc(painter, c, r, tail, tail + span, Stroke::new((size * 0.105).max(2.2), color));
        }
    }
}

fn paint_arc(painter: &egui::Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let steps = 28;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + (end - start) * (i as f32 / steps as f32);
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
}

/// Live 3-bar mini equalizer icon painted next to currently playing track.
pub fn paint_mini_eq(ui: &mut egui::Ui, size: Vec2, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    ui.ctx().request_repaint();
    let bar_w = (size.x - 4.0) / 3.0;
    for i in 0..3 {
        let phase = t * 5.2 + i as f32 * 1.4;
        let frac = 0.25 + 0.75 * (0.5 + 0.5 * phase.sin());
        let h = size.y * frac;
        let x = rect.left() + i as f32 * (bar_w + 2.0);
        let r = Rect::from_min_max(Pos2::new(x, rect.bottom() - h), Pos2::new(x + bar_w, rect.bottom()));
        ui.painter().rect_filled(r, CornerRadius::same(1), color);
    }
}
