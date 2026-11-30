use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Pos2, Rect, Stroke, Vec2};

use crate::models::GlassSettings;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub panel_glass: Color32,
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
    pub mesh_c1: Color32,
    pub mesh_c2: Color32,
    pub mesh_c3: Color32,
}

/// Loads crisp native Windows Segoe UI / Segoe UI Variable fonts for flagship desktop typography!
pub fn install_native_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_sb", r"C:\Windows\Fonts\seguisb.ttf"),
        ("consolas", r"C:\Windows\Fonts\consola.ttf"),
    ];

    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_owned(), FontData::from_owned(bytes).into());
            if name == "segoe_ui" {
                fonts.families.entry(FontFamily::Proportional).or_default().insert(0, name.to_owned());
            } else if name == "consolas" {
                fonts.families.entry(FontFamily::Monospace).or_default().insert(0, name.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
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

pub fn color_to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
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

/// Extracts dominant atmospheric palette (c1, c2, c3, vibrant accent) directly in pure Rust from decoded album art!
pub fn extract_artwork_palette(img: &egui::ColorImage) -> (Color32, Color32, Color32, Color32) {
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut count = 0u64;
    let mut best_sat = -1.0_f32;
    let mut best_col = Color32::from_rgb(225, 29, 72);

    let step = (img.pixels.len() / 256).max(1);
    for px in img.pixels.iter().step_by(step) {
        if px.a() < 128 {
            continue;
        }
        let r = px.r() as f32 / 255.0;
        let g = px.g() as f32 / 255.0;
        let b = px.b() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let lum = (max + min) * 0.5;
        let sat = if max > 0.01 { (max - min) / max } else { 0.0 };
        r_sum += px.r() as u64;
        g_sum += px.g() as u64;
        b_sum += px.b() as u64;
        count += 1;
        if lum > 0.24 && lum < 0.82 && sat > best_sat {
            best_sat = sat;
            best_col = *px;
        }
    }
    if count == 0 {
        return (
            Color32::from_rgb(136, 19, 55),
            Color32::from_rgb(30, 58, 138),
            Color32::from_rgb(88, 28, 135),
            Color32::from_rgb(225, 29, 72),
        );
    }
    let avg = Color32::from_rgb((r_sum / count) as u8, (g_sum / count) as u8, (b_sum / count) as u8);
    let c1 = blend_color(best_col, Color32::from_rgb(12, 13, 18), 0.35);
    let c2 = blend_color(avg, Color32::from_rgb(24, 38, 86), 0.45);
    let c3 = blend_color(best_col, Color32::from_rgb(76, 29, 149), 0.55);
    let accent = if best_sat > 0.28 { best_col } else { Color32::from_rgb(225, 29, 72) };
    (c1, c2, c3, accent)
}

pub fn palette_from_settings(g: &GlassSettings, adaptive: Option<(Color32, Color32, Color32, Color32)>) -> Palette {
    let is_light = g.theme_mode == "frosted_light";
    let (bg, surface, text, muted) = if g.custom_colors_enabled {
        (
            parse_hex(&g.bg_color, Color32::from_rgb(11, 12, 16)),
            parse_hex(&g.surface_color, Color32::from_rgb(20, 22, 28)),
            parse_hex(&g.text_color, Color32::from_rgb(244, 244, 245)),
            parse_hex(&g.muted_text_color, Color32::from_rgb(161, 161, 170)),
        )
    } else if is_light {
        (
            Color32::from_rgb(236, 240, 246),
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(17, 24, 39),
            Color32::from_rgb(75, 85, 99),
        )
    } else if g.theme_mode == "oled" {
        (
            Color32::from_rgb(0, 0, 0),
            Color32::from_rgb(12, 12, 15),
            Color32::from_rgb(250, 250, 250),
            Color32::from_rgb(142, 142, 147),
        )
    } else {
        (
            Color32::from_rgb(11, 12, 16),
            Color32::from_rgb(20, 22, 28),
            Color32::from_rgb(244, 244, 245),
            Color32::from_rgb(161, 161, 170),
        )
    };

    let mut accent = parse_hex(&g.accent_color, Color32::from_rgb(225, 29, 72));
    let (mesh_c1, mesh_c2, mesh_c3) = if let Some((c1, c2, c3, art_acc)) = adaptive {
        if g.accent_auto {
            accent = art_acc;
        }
        (c1, c2, c3)
    } else {
        (
            blend_color(accent, bg, 0.35),
            Color32::from_rgb(29, 46, 98),
            Color32::from_rgb(76, 29, 149),
        )
    };

    let glass_alpha = if !g.liquid_glass_enabled || g.eco_mode {
        255
    } else {
        ((g.opacity.clamp(0.45, 0.96) * 0.5 + 0.44) * 255.0) as u8
    };
    let panel_glass = with_alpha(surface, glass_alpha);
    let card = if is_light {
        with_alpha(Color32::WHITE, 232)
    } else {
        with_alpha(blend_color(surface, Color32::WHITE, 0.045), 220)
    };
    let card_hover = if is_light {
        Color32::from_rgb(242, 245, 252)
    } else {
        with_alpha(blend_color(surface, Color32::WHITE, 0.095), 240)
    };
    let border = if g.border_style == "borderless" {
        Color32::TRANSPARENT
    } else if is_light {
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    } else if g.border_style == "crisp" {
        Color32::from_rgba_unmultiplied(255, 255, 255, 52)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    };
    let border_strong = if is_light {
        Color32::from_rgba_unmultiplied(15, 23, 42, 46)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 44)
    };

    Palette {
        bg,
        surface,
        panel_glass,
        card,
        card_hover,
        border,
        border_strong,
        accent,
        accent_soft: with_alpha(accent, 42),
        text,
        text_muted: muted,
        is_light,
        radius: (g.border_radius as f32).clamp(6.0, 22.0),
        mesh_c1,
        mesh_c2,
        mesh_c3,
    }
}

pub fn apply_egui_style(ctx: &egui::Context, pal: Palette, ui_scale: u32) {
    let style_key = (pal.bg, pal.surface, pal.accent, pal.text, pal.is_light, ui_scale);
    let key_id = egui::Id::new("applied_theme_style_key");
    let same = ctx.data(|d| d.get_temp::<(Color32, Color32, Color32, Color32, bool, u32)>(key_id)) == Some(style_key);
    if same {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key_id, style_key));

    let mut visuals = if pal.is_light { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.window_fill = pal.surface;
    visuals.panel_fill = pal.bg;
    visuals.faint_bg_color = pal.card;
    visuals.extreme_bg_color = blend_color(pal.bg, Color32::BLACK, 0.25);
    visuals.override_text_color = Some(pal.text);
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);

    let cr = CornerRadius::same(9);
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.weak_bg_fill = pal.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.noninteractive.corner_radius = cr;

    visuals.widgets.inactive.bg_fill = pal.card;
    visuals.widgets.inactive.weak_bg_fill = pal.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.inactive.corner_radius = cr;

    visuals.widgets.hovered.bg_fill = pal.card_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.hovered.corner_radius = cr;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.weak_bg_fill = pal.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = cr;

    visuals.slider_trailing_fill = true;

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        bar_width: 6.0,
        handle_min_length: 32.0,
        ..Default::default()
    };
    ctx.set_style(style);

    let zoom = ((ui_scale as f32) / 100.0).clamp(0.88, 1.18);
    if (ctx.zoom_factor() - zoom).abs() > 0.01 {
        ctx.set_zoom_factor(zoom);
    }
}

/// Paints soft multi-layered Liquid Glass Ambient Atmospheric Glow behind all floating panels!
pub fn paint_ambient_mesh(
    painter: &egui::Painter,
    rect: Rect,
    pal: Palette,
    time: f32,
    speed: f32,
    enabled: bool,
    eco: bool,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, pal.bg);
    if !enabled || eco || pal.is_light {
        return;
    }
    let t = time * speed.clamp(0.0, 2.0) * 0.22;
    let w = rect.width();
    let h = rect.height();

    let blobs = [
        (Pos2::new(rect.left() + w * (0.20 + 0.06 * t.sin()), rect.top() + h * (0.18 + 0.05 * t.cos())), w.max(h) * 0.42, pal.mesh_c1),
        (Pos2::new(rect.left() + w * (0.82 + 0.05 * (t * 0.8 + 1.4).cos()), rect.top() + h * (0.28 + 0.06 * (t * 0.9).sin())), w.max(h) * 0.38, pal.mesh_c2),
        (Pos2::new(rect.left() + w * (0.52 + 0.07 * (t * 0.65 + 2.6).sin()), rect.top() + h * (0.84 + 0.05 * (t * 0.7).cos())), w.max(h) * 0.40, pal.mesh_c3),
    ];

    // Concentric feathered soft circles simulate silky GPU radial gradients at <0.1ms cost
    for (center, max_r, col) in blobs {
        for ring in [1.0_f32, 0.74, 0.50, 0.28] {
            let alpha = match ring {
                r if r > 0.9 => 11u8,
                r if r > 0.65 => 15,
                r if r > 0.4 => 18,
                _ => 22,
            };
            painter.circle_filled(center, max_r * ring, with_alpha(col, alpha));
        }
    }
}

/// Paints a sleek Liquid Glass floating panel with top specular highlight rim.
pub fn glass_panel_frame(pal: Palette, radius: u8) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.panel_glass)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(radius))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_light { 24 } else { 95 }),
        })
}

pub fn paint_specular_top(painter: &egui::Painter, rect: Rect, pal: Palette) {
    if pal.is_light {
        return;
    }
    painter.hline(
        (rect.left() + 14.0)..=(rect.right() - 14.0),
        rect.top() + 1.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
    );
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
    let rim = Color32::from_rgba_unmultiplied(255, 255, 255, 62);
    let radius = rect.width() * 0.28;
    painter.rect(rect, CornerRadius::same(radius as u8), bg, Stroke::new(1.1_f32, rim), egui::StrokeKind::Inside);

    let c = rect.center();
    let r = rect.width() * 0.32;
    painter.circle_stroke(c, r, Stroke::new(1.6_f32, with_alpha(accent, 95)));

    let bar_w = (rect.width() * 0.068).max(1.8);
    let left_h = rect.height() * 0.20;
    let right_h = rect.height() * 0.26;
    let soft = blend_color(accent, Color32::WHITE, 0.55);
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(rect.left() + rect.width() * 0.21, c.y), Vec2::new(bar_w, left_h)),
        CornerRadius::same(2),
        with_alpha(soft, 215),
    );
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(rect.right() - rect.width() * 0.21, c.y), Vec2::new(bar_w, right_h)),
        CornerRadius::same(2),
        soft,
    );

    let tri = vec![
        Pos2::new(c.x - rect.width() * 0.10, c.y - rect.height() * 0.17),
        Pos2::new(c.x + rect.width() * 0.17, c.y),
        Pos2::new(c.x - rect.width() * 0.10, c.y + rect.height() * 0.17),
    ];
    painter.add(egui::Shape::convex_polygon(tri, accent, Stroke::NONE));
}

/// GPU-painted customizable 6-style animated Loader (smooth natural speed).
pub fn paint_app_loader(ui: &mut egui::Ui, size: f32, style: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = size * 0.39;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));

    match style {
        "bars" => {
            let count = 4;
            let gap = size * 0.09;
            let bar_w = (size * 0.72 - gap * (count - 1) as f32) / count as f32;
            let start_x = c.x - (bar_w * count as f32 + gap * (count - 1) as f32) * 0.5;
            for i in 0..count {
                let phase = t * 4.0 - i as f32 * 0.65;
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
                let phase = t * 4.2 - i as f32 * 0.7;
                let lift = phase.sin().max(0.0) * size * 0.22;
                let x = c.x + (i as f32 - 1.0) * spacing;
                let alpha = (115.0 + 140.0 * (phase.sin() * 0.5 + 0.5)) as u8;
                painter.circle_filled(Pos2::new(x, c.y - lift + size * 0.06), dot_r, with_alpha(color, alpha));
            }
        }
        "pulse" => {
            for i in 0..2 {
                let p = (t * 0.52 + i as f32 * 0.5).fract();
                let rad = r * (0.2 + 0.95 * p);
                let alpha = ((1.0 - p).powf(1.3) * 235.0) as u8;
                painter.circle_stroke(c, rad, Stroke::new((size * 0.08).max(1.6_f32), with_alpha(color, alpha)));
            }
            painter.circle_filled(c, r * 0.18, color);
        }
        "orbit" => {
            painter.circle_stroke(c, r, Stroke::new(1.0_f32, with_alpha(color, 36)));
            painter.circle_filled(c, r * 0.24, color);
            let a1 = t * 2.8;
            let a2 = a1 + std::f32::consts::PI;
            let sat_r = (size * 0.115).max(2.0);
            painter.circle_filled(Pos2::new(c.x + a1.cos() * r, c.y + a1.sin() * r), sat_r, color);
            painter.circle_filled(Pos2::new(c.x + a2.cos() * r, c.y + a2.sin() * r), sat_r * 0.85, with_alpha(color, 165));
        }
        "minimal" => {
            painter.circle_stroke(c, r, Stroke::new((size * 0.09).max(1.8_f32), with_alpha(color, 40)));
            let start = t * 3.8;
            let span = std::f32::consts::FRAC_PI_2 * 1.15;
            paint_arc(painter, c, r, start, start + span, Stroke::new((size * 0.10).max(2.0_f32), color));
        }
        _ => {
            painter.circle_stroke(c, r, Stroke::new((size * 0.095).max(2.0_f32), with_alpha(color, 34)));
            let base = t * 2.5;
            let wave = (t * 2.6).sin() * 0.5 + 0.5;
            let span = 0.65 + wave * 3.2;
            let tail = base + (1.0 - wave) * 1.1;
            paint_arc(painter, c, r, tail, tail + span, Stroke::new((size * 0.16).max(3.4_f32), with_alpha(color, 55)));
            paint_arc(painter, c, r, tail, tail + span, Stroke::new((size * 0.105).max(2.2_f32), color));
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

pub fn paint_mini_eq(ui: &mut egui::Ui, size: Vec2, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let bar_w = (size.x - 4.0) / 3.0;
    for i in 0..3 {
        let phase = t * 5.0 + i as f32 * 1.4;
        let frac = 0.25 + 0.75 * (0.5 + 0.5 * phase.sin());
        let h = size.y * frac;
        let x = rect.left() + i as f32 * (bar_w + 2.0);
        let r = Rect::from_min_max(Pos2::new(x, rect.bottom() - h), Pos2::new(x + bar_w, rect.bottom()));
        ui.painter().rect_filled(r, CornerRadius::same(1), color);
    }
}
