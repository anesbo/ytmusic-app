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

/// Spacious styled search input with leading magnifying glass icon and clear button.
pub fn styled_search_input(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    width: f32,
    pal: Palette,
) -> egui::Response {
    let mut text_resp: Option<egui::Response> = None;
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
    let fr = egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border_strong))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.set_min_height(24.0);
            ui.horizontal_centered(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                paint_icon(ui.painter(), ir, Icon::Search, pal.text_muted);
                let te = ui.add(
                    egui::TextEdit::singleline(value)
                        .frame(false)
                        .hint_text(hint)
                        .font(FontId::proportional(13.0))
                        .desired_width((width - 54.0).max(120.0)),
                );
                if !value.is_empty()
                    && icon_button(ui, Icon::Close, 20.0, false, pal.accent, pal.text_muted, hov_bg, "Clear").clicked()
                {
                    value.clear();
                }
                text_resp = Some(te);
            });
        });
    if let Some(r) = text_resp {
        if r.has_focus() {
            ui.painter().rect_stroke(
                fr.response.rect,
                CornerRadius::same(10),
                Stroke::new(1.5_f32, pal.accent),
                egui::StrokeKind::Inside,
            );
        }
        r
    } else {
        fr.response
    }
}

/// Interactive Studio Media Card with silky cubic-eased hover elevation, clean vignette & rising Play FAB!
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
    let total_h = art_size + 66.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::click());
    let parent_clip = ui.clip_rect();
    if !parent_clip.intersects(rect) {
        return false;
    }

    let raw_h = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered(), 0.28);
    let ease = 1.0 - (1.0 - raw_h).powi(3);
    let draw_rect = rect.translate(Vec2::new(0.0, -ease * 3.0));

    let painter = ui.painter().with_clip_rect(parent_clip);
    let fill = blend_color(pal.card, pal.card_hover, ease);
    let border_col = blend_color(pal.border, blend_color(pal.border_strong, pal.accent, 0.55), ease);
    painter.rect(
        draw_rect,
        CornerRadius::same(pal.radius as u8),
        fill,
        Stroke::new(1.0_f32, border_col),
        egui::StrokeKind::Inside,
    );

    let art_rect = Rect::from_min_size(
        Pos2::new(draw_rect.left() + 10.0, draw_rect.top() + 10.0),
        Vec2::splat(art_size),
    );

    // Optional Vinyl Sleeve sliding record effect (strictly clipped inside card!)
    if vinyl_sleeve && !round_art && ease > 0.02 {
        let vclip = painter.with_clip_rect(draw_rect.intersect(parent_clip));
        let vc = Pos2::new(art_rect.center().x + ease * 16.0, art_rect.center().y);
        let vr = art_size * 0.43;
        vclip.circle_filled(vc, vr, Color32::from_rgb(16, 16, 20));
        vclip.circle_stroke(vc, vr * 0.72, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)));
        vclip.circle_filled(vc, vr * 0.24, pal.accent);
        vclip.circle_filled(vc, vr * 0.07, Color32::from_rgb(14, 14, 18));
    }

    paint_artwork(&painter, art_rect, tex, round_art, pal);

    // Clean hover scrim + smoothly rising Play FAB
    if ease > 0.03 {
        let cr = if round_art {
            CornerRadius::same((art_size * 0.5) as u8)
        } else {
            CornerRadius::same((art_size * 0.11).clamp(5.0, 18.0) as u8)
        };
        painter.rect_filled(art_rect, cr, Color32::from_rgba_unmultiplied(0, 0, 0, (48.0 * ease) as u8));

        let fab_r = 18.0 * (0.86 + 0.14 * ease);
        let fab_c = Pos2::new(art_rect.right() - 23.0, art_rect.bottom() - 23.0 + (1.0 - ease) * 10.0);
        painter.circle_filled(fab_c + Vec2::new(0.0, 2.0), fab_r + 1.0, Color32::from_rgba_unmultiplied(0, 0, 0, (95.0 * ease) as u8));
        painter.circle_filled(fab_c, fab_r, with_alpha(pal.accent, (255.0 * ease) as u8));
        paint_icon(
            &painter,
            Rect::from_center_size(fab_c + Vec2::new(1.2, 0.0), Vec2::splat(16.0)),
            Icon::Play,
            with_alpha(Color32::WHITE, (255.0 * ease) as u8),
        );
    }

    let text_rect = Rect::from_min_max(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 8.0),
        Pos2::new(draw_rect.right() - 10.0, draw_rect.bottom() - 6.0),
    );
    let clip = painter.with_clip_rect(text_rect.intersect(parent_clip));
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 18.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(title, 22),
        FontId::proportional(13.5),
        pal.text,
    );
    clip.text(
        Pos2::new(draw_rect.left() + 10.0, art_rect.bottom() + 38.0),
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
    let is_focused = ui.ctx().input(|i| i.focused);
    let pointer_inside = ui.input(|i| i.pointer.hover_pos().map(|p| outer_rect.contains(p)).unwrap_or(false));

    if is_visible && is_focused && auto_scroll && !eco_mode && max_scroll > 12.0 && !pointer_inside && now >= st.pause_until {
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
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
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

    let parent_clip = ui.clip_rect();
    let carousel_clip = outer_rect.intersect(parent_clip);
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                Pos2::new(outer_rect.left() - st.offset, outer_rect.top()),
                Vec2::new(content_width.max(avail_w), row_height),
            ))
            .layout(Layout::left_to_right(Align::TOP)),
    );
    child_ui.set_clip_rect(carousel_clip);
    add_cards(&mut child_ui);

    let can_left = st.offset > 4.0;
    let can_right = max_scroll > 6.0 && st.offset < max_scroll - 4.0;
    let step = (avail_w * 0.72).max(220.0);

    for (enabled, is_left) in [(can_left, true), (can_right, false)] {
        if !enabled { continue; }
        let cx = if is_left { outer_rect.left() + 20.0 } else { outer_rect.right() - 20.0 };
        let btn_rect = Rect::from_center_size(Pos2::new(cx, outer_rect.top() + row_height * 0.40), Vec2::splat(36.0));
        if !parent_clip.contains_rect(btn_rect) {
            continue;
        }
        let resp = ui.interact(btn_rect, id.with(if is_left { "lbtn" } else { "rbtn" }), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.25);
        let bg = blend_color(Color32::from_rgba_unmultiplied(16, 18, 26, 238), pal.accent, hov);
        let rad = 18.0 + hov * 1.2;
        let ap = ui.painter().with_clip_rect(parent_clip);
        ap.circle_filled(btn_rect.center(), rad, bg);
        ap.circle_stroke(btn_rect.center(), rad, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)));
        paint_icon(
            &ap,
            Rect::from_center_size(btn_rect.center(), Vec2::splat(18.0)),
            if is_left { Icon::ChevronLeft } else { Icon::ChevronRight },
            Color32::WHITE,
        );
        if resp.clicked() {
            st.target = if is_left { (st.target - step).max(0.0) } else { (st.target + step).min(max_scroll) };
            st.pause_until = now + 4.5;
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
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
    is_downloaded: bool,
    compact: bool,
    show_reorder: bool,
    can_up: bool,
    can_down: bool,
    show_remove: bool,
    pal: Palette,
) -> TrackRowAction {
    let mut action = TrackRowAction::None;
    let row_h = if compact { 58.0 } else { 56.0 };
    let avail_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    let parent_clip = ui.clip_rect();
    if !parent_clip.intersects(rect) {
        return TrackRowAction::None;
    }
    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
    let raw_h = ui.ctx().animate_bool_with_time(id.with("rh"), hovered, 0.24);
    let hov_t = 1.0 - (1.0 - raw_h).powi(3);

    let bg = if is_current {
        pal.accent_soft
    } else if hov_t > 0.01 {
        with_alpha(pal.card_hover, (240.0 * hov_t) as u8)
    } else {
        Color32::TRANSPARENT
    };
    let border = if is_current {
        Stroke::new(1.0_f32, with_alpha(pal.accent, 110))
    } else if hov_t > 0.05 {
        Stroke::new(1.0_f32, with_alpha(pal.border_strong, (180.0 * hov_t) as u8))
    } else {
        Stroke::NONE
    };
    let rp = ui.painter().with_clip_rect(parent_clip);
    rp.rect(rect, CornerRadius::same(9), bg, border, egui::StrokeKind::Inside);

    if is_current || hov_t > 0.05 {
        let bar_a = if is_current { 255 } else { (160.0 * hov_t) as u8 };
        let bar_h = if is_current { 24.0 } else { 18.0 * hov_t };
        rp.rect_filled(
            Rect::from_center_size(Pos2::new(rect.left() + 3.0, rect.center().y), Vec2::new(3.0, bar_h)),
            CornerRadius::same(2),
            with_alpha(pal.accent, bar_a),
        );
    }

    let art_sz = if compact { 44.0 } else { 42.0 };
    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.center().y - art_sz * 0.5), Vec2::splat(art_sz));
    paint_artwork(&rp, art_rect, tex, false, pal);

    // Smooth dark play/pause scrim over artwork on hover or current
    let scrim_t = if is_current { 1.0 } else { hov_t };
    if scrim_t > 0.04 {
        rp.rect_filled(art_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(0, 0, 0, (135.0 * scrim_t) as u8));
        paint_icon(
            &rp,
            art_rect.shrink(11.5),
            if is_current && is_playing { Icon::Pause } else { Icon::Play },
            with_alpha(Color32::WHITE, (255.0 * scrim_t) as u8),
        );
    }

    let right_w = if compact { 12.0 } else if show_reorder { 196.0 } else { 218.0 };
    let text_left = art_rect.right() + 12.0;
    let text_right = (rect.right() - right_w).max(text_left + 70.0);

    let mut title_x = text_left;
    if is_current && is_playing {
        let eq_rect = Rect::from_min_size(Pos2::new(title_x, rect.top() + 14.0), Vec2::new(12.0, 12.0));
        let mut eq_ui = ui.new_child(egui::UiBuilder::new().max_rect(eq_rect));
        eq_ui.set_clip_rect(eq_rect.intersect(parent_clip));
        paint_mini_eq(&mut eq_ui, Vec2::new(12.0, 12.0), pal.accent);
        title_x += 18.0;
    }

    let text_clip = rp.with_clip_rect(
        Rect::from_min_max(
            Pos2::new(text_left, rect.top()),
            Pos2::new(text_right, rect.bottom()),
        )
        .intersect(parent_clip),
    );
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
    let mut sub_x = text_left;
    if is_downloaded {
        // Crisp small emerald circle with downward arrow (offline downloaded indicator!)
        let badge_c = Pos2::new(sub_x + 6.5, rect.top() + 38.0);
        let dl_green = Color32::from_rgb(34, 197, 94);
        text_clip.circle_filled(badge_c, 6.2, dl_green);
        // Downward arrow shaft + arrowhead
        text_clip.line_segment(
            [Pos2::new(badge_c.x, badge_c.y - 3.2), Pos2::new(badge_c.x, badge_c.y + 2.6)],
            Stroke::new(1.5_f32, Color32::from_rgb(10, 14, 16)),
        );
        text_clip.line_segment(
            [Pos2::new(badge_c.x - 2.6, badge_c.y + 0.4), Pos2::new(badge_c.x, badge_c.y + 3.0)],
            Stroke::new(1.5_f32, Color32::from_rgb(10, 14, 16)),
        );
        text_clip.line_segment(
            [Pos2::new(badge_c.x + 2.6, badge_c.y + 0.4), Pos2::new(badge_c.x, badge_c.y + 3.0)],
            Stroke::new(1.5_f32, Color32::from_rgb(10, 14, 16)),
        );
        sub_x += 17.5;
    }
    text_clip.text(
        Pos2::new(sub_x, rect.top() + 38.0),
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
                if is_downloaded { Icon::Check } else { Icon::Download },
                26.0,
                is_downloaded,
                Color32::from_rgb(34, 197, 94),
                pal.text_muted,
                hov_bg,
                if is_downloaded { "Already downloaded offline" } else { "Download" },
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

/// Paints a crisp pure-vector playhead point/thumb shape (`circle`, `pill`, `diamond`, `heart`, `star`, `note`, `none`).
pub fn paint_progress_thumb(
    painter: &egui::Painter,
    center: Pos2,
    shape: &str,
    scale: f32,
    pal: Palette,
) {
    let s = scale.clamp(0.6, 1.5);
    let outline_dark = Color32::from_rgba_unmultiplied(10, 12, 18, 210);
    match shape {
        "none" => {}
        "pill" => {
            let w = 4.2 * s;
            let h = 13.5 * s;
            let r = Rect::from_center_size(center, Vec2::new(w, h));
            painter.rect_filled(r.expand(1.2), CornerRadius::same(4), with_alpha(pal.accent, 110));
            painter.rect(
                r,
                CornerRadius::same(3),
                Color32::WHITE,
                Stroke::new(1.0_f32, pal.accent),
                egui::StrokeKind::Outside,
            );
        }
        "diamond" => {
            let r = 6.2 * s;
            let pts = vec![
                Pos2::new(center.x, center.y - r),
                Pos2::new(center.x + r, center.y),
                Pos2::new(center.x, center.y + r),
                Pos2::new(center.x - r, center.y),
            ];
            painter.add(egui::Shape::convex_polygon(
                pts,
                Color32::WHITE,
                Stroke::new(1.6_f32, pal.accent),
            ));
        }
        "heart" => {
            let sc = 0.44 * s;
            let mut pts = Vec::with_capacity(28);
            for i in 0..28 {
                let t = (i as f32 / 28.0) * std::f32::consts::TAU;
                let x = 16.0 * t.sin().powi(3);
                let y = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                pts.push(Pos2::new(center.x + x * sc, center.y + y * sc - 0.5 * s));
            }
            // Fan-triangulate from the interior center so the top cleft renders razor-sharp!
            let hub = Pos2::new(center.x, center.y + 1.0 * s);
            for i in 0..pts.len() {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                painter.add(egui::Shape::convex_polygon(vec![hub, a, b], pal.accent, Stroke::NONE));
            }
            let mut closed = pts;
            if let Some(&first) = closed.first() {
                closed.push(first);
            }
            painter.add(egui::Shape::line(closed, Stroke::new(1.35_f32, Color32::WHITE)));
        }
        "star" => {
            let r_out = 7.4 * s;
            let r_in = 2.7 * s;
            let mut pts = Vec::with_capacity(8);
            for i in 0..8 {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::FRAC_PI_4;
                let rad = if i % 2 == 0 { r_out } else { r_in };
                pts.push(Pos2::new(center.x + ang.cos() * rad, center.y + ang.sin() * rad));
            }
            // Draw filled star as 4 crisp triangles from center so concave geometry renders perfectly!
            for i in 0..8 {
                let a = pts[i];
                let b = pts[(i + 1) % 8];
                painter.add(egui::Shape::convex_polygon(
                    vec![center, a, b],
                    Color32::WHITE,
                    Stroke::NONE,
                ));
            }
            let mut closed = pts;
            if let Some(&first) = closed.first() {
                closed.push(first);
            }
            painter.add(egui::Shape::line(closed, Stroke::new(1.2_f32, pal.accent)));
        }
        "note" => {
            let head = Pos2::new(center.x - 2.2 * s, center.y + 3.2 * s);
            let stem_top = Pos2::new(head.x + 2.6 * s, center.y - 6.0 * s);
            let flag_end = Pos2::new(stem_top.x + 4.4 * s, stem_top.y + 3.2 * s);
            painter.circle_filled(head, 3.6 * s, outline_dark);
            painter.line_segment([Pos2::new(head.x + 2.6 * s, head.y), stem_top], Stroke::new(3.0_f32 * s, outline_dark));
            painter.line_segment([stem_top, flag_end], Stroke::new(3.0_f32 * s, outline_dark));
            painter.circle_filled(head, 2.8 * s, pal.accent);
            painter.circle_stroke(head, 2.8 * s, Stroke::new(1.1_f32, Color32::WHITE));
            painter.line_segment([Pos2::new(head.x + 2.4 * s, head.y), stem_top], Stroke::new(1.7_f32 * s, Color32::WHITE));
            painter.line_segment([stem_top, flag_end], Stroke::new(1.8_f32 * s, Color32::WHITE));
        }
        _ => {
            // Classic Dot
            let r = 5.2 * s;
            painter.circle_filled(center, r + 1.8, with_alpha(pal.accent, 95));
            painter.circle_filled(center, r, Color32::WHITE);
        }
    }
}

/// Paints a customizable song progress bar (`line` | `wavy` | `waveform` | `dots` | `capsule` | `segmented`)
/// with SponsorBlock / A-B loop / Bookmark markers and custom vector playhead thumb shapes!
#[allow(clippy::too_many_arguments)]
pub fn paint_custom_seekbar(
    ui: &mut Ui,
    rect: Rect,
    progress: f32,
    buffered_ratio: f32,
    hover_ratio: Option<f32>,
    hov_anim: f32,
    is_playing: bool,
    eco_mode: bool,
    style: &str,
    thumb_shape: &str,
    thumb_always: bool,
    waveform_peaks: Option<&[f32]>,
    dur_ms: u64,
    ab_loop: (Option<u64>, Option<u64>),
    bookmarks: &[crate::models::TrackBookmark],
    sponsor_segs: &[crate::models::SponsorSegment],
    pal: Palette,
) {
    let progress = progress.clamp(0.0, 1.0);
    let buffered = buffered_ratio.clamp(0.0, 1.0);
    let p = ui.painter();
    let cy = rect.center().y;
    let play_x = rect.left() + rect.width() * progress;
    let effective_style = if style == "waveform" && waveform_peaks.map(|w| w.len() >= 16).unwrap_or(false) {
        "waveform"
    } else if style == "waveform" {
        "line"
    } else {
        style
    };

    // Optional marker backdrop for SponsorBlock & A-B Loop
    let draw_overlays_bar = |p: &egui::Painter, bar_r: Rect, alpha_mul: f32| {
        if dur_ms > 0 {
            for seg in sponsor_segs {
                let sx = bar_r.left() + bar_r.width() * ((seg.start_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                let ex = bar_r.left() + bar_r.width() * ((seg.end_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(sx, bar_r.top()), Pos2::new(ex.max(sx + 3.0), bar_r.bottom())),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(34, 197, 94, (175.0 * alpha_mul) as u8),
                );
            }
            if let Some(a) = ab_loop.0 {
                let a_x = bar_r.left() + bar_r.width() * (a as f32 / dur_ms as f32).clamp(0.0, 1.0);
                let b_x = ab_loop.1.map(|b| bar_r.left() + bar_r.width() * (b as f32 / dur_ms as f32).clamp(0.0, 1.0)).unwrap_or(a_x + 4.0);
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(a_x, bar_r.top() - 1.0), Pos2::new(b_x.max(a_x + 3.0), bar_r.bottom() + 1.0)),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(56, 189, 248, (195.0 * alpha_mul) as u8),
                );
            }
        }
    };

    match effective_style {
        "waveform" => {
            if let Some(peaks) = waveform_peaks {
                draw_overlays_bar(p, rect, 0.34);
                let n = peaks.len();
                let step = rect.width() / n as f32;
                let bw = (step - 1.5).clamp(1.6, 5.0);
                let max_h = (rect.height() - 2.0).max(8.0);
                for (i, &pk) in peaks.iter().enumerate() {
                    let r = (i as f32 + 0.5) / n as f32;
                    let h = (pk.clamp(0.08, 1.0) * max_h).max(2.5);
                    let x = rect.left() + i as f32 * step + (step - bw) * 0.5;
                    let br = Rect::from_min_size(Pos2::new(x, cy - h * 0.5), Vec2::new(bw, h));
                    let in_hover_preview = hover_ratio
                        .map(|hr| (r > progress && r <= hr) || (r < progress && r >= hr))
                        .unwrap_or(false);
                    let col = if in_hover_preview {
                        blend_color(pal.accent, Color32::WHITE, 0.35)
                    } else if r <= progress {
                        pal.accent
                    } else if buffered > 0.0 && r <= buffered {
                        with_alpha(pal.text_muted, 118)
                    } else {
                        with_alpha(pal.text_muted, 58)
                    };
                    p.rect_filled(br, CornerRadius::same(1), col);
                }
                p.line_segment(
                    [Pos2::new(play_x, rect.top()), Pos2::new(play_x, rect.bottom())],
                    Stroke::new(1.6_f32 + hov_anim * 0.6, with_alpha(Color32::WHITE, 210)),
                );
            }
        }
        "wavy" => {
            let track_h = 3.2 + hov_anim * 1.0;
            // Straight unplayed remainder right of playhead
            if play_x < rect.right() - 1.0 {
                let unp = Rect::from_min_max(
                    Pos2::new(play_x, cy - track_h * 0.5),
                    Pos2::new(rect.right(), cy + track_h * 0.5),
                );
                p.rect_filled(unp, CornerRadius::same(2), pal.border_strong);
                let buf_x = rect.left() + rect.width() * buffered;
                if buf_x > play_x + 1.0 {
                    p.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(play_x, cy - track_h * 0.5),
                            Pos2::new(buf_x.min(rect.right()), cy + track_h * 0.5),
                        ),
                        CornerRadius::same(2),
                        with_alpha(Color32::WHITE, 52),
                    );
                }
            }
            let overlay_r = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h + 2.0));
            draw_overlays_bar(p, overlay_r, 0.7);

            // Animated Material You sine-wave squiggle on played portion!
            let played_w = (play_x - rect.left()).max(0.0);
            if played_w > 1.5 {
                let amp_target = if is_playing && !eco_mode { 3.5 + hov_anim * 0.8 } else { 0.0 };
                let wave_amp = ui.ctx().animate_value_with_time(
                    ui.id().with(("wavy_amp", rect.left().to_bits())),
                    amp_target,
                    0.35,
                );
                let time = ui.input(|i| i.time) as f32;
                let phase = if is_playing && !eco_mode { -time * 5.2 } else { 0.0 };
                let freq = 0.28_f32; // ~22px wavelength
                let step = 2.4_f32;
                let count = ((played_w / step).ceil() as usize).max(2);
                let mut pts = Vec::with_capacity(count + 1);
                for i in 0..=count {
                    let dx = (i as f32 * step).min(played_w);
                    let x = rect.left() + dx;
                    // Smooth taper near endpoints so wave joins edge & thumb cleanly
                    let edge_taper = (dx / 10.0).min(1.0) * ((played_w - dx) / 10.0).min(1.0);
                    let y = cy + (dx * freq + phase).sin() * wave_amp * edge_taper;
                    pts.push(Pos2::new(x, y));
                }
                p.add(egui::Shape::line(pts, Stroke::new(3.0_f32 + hov_anim * 0.9, pal.accent)));
                if is_playing && !eco_mode && ui.is_rect_visible(rect) {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                }
            }
        }
        "dots" => {
            let step = 10.5_f32;
            let count = ((rect.width() / step).floor() as usize).max(6);
            let actual_step = rect.width() / count as f32;
            let overlay_r = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 5.0));
            draw_overlays_bar(p, overlay_r, 0.55);
            for i in 0..count {
                let r = (i as f32 + 0.5) / count as f32;
                let cx = rect.left() + (i as f32 + 0.5) * actual_step;
                let near_hover = hover_ratio
                    .map(|hr| (1.0 - ((r - hr).abs() * 14.0).min(1.0)).max(0.0))
                    .unwrap_or(0.0);
                let in_preview = hover_ratio
                    .map(|hr| (r > progress && r <= hr) || (r < progress && r >= hr))
                    .unwrap_or(false);
                let rad = (if r <= progress { 2.7 } else { 2.0 }) + hov_anim * 0.5 + near_hover * 1.3;
                let col = if in_preview {
                    blend_color(pal.accent, Color32::WHITE, 0.35)
                } else if r <= progress {
                    pal.accent
                } else if buffered > 0.0 && r <= buffered {
                    with_alpha(pal.text_muted, 130)
                } else {
                    with_alpha(pal.text_muted, 65)
                };
                p.circle_filled(Pos2::new(cx, cy), rad, col);
            }
        }
        "capsule" => {
            let track_h = 7.5 + hov_anim * 2.0;
            let bar_r = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
            let rad = (track_h * 0.5).ceil() as u8;
            p.rect_filled(bar_r, CornerRadius::same(rad), pal.border_strong);
            if buffered > 0.0 {
                let bw = bar_r.width() * buffered;
                p.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(bw, track_h)), CornerRadius::same(rad), with_alpha(Color32::WHITE, 46));
            }
            draw_overlays_bar(p, bar_r, 0.85);
            let fw = bar_r.width() * progress;
            if fw > 1.0 {
                p.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(fw, track_h)), CornerRadius::same(rad), pal.accent);
            }
            p.rect_stroke(bar_r, CornerRadius::same(rad), Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 26)), egui::StrokeKind::Inside);
        }
        "segmented" => {
            let block_step = 13.0_f32;
            let count = ((rect.width() / block_step).floor() as usize).max(8);
            let step = rect.width() / count as f32;
            let bw = (step - 3.0).max(3.0);
            let bh = 5.0 + hov_anim * 1.8;
            let overlay_r = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), bh));
            draw_overlays_bar(p, overlay_r, 0.45);
            for i in 0..count {
                let r = (i as f32 + 0.5) / count as f32;
                let x = rect.left() + i as f32 * step + (step - bw) * 0.5;
                let br = Rect::from_min_size(Pos2::new(x, cy - bh * 0.5), Vec2::new(bw, bh));
                let in_preview = hover_ratio
                    .map(|hr| (r > progress && r <= hr) || (r < progress && r >= hr))
                    .unwrap_or(false);
                let col = if in_preview {
                    blend_color(pal.accent, Color32::WHITE, 0.35)
                } else if r <= progress {
                    pal.accent
                } else if buffered > 0.0 && r <= buffered {
                    with_alpha(pal.text_muted, 118)
                } else {
                    pal.border_strong
                };
                p.rect_filled(br, CornerRadius::same(2), col);
            }
        }
        _ => {
            // Classic Sleek Line
            let track_h = 3.5 + hov_anim * 2.2;
            let bar_r = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
            p.rect_filled(bar_r, CornerRadius::same(3), pal.border_strong);
            if buffered > 0.0 {
                let bw = bar_r.width() * buffered;
                p.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(bw, track_h)), CornerRadius::same(3), with_alpha(Color32::WHITE, 52));
            }
            draw_overlays_bar(p, bar_r, 1.0);
            let fw = bar_r.width() * progress;
            p.rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(fw, track_h)), CornerRadius::same(3), pal.accent);
        }
    }

    // Bookmark dots
    if dur_ms > 0 {
        for bm in bookmarks {
            let bx = rect.left() + rect.width() * (bm.time_ms as f32 / dur_ms as f32).clamp(0.0, 1.0);
            let by = if effective_style == "waveform" { rect.top() + 3.0 } else { cy };
            p.circle_filled(Pos2::new(bx, by), 3.1, Color32::from_rgb(250, 204, 21));
        }
    }

    // Playhead Point / Thumb Shape
    let show_thumb = thumb_shape != "none" && (thumb_always || hov_anim > 0.04);
    if show_thumb {
        let thumb_scale = if thumb_always {
            0.92 + hov_anim * 0.24
        } else {
            0.65 + hov_anim * 0.5
        };
        paint_progress_thumb(p, Pos2::new(play_x, cy), thumb_shape, thumb_scale, pal);
    }
}
