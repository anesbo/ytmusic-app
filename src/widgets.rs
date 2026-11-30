use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke,
    TextureId, Ui, Vec2,
};

use crate::icons::{icon_button, paint_icon, Icon};
use crate::models::Track;
use crate::theme::{
    blend_color, format_time_ms, paint_app_loader, paint_mini_eq, with_alpha, Palette,
};

/// Draws SDF-masked rounded/circular GPU artwork (zero ugly square corners!).
pub fn paint_artwork(
    painter: &egui::Painter,
    rect: Rect,
    tex: Option<TextureId>,
    round: bool,
    pal: Palette,
) {
    let cr = if round {
        CornerRadius::same((rect.width() * 0.5) as u8)
    } else {
        CornerRadius::same((rect.width() * 0.11).clamp(5.0, 18.0) as u8)
    };
    if let Some(tid) = tex {
        painter.image(
            tid,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(rect, cr, blend_color(pal.card, pal.accent, 0.12));
        paint_icon(painter, rect.shrink(rect.width() * 0.28), Icon::Disc, with_alpha(pal.text_muted, 150));
    }
}

/// Sleek custom thin accent slider (replaces clunky default egui grey sliders everywhere!).
pub fn sleek_slider(ui: &mut Ui, val: &mut f32, range: std::ops::RangeInclusive<f32>, width: f32, pal: Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click_and_drag());
    let min = *range.start();
    let max = *range.end();
    let mut changed = false;

    if (resp.clicked() || resp.dragged()) && max > min {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            *val = min + frac * (max - min);
            changed = true;
        }
    }

    let frac = if max > min { ((*val - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("slh"), resp.hovered() || resp.dragged(), 0.25);
    let track_h = 3.5 + hov * 1.5;
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
    ui.painter().rect_filled(track, CornerRadius::same(3), pal.border_strong);

    let fill_w = track.width() * frac;
    let fill = Rect::from_min_size(track.min, Vec2::new(fill_w, track_h));
    ui.painter().rect_filled(fill, CornerRadius::same(3), pal.accent);

    let thumb_r = 5.0 + hov * 1.8;
    let thumb_x = track.left() + fill_w;
    if hov > 0.05 {
        ui.painter().circle_filled(Pos2::new(thumb_x, track.center().y), thumb_r + 3.0, with_alpha(pal.accent, (65.0 * hov) as u8));
    }
    ui.painter().circle_filled(Pos2::new(thumb_x, track.center().y), thumb_r, Color32::WHITE);

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Centered full-page loading indicator with customizable GPU loader.
pub fn page_loader_center(ui: &mut Ui, loader_style: &str, message: &str, pal: Palette) {
    let avail = ui.available_size();
    let min_h = (avail.y * 0.65).max(280.0);
    ui.allocate_ui_with_layout(
        Vec2::new(avail.x, min_h),
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((min_h * 0.34).max(48.0));
                paint_app_loader(ui, 40.0, loader_style, pal.accent);
                ui.add_space(14.0);
                ui.label(RichText::new(message).size(13.5).color(pal.text_muted));
            });
        },
    );
}

/// Sleek animated pill toggle switch.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, pal: Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let anim = ui.ctx().animate_bool_with_time(resp.id, *on, 0.36);
    let bg = blend_color(
        if pal.is_light { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(54, 57, 72) },
        pal.accent,
        anim,
    );
    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    let knob_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), anim);
    ui.painter().circle_filled(Pos2::new(knob_x, rect.center().y), 8.2, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Sleek glass pill button with optional leading crisp vector icon.
pub fn pill_button(ui: &mut Ui, icon: Option<Icon>, label: &str, active: bool, pal: Palette) -> egui::Response {
    let font = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let icon_space = if icon.is_some() { if label.is_empty() { 16.0 } else { 20.0 } } else { 0.0 };
    let w = galley.size().x + icon_space + 22.0;
    let h = 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("pbh"), resp.hovered(), 0.4);
    let draw_rect = rect.translate(Vec2::new(0.0, -hov * 1.2));

    let fill = if active {
        blend_color(pal.accent, Color32::WHITE, hov * 0.08)
    } else {
        blend_color(pal.card, pal.card_hover, hov)
    };
    let stroke = if active {
        Stroke::new(1.0_f32, blend_color(pal.accent, Color32::WHITE, 0.25))
    } else {
        Stroke::new(1.0_f32, blend_color(pal.border, pal.border_strong, hov))
    };
    let fg = if active { Color32::WHITE } else { pal.text };

    ui.painter().rect(draw_rect, CornerRadius::same(15), fill, stroke, egui::StrokeKind::Inside);

    let mut cx = draw_rect.left() + 11.0;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(Pos2::new(cx + 7.0, draw_rect.center().y), Vec2::splat(14.0));
        paint_icon(ui.painter(), ir, ic, fg);
        cx += 20.0;
    }
    if !label.is_empty() {
        ui.painter().galley(
            Pos2::new(cx, draw_rect.center().y - galley.size().y * 0.5),
            ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), fg),
            fg,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Collapsible Settings Accordion (ALWAYS collapsed by default, crisp vector chevron).
pub fn collapsible_section(
    ui: &mut Ui,
    id_salt: &str,
    icon: Icon,
    title: &str,
    summary: &str,
    pal: Palette,
    add_body: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));

    egui::Frame::NONE
        .fill(pal.panel_glass)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            let (h_rect, h_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
            if h_resp.clicked() {
                open = !open;
                ui.ctx().data_mut(|d| d.insert_temp(id, open));
            }
            if h_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().rect_filled(h_rect, CornerRadius::same(12), with_alpha(Color32::WHITE, 10));
            }
            paint_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(h_rect.left() + 24.0, h_rect.center().y), Vec2::splat(16.0)),
                icon,
                pal.accent,
            );
            ui.painter().text(
                Pos2::new(h_rect.left() + 42.0, h_rect.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::proportional(14.0),
                pal.text,
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(h_rect.right() - 22.0, h_rect.center().y), Vec2::splat(15.0)),
                if open { Icon::ChevronUp } else { Icon::ChevronDown },
                pal.text_muted,
            );
            if !summary.is_empty() {
                ui.painter().text(
                    Pos2::new(h_rect.right() - 42.0, h_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    summary,
                    FontId::proportional(11.5),
                    pal.text_muted,
                );
            }

            if open {
                ui.painter().hline(
                    (h_rect.left() + 14.0)..=(h_rect.right() - 14.0),
                    h_rect.bottom(),
                    Stroke::new(1.0_f32, pal.border),
                );
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(18, 14))
                    .show(ui, |ui| add_body(ui));
            }
        });
}

/// Interactive Liquid Glass Media Card with 0.48s hover lift, Vinyl Sleeve option, cursor glow & spring play FAB!
#[allow(clippy::too_many_arguments)]
pub fn media_card(
    ui: &mut Ui,
    id: Id,
    title: &str,
    subtitle: &str,
    tex: Option<TextureId>,
    round_art: bool,
    vinyl_sleeve: bool,
    width: f32,
    pal: Palette,
) -> bool {
    let art_size = width - 20.0;
    let total_h = art_size + 64.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered(), 0.48);
    let draw_rect = rect.translate(Vec2::new(0.0, -hover_t * 4.0));

    let painter = ui.painter();
    let fill = blend_color(pal.card, pal.card_hover, hover_t);
    let border_col = blend_color(pal.border, with_alpha(pal.accent, 115), hover_t);
    painter.rect(
        draw_rect,
        CornerRadius::same(pal.radius as u8),
        fill,
        Stroke::new(1.0_f32, border_col),
        egui::StrokeKind::Inside,
    );

    // Subtle specular top line
    if !pal.is_light {
        painter.hline(
            (draw_rect.left() + 10.0)..=(draw_rect.right() - 10.0),
            draw_rect.top() + 1.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, (18.0 + hover_t * 20.0) as u8)),
        );
    }

    // Cursor spotlight radial bloom on hover
    if hover_t > 0.02 {
        if let Some(pos) = resp.hover_pos() {
            let clip_p = painter.with_clip_rect(draw_rect);
            clip_p.circle_filled(pos, 72.0, with_alpha(pal.accent, (20.0 * hover_t) as u8));
        }
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(draw_rect.left() + 10.0, draw_rect.top() + 10.0),
        Vec2::splat(art_size),
    );

    // Vinyl Sleeve sliding record effect!
    if vinyl_sleeve && !round_art && hover_t > 0.02 {
        let vc = Pos2::new(art_rect.center().x + hover_t * 20.0, art_rect.center().y);
        let vr = art_size * 0.44;
        painter.circle_filled(vc, vr, Color32::from_rgb(16, 16, 20));
        painter.circle_stroke(vc, vr * 0.72, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)));
        painter.circle_filled(vc, vr * 0.24, pal.accent);
        painter.circle_filled(vc, vr * 0.07, Color32::from_rgb(14, 14, 18));
    }

    paint_artwork(painter, art_rect, tex, round_art, pal);

    // Spring Play FAB rises smoothly on hover
    if hover_t > 0.04 {
        let fab_r = 17.0 * (0.84 + 0.16 * hover_t);
        let fab_c = Pos2::new(art_rect.right() - 22.0, art_rect.bottom() - 22.0 + (1.0 - hover_t) * 9.0);
        painter.circle_filled(fab_c, fab_r + 3.0, with_alpha(pal.accent, (60.0 * hover_t) as u8));
        painter.circle_filled(fab_c, fab_r, with_alpha(pal.accent, (255.0 * hover_t) as u8));
        paint_icon(
            painter,
            Rect::from_center_size(fab_c + Vec2::new(1.0, 0.0), Vec2::splat(16.0)),
            Icon::Play,
            with_alpha(Color32::WHITE, (255.0 * hover_t) as u8),
        );
    }

    let clip = painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 6.0),
        Pos2::new(draw_rect.right() - 10.0, draw_rect.bottom() - 4.0),
    ));
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 16.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(title, 22),
        FontId::proportional(13.5),
        pal.text,
    );
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 36.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(subtitle, 24),
        FontId::proportional(11.8),
        pal.text_muted,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[derive(Clone, Default)]
struct CarouselState {
    offset: f32,
    target: f32,
    dir: f32,
    pause_until: f64,
}

/// Scrollbar-free horizontal carousel with crisp Left/Right vector chevron arrows + gentle auto-scroll!
#[allow(clippy::too_many_arguments)]
pub fn horizontal_carousel(
    ui: &mut Ui,
    id_salt: &str,
    auto_scroll: bool,
    eco_mode: bool,
    pal: Palette,
    content_width: f32,
    row_height: f32,
    add_cards: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let now = ui.input(|i| i.time);
    let dt = ui.input(|i| i.stable_dt).min(0.05);

    let mut st = ui.ctx().data_mut(|d| {
        d.get_temp::<CarouselState>(id).unwrap_or(CarouselState {
            offset: 0.0,
            target: 0.0,
            dir: 1.0,
            pause_until: 0.0,
        })
    });

    let avail_w = ui.available_width().max(200.0);
    let max_scroll = (content_width - avail_w).max(0.0);

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_height), Sense::hover());
    let is_visible = ui.is_rect_visible(outer_rect);
    let pointer_inside = ui.input(|i| i.pointer.hover_pos().map(|p| outer_rect.contains(p)).unwrap_or(false));

    if is_visible && auto_scroll && !eco_mode && max_scroll > 12.0 && !pointer_inside && now >= st.pause_until {
        let speed = 22.0;
        st.target += speed * dt * st.dir;
        if st.target >= max_scroll {
            st.target = max_scroll;
            st.dir = -1.0;
            st.pause_until = now + 1.8;
        } else if st.target <= 0.0 {
            st.target = 0.0;
            st.dir = 1.0;
            st.pause_until = now + 1.8;
        }
        st.offset = st.target;
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    } else if is_visible {
        let diff = st.target - st.offset;
        if diff.abs() > 0.5 {
            st.offset += diff * (dt * 7.5).min(1.0);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        } else {
            st.offset = st.target;
        }
    }

    if !is_visible {
        return;
    }

    st.offset = st.offset.clamp(0.0, max_scroll);
    st.target = st.target.clamp(0.0, max_scroll);

    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                Pos2::new(outer_rect.left() - st.offset, outer_rect.top()),
                Vec2::new(content_width.max(avail_w), row_height),
            ))
            .layout(Layout::left_to_right(Align::TOP)),
    );
    child_ui.set_clip_rect(outer_rect);
    add_cards(&mut child_ui);

    let can_left = st.offset > 4.0;
    let can_right = max_scroll > 6.0 && st.offset < max_scroll - 4.0;
    let step = (avail_w * 0.72).max(220.0);

    for (enabled, is_left) in [(can_left, true), (can_right, false)] {
        if !enabled { continue; }
        let cx = if is_left { outer_rect.left() + 20.0 } else { outer_rect.right() - 20.0 };
        let btn_rect = Rect::from_center_size(Pos2::new(cx, outer_rect.top() + row_height * 0.40), Vec2::splat(36.0));
        let resp = ui.interact(btn_rect, id.with(if is_left { "lbtn" } else { "rbtn" }), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.35);
        let bg = blend_color(Color32::from_rgba_unmultiplied(14, 16, 24, 228), pal.accent, hov);
        let rad = 18.0 + hov * 1.5;
        ui.painter().circle_filled(btn_rect.center(), rad, bg);
        ui.painter().circle_stroke(btn_rect.center(), rad, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)));
        paint_icon(
            ui.painter(),
            Rect::from_center_size(btn_rect.center(), Vec2::splat(18.0)),
            if is_left { Icon::ChevronLeft } else { Icon::ChevronRight },
            Color32::WHITE,
        );
        if resp.clicked() {
            st.target = if is_left { (st.target - step).max(0.0) } else { (st.target + step).min(max_scroll) };
            st.pause_until = now + 4.5;
            ui.ctx().request_repaint();
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(id, st));
}

pub enum TrackRowAction {
    None,
    Play,
    PlayNext,
    AddToQueue,
    Like,
    Download,
    AddToPlaylist,
    StartRadio,
    OpenArtist(String),
    CopyLink,
    MoveTop,
    MoveUp,
    MoveDown,
    Remove,
}

/// Interactive Track Row with crisp vector icons, live 3-bar EQ, and full right-click context menu!
#[allow(clippy::too_many_arguments)]
pub fn track_row(
    ui: &mut Ui,
    id: Id,
    track: &Track,
    tex: Option<TextureId>,
    is_current: bool,
    is_playing: bool,
    compact: bool,
    show_reorder: bool,
    can_up: bool,
    can_down: bool,
    show_remove: bool,
    pal: Palette,
) -> TrackRowAction {
    let mut action = TrackRowAction::None;
    let row_h = if compact { 58.0 } else { 54.0 };
    let avail_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
    let hov_t = ui.ctx().animate_bool_with_time(id.with("rh"), hovered, 0.35);

    let bg = if is_current {
        pal.accent_soft
    } else if hov_t > 0.01 {
        with_alpha(pal.card_hover, (pal.card_hover.a() as f32 * hov_t) as u8)
    } else {
        Color32::TRANSPARENT
    };
    let border = if is_current {
        Stroke::new(1.0_f32, with_alpha(pal.accent, 110))
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, CornerRadius::same(9), bg, border, egui::StrokeKind::Inside);

    let art_sz = if compact { 46.0 } else { 42.0 };
    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.center().y - art_sz * 0.5), Vec2::splat(art_sz));
    paint_artwork(ui.painter(), art_rect, tex, false, pal);

    // Subtle dark play/pause scrim over artwork on hover or current
    if hovered || is_current {
        ui.painter().rect_filled(art_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(0, 0, 0, 125));
        paint_icon(
            ui.painter(),
            art_rect.shrink(12.0),
            if is_current && is_playing { Icon::Pause } else { Icon::Play },
            Color32::WHITE,
        );
    }

    let right_w = if compact { 10.0 } else if show_reorder { 196.0 } else { 215.0 };
    let text_left = art_rect.right() + 12.0;
    let text_right = (rect.right() - right_w).max(text_left + 70.0);

    let mut title_x = text_left;
    if is_current && is_playing {
        let eq_rect = Rect::from_min_size(Pos2::new(title_x, rect.top() + 13.0), Vec2::new(12.0, 12.0));
        let mut eq_ui = ui.new_child(egui::UiBuilder::new().max_rect(eq_rect));
        paint_mini_eq(&mut eq_ui, Vec2::new(12.0, 12.0), pal.accent);
        title_x += 18.0;
    }

    let text_clip = ui.painter().with_clip_rect(Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(text_right, rect.bottom()),
    ));
    text_clip.text(
        Pos2::new(title_x, rect.top() + 19.0),
        egui::Align2::LEFT_CENTER,
        &track.title,
        FontId::proportional(13.5),
        if is_current { pal.accent } else { pal.text },
    );
    let sub = if !compact {
        if let Some(alb) = track.album.as_deref().filter(|a| !a.is_empty()) {
            format!("{} • {alb}", track.artist)
        } else {
            track.artist.clone()
        }
    } else {
        track.artist.clone()
    };
    text_clip.text(
        Pos2::new(text_left, rect.top() + 38.0),
        egui::Align2::LEFT_CENTER,
        sub,
        FontId::proportional(11.8),
        pal.text_muted,
    );

    if !compact {
        let ctrl_rect = Rect::from_min_max(
            Pos2::new(text_right + 4.0, rect.top() + 9.0),
            Pos2::new(rect.right() - 8.0, rect.bottom() - 9.0),
        );
        let mut ctrl_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(ctrl_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        ctrl_ui.spacing_mut().item_spacing.x = 3.0;

        let dur_str = if track.duration_secs > 0 { format_time_ms(track.duration_secs * 1000) } else { "--:--".to_string() };
        ctrl_ui.label(RichText::new(dur_str).size(11.5).monospace().color(pal.text_muted));

        let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
        if show_remove && icon_button(&mut ctrl_ui, Icon::Trash, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Remove").clicked() {
            action = TrackRowAction::Remove;
        }
        if show_reorder {
            if can_down && icon_button(&mut ctrl_ui, Icon::MoveDown, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Move down").clicked() {
                action = TrackRowAction::MoveDown;
            }
            if can_up && icon_button(&mut ctrl_ui, Icon::MoveUp, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Move up").clicked() {
                action = TrackRowAction::MoveUp;
            }
            if can_up && icon_button(&mut ctrl_ui, Icon::MoveTop, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Move to #1 (top)").clicked() {
                action = TrackRowAction::MoveTop;
            }
        } else {
            if can_up && hovered && icon_button(&mut ctrl_ui, Icon::MoveTop, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Move to #1 (top)").clicked() {
                action = TrackRowAction::MoveTop;
            }
            if icon_button(&mut ctrl_ui, Icon::Radio, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Start radio").clicked() {
                action = TrackRowAction::StartRadio;
            }
            if icon_button(&mut ctrl_ui, Icon::Plus, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Add to playlist").clicked() {
                action = TrackRowAction::AddToPlaylist;
            }
            if icon_button(
                &mut ctrl_ui,
                if track.is_downloaded { Icon::Check } else { Icon::Download },
                26.0,
                track.is_downloaded,
                Color32::from_rgb(34, 197, 94),
                pal.text_muted,
                hov_bg,
                if track.is_downloaded { "Downloaded offline" } else { "Download" },
            )
            .clicked()
            {
                action = TrackRowAction::Download;
            }
            let liked = track.like_status.as_deref() == Some("LIKE");
            if icon_button(&mut ctrl_ui, if liked { Icon::HeartFilled } else { Icon::Heart }, 26.0, liked, pal.accent, pal.text_muted, hov_bg, if liked { "Unlike" } else { "Like" }).clicked() {
                action = TrackRowAction::Like;
            }
        }
    }

    // Native Right-Click Context Menu on EVERY track row!
    resp.context_menu(|ui| {
        if ui.button("Play Now").clicked() { action = TrackRowAction::Play; ui.close_menu(); }
        if ui.button("Play Next").clicked() { action = TrackRowAction::PlayNext; ui.close_menu(); }
        if ui.button("Add to Queue").clicked() { action = TrackRowAction::AddToQueue; ui.close_menu(); }
        if ui.button("Start Song Radio").clicked() { action = TrackRowAction::StartRadio; ui.close_menu(); }
        ui.separator();
        if ui.button(if track.like_status.as_deref() == Some("LIKE") { "Remove Like" } else { "Add to Liked Music" }).clicked() {
            action = TrackRowAction::Like; ui.close_menu();
        }
        if ui.button("Add to Playlist...").clicked() { action = TrackRowAction::AddToPlaylist; ui.close_menu(); }
        if ui.button("Download Offline").clicked() { action = TrackRowAction::Download; ui.close_menu(); }
        if can_up && ui.button("Move to #1 (Top)").clicked() { action = TrackRowAction::MoveTop; ui.close_menu(); }
        if let Some(aid) = &track.artist_id {
            if ui.button("Go to Artist").clicked() { action = TrackRowAction::OpenArtist(aid.clone()); ui.close_menu(); }
        }
        ui.separator();
        if ui.button("Copy YouTube Music Link").clicked() { action = TrackRowAction::CopyLink; ui.close_menu(); }
    });

    if matches!(action, TrackRowAction::None) && resp.clicked() {
        action = TrackRowAction::Play;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
