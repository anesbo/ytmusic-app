use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke,
    TextureId, Ui, Vec2,
};

use crate::models::Track;
use crate::theme::{
    blend_color, format_time_ms, paint_app_loader, paint_mini_eq, with_alpha, Palette,
};

/// Draws rounded or circular album artwork (or a crisp music placeholder while loading).
pub fn paint_artwork(
    painter: &egui::Painter,
    rect: Rect,
    tex: Option<TextureId>,
    round: bool,
    radius: f32,
    pal: Palette,
) {
    let cr = if round {
        CornerRadius::same((rect.width() * 0.5) as u8)
    } else {
        CornerRadius::same(radius as u8)
    };
    if let Some(tid) = tex {
        painter.image(
            tid,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        // Subtle inner rim
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, with_alpha(Color32::WHITE, if pal.is_light { 14 } else { 22 })),
            egui::StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(rect, cr, blend_color(pal.card, pal.accent, 0.08));
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "♪",
            FontId::proportional((rect.width() * 0.34).clamp(13.0, 32.0)),
            with_alpha(pal.text_muted, 150),
        );
    }
}

/// Centered full-page loading indicator with the user's chosen customizable loader.
pub fn page_loader_center(ui: &mut Ui, loader_style: &str, message: &str, pal: Palette) {
    let avail = ui.available_size();
    let min_h = (avail.y * 0.65).max(260.0);
    ui.allocate_ui_with_layout(
        Vec2::new(avail.x, min_h),
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((min_h * 0.34).max(40.0));
                paint_app_loader(ui, 38.0, loader_style, pal.accent);
                ui.add_space(12.0);
                ui.label(RichText::new(message).size(13.5).color(pal.text_muted));
            });
        },
    );
}

/// Sleek animated pill toggle switch.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, pal: Palette) -> bool {
    let size = Vec2::new(40.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let anim = ui.ctx().animate_bool_with_time(resp.id, *on, 0.32);
    let bg = blend_color(
        if pal.is_light { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(52, 55, 68) },
        pal.accent,
        anim,
    );
    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    let knob_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), anim);
    ui.painter().circle_filled(Pos2::new(knob_x, rect.center().y), 8.0, Color32::WHITE);
    changed
}

/// Sleek pill button with smooth hover tint.
pub fn pill_button(ui: &mut Ui, label: &str, active: bool, pal: Palette) -> egui::Response {
    let fill = if active { pal.accent } else { pal.card };
    let text_col = if active { Color32::WHITE } else { pal.text };
    let stroke = if active {
        Stroke::new(1.0, pal.accent)
    } else {
        Stroke::new(1.0, pal.border)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(16))
            .min_size(Vec2::new(0.0, 28.0)),
    )
}

/// Collapsible Settings Accordion (always collapsed by default unless clicked!).
pub fn collapsible_section(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    summary: &str,
    pal: Palette,
    add_body: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));

    egui::Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            let header_h = 44.0;
            let (h_rect, h_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), header_h),
                Sense::click(),
            );
            if h_resp.clicked() {
                open = !open;
                ui.ctx().data_mut(|d| d.insert_temp(id, open));
            }
            if h_resp.hovered() {
                ui.painter().rect_filled(h_rect, CornerRadius::same(12), with_alpha(Color32::WHITE, 8));
            }
            ui.painter().text(
                Pos2::new(h_rect.left() + 16.0, h_rect.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                FontId::proportional(14.0),
                pal.text,
            );
            let arrow = if open { "▾" } else { "▸" };
            ui.painter().text(
                Pos2::new(h_rect.right() - 16.0, h_rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("{summary}   {arrow}"),
                FontId::proportional(12.0),
                pal.text_muted,
            );

            if open {
                ui.painter().hline(
                    h_rect.left() + 14.0..=h_rect.right() - 14.0,
                    h_rect.bottom(),
                    Stroke::new(1.0, pal.border),
                );
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        add_body(ui);
                    });
            }
        });
}

/// Interactive Glass Media Card with 0.5s hover lift, cursor radial glow & spring play FAB!
pub fn media_card(
    ui: &mut Ui,
    id: Id,
    title: &str,
    subtitle: &str,
    tex: Option<TextureId>,
    round_art: bool,
    width: f32,
    pal: Palette,
) -> bool {
    let art_size = width - 20.0;
    let total_h = art_size + 62.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered(), 0.45);
    let lift = hover_t * 3.5;
    let draw_rect = rect.translate(Vec2::new(0.0, -lift));

    let painter = ui.painter();
    let fill = blend_color(pal.card, pal.card_hover, hover_t);
    let border_col = blend_color(pal.border, with_alpha(pal.accent, 110), hover_t);
    painter.rect(
        draw_rect,
        CornerRadius::same(pal.radius as u8),
        fill,
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    // Subtle cursor spotlight glow on hover
    if hover_t > 0.02 {
        if let Some(pos) = resp.hover_pos() {
            painter.circle_filled(
                pos,
                64.0,
                with_alpha(pal.accent, (22.0 * hover_t) as u8),
            );
        }
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(draw_rect.left() + 10.0, draw_rect.top() + 10.0),
        Vec2::splat(art_size),
    );
    paint_artwork(painter, art_rect, tex, round_art, (pal.radius - 3.0).max(6.0), pal);

    // Floating Play FAB smoothly rises on hover
    if hover_t > 0.05 {
        let fab_r = 16.0 * (0.85 + 0.15 * hover_t);
        let fab_c = Pos2::new(
            art_rect.right() - 22.0,
            art_rect.bottom() - 22.0 + (1.0 - hover_t) * 8.0,
        );
        painter.circle_filled(fab_c, fab_r, with_alpha(pal.accent, (255.0 * hover_t) as u8));
        let tri = vec![
            Pos2::new(fab_c.x - 4.0, fab_c.y - 5.5),
            Pos2::new(fab_c.x + 6.0, fab_c.y),
            Pos2::new(fab_c.x - 4.0, fab_c.y + 5.5),
        ];
        painter.add(egui::Shape::convex_polygon(tri, with_alpha(Color32::WHITE, (255.0 * hover_t) as u8), Stroke::NONE));
    }

    // Truncated title & subtitle
    let clip = painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 6.0),
        Pos2::new(draw_rect.right() - 10.0, draw_rect.bottom() - 4.0),
    ));
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 14.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(title, 22),
        FontId::proportional(13.0),
        pal.text,
    );
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 34.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(subtitle, 24),
        FontId::proportional(11.5),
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

/// Scrollbar-free horizontal carousel with floating Left/Right glass arrows + optional gentle auto-scroll!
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

    let (outer_rect, outer_resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_height), Sense::hover());
    let pointer_inside = ui.input(|i| i.pointer.hover_pos().map(|p| outer_rect.contains(p)).unwrap_or(false));

    // Gentle auto-scroll when enabled, not hovered, not eco mode, and scrollable
    if auto_scroll && !eco_mode && max_scroll > 12.0 && !pointer_inside && now >= st.pause_until {
        let speed = 22.0; // calm px/sec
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
        ui.ctx().request_repaint();
    } else {
        // Smooth exponential glide toward arrow target (~0.45s settle)
        let diff = st.target - st.offset;
        if diff.abs() > 0.5 {
            st.offset += diff * (dt * 7.5).min(1.0);
            ui.ctx().request_repaint();
        } else {
            st.offset = st.target;
        }
    }

    st.offset = st.offset.clamp(0.0, max_scroll);
    st.target = st.target.clamp(0.0, max_scroll);

    // Draw cards clipped inside outer_rect shifted by -st.offset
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

    // Floating Left / Right glass chevron arrow buttons (no bottom scrollbar!)
    let can_left = st.offset > 4.0;
    let can_right = max_scroll > 6.0 && st.offset < max_scroll - 4.0;
    let step = (avail_w * 0.72).max(220.0);

    if can_left {
        let btn_rect = Rect::from_center_size(
            Pos2::new(outer_rect.left() + 20.0, outer_rect.top() + row_height * 0.42),
            Vec2::splat(34.0),
        );
        let resp = ui.interact(btn_rect, id.with("left_btn"), Sense::click());
        let bg = if resp.hovered() { pal.accent } else { Color32::from_rgba_unmultiplied(14, 16, 24, 224) };
        ui.painter().circle_filled(btn_rect.center(), 17.0, bg);
        ui.painter().circle_stroke(btn_rect.center(), 17.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45)));
        ui.painter().text(btn_rect.center(), egui::Align2::CENTER_CENTER, "‹", FontId::proportional(20.0), Color32::WHITE);
        if resp.clicked() {
            st.target = (st.target - step).max(0.0);
            st.pause_until = now + 4.5;
            ui.ctx().request_repaint();
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    if can_right {
        let btn_rect = Rect::from_center_size(
            Pos2::new(outer_rect.right() - 20.0, outer_rect.top() + row_height * 0.42),
            Vec2::splat(34.0),
        );
        let resp = ui.interact(btn_rect, id.with("right_btn"), Sense::click());
        let bg = if resp.hovered() { pal.accent } else { Color32::from_rgba_unmultiplied(14, 16, 24, 224) };
        ui.painter().circle_filled(btn_rect.center(), 17.0, bg);
        ui.painter().circle_stroke(btn_rect.center(), 17.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45)));
        ui.painter().text(btn_rect.center(), egui::Align2::CENTER_CENTER, "›", FontId::proportional(20.0), Color32::WHITE);
        if resp.clicked() {
            st.target = (st.target + step).min(max_scroll);
            st.pause_until = now + 4.5;
            ui.ctx().request_repaint();
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    let _ = outer_resp;
    ui.ctx().data_mut(|d| d.insert_temp(id, st));
}

pub enum TrackRowAction {
    None,
    Play,
    Like,
    Download,
    AddToPlaylist,
    StartRadio,
    MoveTop,
    MoveUp,
    MoveDown,
    Remove,
}

/// Interactive Track Row with live animated 3-bar EQ on active track & action buttons.
#[allow(clippy::too_many_arguments)]
pub fn track_row(
    ui: &mut Ui,
    id: Id,
    track: &Track,
    tex: Option<TextureId>,
    is_current: bool,
    is_playing: bool,
    show_reorder: bool,
    can_up: bool,
    can_down: bool,
    show_remove: bool,
    pal: Palette,
) -> TrackRowAction {
    let mut action = TrackRowAction::None;
    let row_h = 54.0;
    let avail_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);

    let bg = if is_current {
        pal.accent_soft
    } else if hovered {
        pal.card_hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if is_current {
        Stroke::new(1.0, with_alpha(pal.accent, 100))
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, CornerRadius::same(8), bg, border, egui::StrokeKind::Inside);

    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 6.0), Vec2::splat(42.0));
    paint_artwork(ui.painter(), art_rect, tex, false, 6.0, pal);

    // Reserve right side for buttons + duration
    let right_w = if show_reorder { 210.0 } else { 190.0 };
    let text_left = art_rect.right() + 12.0;
    let text_right = (rect.right() - right_w).max(text_left + 80.0);

    // Title + live EQ
    let mut title_x = text_left;
    if is_current && is_playing {
        let eq_rect = Rect::from_min_size(Pos2::new(title_x, rect.top() + 12.0), Vec2::new(12.0, 12.0));
        let mut eq_ui = ui.new_child(egui::UiBuilder::new().max_rect(eq_rect));
        paint_mini_eq(&mut eq_ui, Vec2::new(12.0, 12.0), pal.accent);
        title_x += 18.0;
    }

    let text_clip = ui.painter().with_clip_rect(Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(text_right, rect.bottom()),
    ));
    text_clip.text(
        Pos2::new(title_x, rect.top() + 18.0),
        egui::Align2::LEFT_CENTER,
        &track.title,
        FontId::proportional(13.5),
        if is_current { pal.accent } else { pal.text },
    );
    let sub = if let Some(alb) = track.album.as_deref().filter(|a| !a.is_empty()) {
        format!("{} • {alb}", track.artist)
    } else {
        track.artist.clone()
    };
    text_clip.text(
        Pos2::new(text_left, rect.top() + 37.0),
        egui::Align2::LEFT_CENTER,
        sub,
        FontId::proportional(11.8),
        pal.text_muted,
    );

    // Right action controls
    let ctrl_rect = Rect::from_min_max(
        Pos2::new(text_right + 4.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 10.0),
    );
    let mut ctrl_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(ctrl_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    ctrl_ui.spacing_mut().item_spacing.x = 4.0;

    let dur_str = if track.duration_secs > 0 {
        format_time_ms(track.duration_secs * 1000)
    } else {
        "--:--".to_string()
    };
    ctrl_ui.label(RichText::new(dur_str).size(11.5).monospace().color(pal.text_muted));

    if show_remove {
        if small_icon_btn(&mut ctrl_ui, "✕", false, "Remove from playlist", pal) {
            action = TrackRowAction::Remove;
        }
    }
    if show_reorder {
        if can_down && small_icon_btn(&mut ctrl_ui, "↓", false, "Move down", pal) {
            action = TrackRowAction::MoveDown;
        }
        if can_up && small_icon_btn(&mut ctrl_ui, "↑", false, "Move up", pal) {
            action = TrackRowAction::MoveUp;
        }
        if can_up && small_icon_btn(&mut ctrl_ui, "⤒", false, "Move to #1 (top)", pal) {
            action = TrackRowAction::MoveTop;
        }
    } else {
        if can_up && hovered && small_icon_btn(&mut ctrl_ui, "⤒", false, "Move to #1 (top)", pal) {
            action = TrackRowAction::MoveTop;
        }
        if small_icon_btn(&mut ctrl_ui, "◎", false, "Start radio", pal) {
            action = TrackRowAction::StartRadio;
        }
        if small_icon_btn(&mut ctrl_ui, "+", false, "Add to playlist", pal) {
            action = TrackRowAction::AddToPlaylist;
        }
        if small_icon_btn(
            &mut ctrl_ui,
            if track.is_downloaded { "✓" } else { "⬇" },
            track.is_downloaded,
            if track.is_downloaded { "Downloaded offline" } else { "Download track" },
            pal,
        ) {
            action = TrackRowAction::Download;
        }
        let liked = track.like_status.as_deref() == Some("LIKE");
        if small_icon_btn(&mut ctrl_ui, if liked { "♥" } else { "♡" }, liked, if liked { "Unlike" } else { "Like" }, pal) {
            action = TrackRowAction::Like;
        }
    }

    let _ = id;
    if matches!(action, TrackRowAction::None) && resp.clicked() {
        action = TrackRowAction::Play;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action
}

pub fn small_icon_btn(ui: &mut Ui, icon: &str, active: bool, tooltip: &str, pal: Palette) -> bool {
    let col = if active { pal.accent } else { pal.text_muted };
    let resp = ui
        .add(
            egui::Button::new(RichText::new(icon).size(13.0).color(col))
                .fill(if active { pal.accent_soft } else { Color32::TRANSPARENT })
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(26.0, 26.0)),
        )
        .on_hover_text(tooltip);
    resp.clicked()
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
