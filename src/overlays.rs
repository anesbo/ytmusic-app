use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};

use crate::data::{AMBIENCE_PRESETS, FX_PRESETS};
use crate::icons::{icon_button, paint_icon, Icon};
use crate::models::{
    AppSettings, LyricsData, PlaybackSnapshot, SavedQueueSnapshot, SponsorSegment, Track,
    TrackBookmark,
};
use crate::theme::{
    blend_color, format_time_ms, glass_panel_frame, paint_app_loader, paint_brand_logo,
    paint_mini_eq, paint_specular_top, with_alpha, Palette,
};
use crate::widgets::{paint_artwork, pill_button, sleek_slider, toggle_switch, truncate_chars};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlayerPopover {
    None,
    Sound,
    Tools,
    Modes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SoundTab {
    Speed,
    Fx,
    Ambience,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NowPlayingTab {
    UpNext,
    Lyrics,
    SavedQueues,
    Bookmarks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KineticStyle {
    Silk,
    Rings,
    Starfield,
    Editorial,
}

#[derive(Default)]
pub struct PlayerBarOutput {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub seek_ms: Option<u64>,
    pub volume: Option<f32>,
    pub toggle_mute: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub like_current: bool,
    pub download_current: bool,
    pub add_to_playlist: bool,
    pub open_artist: Option<String>,
    pub toggle_now_playing: bool,
    pub toggle_island: bool,
    pub toggle_mini_player: bool,
    pub toggle_lyrics_overlay: bool,
    pub toggle_lounge: bool,
    pub toggle_kinetic: bool,
    pub toggle_galaxy: bool,
    pub open_eq_settings: bool,
    pub settings_changed: bool,
    pub set_sleep_mode: Option<SleepChoice>,
    pub cycle_ab_loop: bool,
    pub export_ab_clip: bool,
    pub add_bookmark: bool,
}

#[derive(Clone, Copy)]
pub enum SleepChoice {
    Off,
    EndOfTrack,
    Minutes(u64),
}

/// Sleek Liquid Glass Player Dock (supports Dock / Flush / Capsule styles + 3 Tabbed Mini-Windows!).
#[allow(clippy::too_many_arguments)]
pub fn show_player_bar(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    settings: &mut AppSettings,
    art_tex: Option<egui::TextureId>,
    shuffle: bool,
    repeat_mode: &str,
    now_playing_open: bool,
    island_open: bool,
    mini_open: bool,
    lyrics_overlay_open: bool,
    lounge_open: bool,
    kinetic_open: bool,
    galaxy_enabled: bool,
    active_popover: &mut PlayerPopover,
    sound_tab: &mut SoundTab,
    ab_loop: (Option<u64>, Option<u64>),
    bookmarks: &[TrackBookmark],
    sponsor_segs: &[SponsorSegment],
    waveform_peaks: Option<&[f32]>,
    sleep_active: bool,
    pal: Palette,
) -> PlayerBarOutput {
    let mut out = PlayerBarOutput::default();
    let track = snap.current_track.as_ref();
    let dur_ms = snap.duration_ms.max(track.map(|t| t.duration_secs * 1000).unwrap_or(0));
    let pos_ms = snap.position_ms.min(dur_ms.max(1));
    let progress = if dur_ms > 0 { (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
    let is_live = track.map(|t| t.video_id.starts_with("live_")).unwrap_or(false);
    let bar_style = settings.glass.player_bar_style.as_str();
    let show_wave = !is_live
        && settings.audio.waveform_seekbar
        && waveform_peaks.map(|p| p.len() >= 16).unwrap_or(false);
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);

    let outer_pad = match bar_style {
        "flush" => egui::Margin::ZERO,
        "capsule" => egui::Margin::symmetric(56, 10),
        _ => egui::Margin { left: 10, right: 10, top: 4, bottom: 10 },
    };

    let mut player_bar_rect = Rect::NOTHING;
    let mut modes_rect = Rect::NOTHING;
    let mut tools_rect = Rect::NOTHING;
    let mut sound_rect = Rect::NOTHING;
    let mut just_toggled_popover = false;

    let panel_h = match (bar_style == "flush", show_wave) {
        (true, true) => 92.0,
        (false, true) => 104.0,
        (true, false) => 82.0,
        (false, false) => 94.0,
    };

    egui::TopBottomPanel::bottom("player_bar_outer")
        .exact_height(panel_h)
        .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(outer_pad))
        .show(ctx, |ui| {
            let rad = match bar_style {
                "flush" => 0,
                "capsule" => 36,
                _ => pal.radius as u8,
            };
            let frame_resp = glass_panel_frame(pal, rad)
                .inner_margin(egui::Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    // Interactive Full-Width Seekbar (SoundCloud-style 120-bar Waveform or Sleek Line)
                    let seek_h = if show_wave { 22.0 } else { 12.0 };
                    let (seek_rect, seek_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), seek_h), Sense::click_and_drag());
                    let hov = ui.ctx().animate_bool_with_time(seek_resp.id.with("sh"), seek_resp.hovered() || seek_resp.dragged(), 0.25);
                    let hover_ratio = if seek_resp.hovered() || seek_resp.dragged() {
                        seek_resp.hover_pos().map(|hp| ((hp.x - seek_rect.left()) / seek_rect.width().max(1.0)).clamp(0.0, 1.0))
                    } else {
                        None
                    };

                    let bar_rect = if show_wave {
                        seek_rect
                    } else {
                        let track_h = 3.5 + hov * 2.2;
                        Rect::from_center_size(seek_rect.center(), Vec2::new(seek_rect.width(), track_h))
                    };

                    if let (true, Some(peaks)) = (show_wave, waveform_peaks) {
                        let n = peaks.len();
                        let step = seek_rect.width() / n as f32;
                        let bw = (step - 1.5).clamp(1.6, 5.0);
                        let cy = seek_rect.center().y;
                        let max_h = seek_rect.height() - 2.0;

                        if dur_ms > 0 {
                            for seg in sponsor_segs {
                                let sx = seek_rect.left() + seek_rect.width() * ((seg.start_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                let ex = seek_rect.left() + seek_rect.width() * ((seg.end_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_max(Pos2::new(sx, seek_rect.top()), Pos2::new(ex.max(sx + 3.0), seek_rect.bottom())),
                                    CornerRadius::same(2),
                                    Color32::from_rgba_unmultiplied(34, 197, 94, 52),
                                );
                            }
                            if let Some(a) = ab_loop.0 {
                                let a_x = seek_rect.left() + seek_rect.width() * (a as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                let b_x = ab_loop.1.map(|b| seek_rect.left() + seek_rect.width() * (b as f32 / dur_ms as f32).clamp(0.0, 1.0)).unwrap_or(a_x + 4.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_max(Pos2::new(a_x, seek_rect.top()), Pos2::new(b_x.max(a_x + 3.0), seek_rect.bottom())),
                                    CornerRadius::same(2),
                                    Color32::from_rgba_unmultiplied(56, 189, 248, 65),
                                );
                            }
                        }

                        for (i, &pk) in peaks.iter().enumerate() {
                            let r = (i as f32 + 0.5) / n as f32;
                            let h = (pk.clamp(0.08, 1.0) * max_h).max(2.5);
                            let x = seek_rect.left() + i as f32 * step + (step - bw) * 0.5;
                            let rect = Rect::from_min_size(Pos2::new(x, cy - h * 0.5), Vec2::new(bw, h));
                            let in_hover_preview = hover_ratio
                                .map(|hr| (r > progress && r <= hr) || (r < progress && r >= hr))
                                .unwrap_or(false);
                            let col = if in_hover_preview {
                                blend_color(pal.accent, Color32::WHITE, 0.35)
                            } else if r <= progress {
                                pal.accent
                            } else if snap.buffered_ratio > 0.0 && r <= snap.buffered_ratio {
                                with_alpha(pal.text_muted, 118)
                            } else {
                                with_alpha(pal.text_muted, 58)
                            };
                            ui.painter().rect_filled(rect, CornerRadius::same(1), col);
                        }

                        // Crisp playhead marker
                        let px = seek_rect.left() + seek_rect.width() * progress;
                        ui.painter().line_segment(
                            [Pos2::new(px, seek_rect.top()), Pos2::new(px, seek_rect.bottom())],
                            Stroke::new(1.8 + hov * 0.6, Color32::WHITE),
                        );

                        if dur_ms > 0 {
                            for bm in bookmarks {
                                let bx = seek_rect.left() + seek_rect.width() * (bm.time_ms as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                ui.painter().circle_filled(Pos2::new(bx, seek_rect.top() + 3.0), 3.0, Color32::from_rgb(250, 204, 21));
                            }
                        }
                    } else {
                        let track_h = bar_rect.height();
                        ui.painter().rect_filled(bar_rect, CornerRadius::same(3), pal.border_strong);

                        if snap.buffered_ratio > 0.0 {
                            let buf_w = bar_rect.width() * snap.buffered_ratio.clamp(0.0, 1.0);
                            ui.painter().rect_filled(Rect::from_min_size(bar_rect.min, Vec2::new(buf_w, track_h)), CornerRadius::same(3), with_alpha(Color32::WHITE, 52));
                        }
                        if dur_ms > 0 {
                            for seg in sponsor_segs {
                                let sx = bar_rect.left() + bar_rect.width() * ((seg.start_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                let ex = bar_rect.left() + bar_rect.width() * ((seg.end_secs * 1000.0) as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_max(Pos2::new(sx, bar_rect.top()), Pos2::new(ex.max(sx + 3.0), bar_rect.bottom())),
                                    CornerRadius::same(2),
                                    Color32::from_rgba_unmultiplied(34, 197, 94, 175),
                                );
                            }
                            if let Some(a) = ab_loop.0 {
                                let a_x = bar_rect.left() + bar_rect.width() * (a as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                let b_x = ab_loop.1.map(|b| bar_rect.left() + bar_rect.width() * (b as f32 / dur_ms as f32).clamp(0.0, 1.0)).unwrap_or(a_x + 4.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_max(Pos2::new(a_x, bar_rect.top() - 1.0), Pos2::new(b_x.max(a_x + 3.0), bar_rect.bottom() + 1.0)),
                                    CornerRadius::same(2),
                                    Color32::from_rgba_unmultiplied(56, 189, 248, 195),
                                );
                            }
                            for bm in bookmarks {
                                let bx = bar_rect.left() + bar_rect.width() * (bm.time_ms as f32 / dur_ms as f32).clamp(0.0, 1.0);
                                ui.painter().circle_filled(Pos2::new(bx, bar_rect.center().y), 3.2, Color32::from_rgb(250, 204, 21));
                            }
                        }

                        let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width() * progress, track_h));
                        ui.painter().rect_filled(fill_rect, CornerRadius::same(3), pal.accent);
                        if hov > 0.04 {
                            ui.painter().circle_filled(Pos2::new(fill_rect.right(), bar_rect.center().y), 5.0 + hov * 1.5, Color32::WHITE);
                        }
                    }

                    if seek_resp.hovered() || seek_resp.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        if let (Some(hp), Some(ratio)) = (seek_resp.hover_pos(), hover_ratio) {
                            if dur_ms > 0 {
                                let hover_ms = (ratio * dur_ms as f32) as u64;
                                if seek_resp.clicked() || seek_resp.dragged() {
                                    out.seek_ms = Some(hover_ms);
                                }
                                let badge_pos = Pos2::new(hp.x.clamp(bar_rect.left() + 22.0, bar_rect.right() - 22.0), bar_rect.top() - 14.0);
                                let br = Rect::from_center_size(badge_pos, Vec2::new(44.0, 18.0));
                                ui.painter().rect_filled(br, CornerRadius::same(5), Color32::from_rgba_unmultiplied(10, 12, 18, 232));
                                ui.painter().text(badge_pos, egui::Align2::CENTER_CENTER, format_time_ms(hover_ms), FontId::monospace(10.5), Color32::WHITE);
                            }
                        }
                    }

                    ui.add_space(4.0);

                    ui.columns(3, |cols| {
                        // LEFT: Transport + Time + Buffering Pill
                        cols[0].horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if icon_button(ui, Icon::SkipBack, 32.0, false, pal.accent, pal.text_muted, hov_bg, "Previous").clicked() {
                                out.prev = true;
                            }
                            let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                            let ph = ui.ctx().animate_bool_with_time(p_resp.id.with("ph"), p_resp.hovered(), 0.35);
                            let pr = 19.0 + ph * 1.6;
                            ui.painter().circle_filled(p_rect.center(), pr + 3.0, with_alpha(pal.accent, (55.0 + ph * 45.0) as u8));
                            ui.painter().circle_filled(p_rect.center(), pr, pal.accent);
                            if snap.is_loading {
                                let mut lu = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(p_rect.center(), Vec2::splat(20.0))));
                                paint_app_loader(&mut lu, 20.0, &settings.glass.loader_style, Color32::WHITE);
                            } else if snap.is_playing {
                                paint_icon(ui.painter(), Rect::from_center_size(p_rect.center(), Vec2::splat(17.0)), Icon::Pause, Color32::WHITE);
                            } else {
                                paint_icon(ui.painter(), Rect::from_center_size(p_rect.center() + Vec2::new(1.2, 0.0), Vec2::splat(17.0)), Icon::Play, Color32::WHITE);
                            }
                            if p_resp.clicked() { out.toggle_play = true; }
                            if p_resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }

                            if icon_button(ui, Icon::SkipForward, 32.0, false, pal.accent, pal.text_muted, hov_bg, "Next").clicked() {
                                out.next = true;
                            }
                            ui.add_space(6.0);
                            if is_live {
                                ui.label(RichText::new("LIVE").size(11.0).strong().color(pal.accent));
                            } else {
                                ui.label(
                                    RichText::new(format!("{} / {}", format_time_ms(pos_ms), format_time_ms(dur_ms)))
                                        .size(12.0)
                                        .monospace()
                                        .color(pal.text_muted),
                                );
                            }
                            if snap.is_loading && track.is_some() {
                                ui.add_space(6.0);
                                egui::Frame::NONE
                                    .fill(pal.accent_soft)
                                    .stroke(Stroke::new(1.0_f32, with_alpha(pal.accent, 140)))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            paint_app_loader(ui, 11.0, &settings.glass.loader_style, pal.accent);
                                            ui.label(RichText::new("Buffering…").size(10.5).strong().color(pal.accent));
                                        });
                                    });
                            }
                        });

                        // CENTER: Track Info + Like + Download + Add to Playlist
                        cols[1].horizontal_centered(|ui| {
                            if let Some(tr) = track {
                                let (a_rect, a_resp) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                                paint_artwork(ui.painter(), a_rect, art_tex, false, pal);
                                if a_resp.clicked() { out.toggle_now_playing = true; }
                                if a_resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    if ui.add(egui::Label::new(RichText::new(truncate_chars(&tr.title, 26)).size(13.0).strong().color(pal.text)).sense(Sense::click())).clicked() {
                                        out.toggle_now_playing = true;
                                    }
                                    let art_lbl = ui.add(egui::Label::new(RichText::new(truncate_chars(&tr.artist, 28)).size(11.5).color(pal.text_muted)).sense(Sense::click()));
                                    if art_lbl.clicked() {
                                        if let Some(aid) = &tr.artist_id {
                                            out.open_artist = Some(aid.clone());
                                        }
                                    }
                                });
                                let liked = tr.like_status.as_deref() == Some("LIKE");
                                if icon_button(ui, if liked { Icon::HeartFilled } else { Icon::Heart }, 28.0, liked, pal.accent, pal.text_muted, hov_bg, "Like").clicked() {
                                    out.like_current = true;
                                }
                                if icon_button(ui, if tr.is_downloaded { Icon::Check } else { Icon::Download }, 28.0, tr.is_downloaded, Color32::from_rgb(34, 197, 94), pal.text_muted, hov_bg, "Download").clicked() {
                                    out.download_current = true;
                                }
                                if icon_button(ui, Icon::Plus, 28.0, false, pal.accent, pal.text_muted, hov_bg, "Add to playlist").clicked() {
                                    out.add_to_playlist = true;
                                }
                            } else {
                                ui.label(RichText::new("Select any track to start listening").size(12.5).color(pal.text_muted));
                            }
                        });

                        // RIGHT: Grouped Sound / Tools / Modes Mini-Window Buttons + Volume + Shuffle/Repeat
                        cols[2].with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if icon_button(ui, if now_playing_open { Icon::ChevronDown } else { Icon::ChevronUp }, 28.0, now_playing_open, pal.accent, pal.text_muted, hov_bg, "Now Playing & Lyrics").clicked() {
                                out.toggle_now_playing = true;
                            }

                            let modes_on = *active_popover == PlayerPopover::Modes || island_open || mini_open || kinetic_open || lounge_open || galaxy_enabled || lyrics_overlay_open;
                            let mr = pill_button(ui, Some(Icon::Tv), "Modes", modes_on, pal);
                            modes_rect = mr.rect;
                            if mr.clicked() {
                                *active_popover = if *active_popover == PlayerPopover::Modes { PlayerPopover::None } else { PlayerPopover::Modes };
                                just_toggled_popover = true;
                            }
                            let tools_on = *active_popover == PlayerPopover::Tools || sleep_active || ab_loop.0.is_some();
                            let tr = pill_button(ui, Some(Icon::Scissors), "Tools", tools_on, pal);
                            tools_rect = tr.rect;
                            if tr.clicked() {
                                *active_popover = if *active_popover == PlayerPopover::Tools { PlayerPopover::None } else { PlayerPopover::Tools };
                                just_toggled_popover = true;
                            }
                            let sound_on = *active_popover == PlayerPopover::Sound || settings.audio.eq.enabled || settings.audio.ambience.enabled || settings.audio.fx.preset != "off";
                            let sr = pill_button(ui, Some(Icon::Sliders), "Sound", sound_on, pal);
                            sound_rect = sr.rect;
                            if sr.clicked() {
                                *active_popover = if *active_popover == PlayerPopover::Sound { PlayerPopover::None } else { PlayerPopover::Sound };
                                just_toggled_popover = true;
                            }

                            let rep_ic = if repeat_mode == "one" { Icon::RepeatOne } else { Icon::Repeat };
                            if icon_button(ui, rep_ic, 28.0, repeat_mode != "off", pal.accent, pal.text_muted, hov_bg, "Repeat").clicked() {
                                out.cycle_repeat = true;
                            }
                            if icon_button(ui, Icon::Shuffle, 28.0, shuffle, pal.accent, pal.text_muted, hov_bg, "Shuffle").clicked() {
                                out.toggle_shuffle = true;
                            }

                            let mut vol = if snap.muted { 0.0 } else { snap.volume };
                            if sleek_slider(ui, &mut vol, 0.0..=1.0, 66.0, pal) {
                                out.volume = Some(vol);
                            }
                            if icon_button(ui, if snap.muted || vol == 0.0 { Icon::VolumeMuted } else { Icon::VolumeHigh }, 28.0, snap.muted, pal.accent, pal.text_muted, hov_bg, "Mute (M)").clicked() {
                                out.toggle_mute = true;
                            }
                        });
                    });
                });
            player_bar_rect = frame_resp.response.rect;
            if bar_style != "flush" {
                paint_specular_top(ui.painter(), frame_resp.response.rect, pal);
            }
        });

    // Pixel-Perfect Anchored Bottom Popover (RIGHT_BOTTOM pivot directly above trigger button + Click-Outside-to-Close!)
    if *active_popover != PlayerPopover::None {
        let screen = ctx.screen_rect();
        let pop_w = match *active_popover {
            PlayerPopover::Modes => 280.0,
            PlayerPopover::Tools => 332.0,
            _ => 360.0,
        };
        let trigger_rect = match *active_popover {
            PlayerPopover::Modes => modes_rect,
            PlayerPopover::Tools => tools_rect,
            PlayerPopover::Sound => sound_rect,
            PlayerPopover::None => Rect::NOTHING,
        };
        let anchor_x = if trigger_rect != Rect::NOTHING {
            (trigger_rect.right() + 18.0).clamp(pop_w + 16.0, screen.right() - 16.0)
        } else {
            (screen.right() - 16.0).max(pop_w + 16.0)
        };
        let anchor_y = if player_bar_rect != Rect::NOTHING {
            (player_bar_rect.top() - 10.0).max(160.0)
        } else {
            (screen.bottom() - 104.0).max(160.0)
        };

        let area_resp = egui::Area::new(Id::new("player_mini_win_popover"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(Pos2::new(anchor_x, anchor_y))
            .show(ctx, |ui| {
                let fr = glass_panel_frame(pal, 14)
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.border_strong))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                    })
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(pop_w - 32.0);
                        ui.horizontal(|ui| {
                            let title = match *active_popover {
                                PlayerPopover::Sound => "Sound Studio",
                                PlayerPopover::Tools => "Playback Tools",
                                PlayerPopover::Modes => "Visual & Floating Modes",
                                PlayerPopover::None => "",
                            };
                            ui.label(RichText::new(title).size(14.5).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Close, 24.0, false, pal.accent, pal.text_muted, hov_bg, "Close").clicked() {
                                    *active_popover = PlayerPopover::None;
                                }
                            });
                        });
                        ui.add_space(6.0);

                        match *active_popover {
                            PlayerPopover::Sound => {
                                ui.horizontal(|ui| {
                                    if pill_button(ui, None, "Speed & Pitch", *sound_tab == SoundTab::Speed, pal).clicked() { *sound_tab = SoundTab::Speed; }
                                    if pill_button(ui, None, "Audio FX", *sound_tab == SoundTab::Fx, pal).clicked() { *sound_tab = SoundTab::Fx; }
                                    if pill_button(ui, None, "Ambience", *sound_tab == SoundTab::Ambience, pal).clicked() { *sound_tab = SoundTab::Ambience; }
                                });
                                ui.add_space(10.0);
                                match *sound_tab {
                                    SoundTab::Speed => {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("Speed: {:.2}x", settings.audio.playback_speed));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if sleek_slider(ui, &mut settings.audio.playback_speed, 0.5..=2.0, 170.0, pal) {
                                                    out.settings_changed = true;
                                                }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Preserve pitch (chipmunk off)");
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if toggle_switch(ui, &mut settings.audio.preserve_pitch, pal) {
                                                    out.settings_changed = true;
                                                }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(format!("Pitch: {:+.1} st", settings.audio.pitch_semitones));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if sleek_slider(ui, &mut settings.audio.pitch_semitones, -6.0..=6.0, 170.0, pal) {
                                                    out.settings_changed = true;
                                                }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            if pill_button(ui, Some(Icon::Sliders), "Open 10-Band EQ", settings.audio.eq.enabled, pal).clicked() {
                                                out.open_eq_settings = true;
                                                *active_popover = PlayerPopover::None;
                                            }
                                            if pill_button(ui, Some(Icon::Refresh), "Reset", false, pal).clicked() {
                                                settings.audio.playback_speed = 1.0;
                                                settings.audio.pitch_semitones = 0.0;
                                                settings.audio.preserve_pitch = true;
                                                out.settings_changed = true;
                                            }
                                        });
                                    }
                                    SoundTab::Fx => {
                                        ui.horizontal_wrapped(|ui| {
                                            for p in FX_PRESETS {
                                                if pill_button(ui, None, p.label, settings.audio.fx.preset == p.id, pal).clicked() {
                                                    settings.audio.fx.preset = p.id.to_string();
                                                    settings.audio.fx.reverb_mix = p.reverb_mix;
                                                    settings.audio.fx.spatial_8d = p.spatial_8d;
                                                    settings.audio.fx.lofi_warmth = p.lofi_warmth;
                                                    settings.audio.fx.sub_bass_boost = p.sub_bass_boost;
                                                    if let Some(sp) = p.suggested_speed { settings.audio.playback_speed = sp; }
                                                    if let Some(pp) = p.suggested_preserve_pitch { settings.audio.preserve_pitch = pp; }
                                                    out.settings_changed = true;
                                                }
                                            }
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            ui.label("Reverb Mix");
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if sleek_slider(ui, &mut settings.audio.fx.reverb_mix, 0.0..=0.85, 170.0, pal) { out.settings_changed = true; }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Sub-Bass Boost");
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if sleek_slider(ui, &mut settings.audio.fx.sub_bass_boost, 0.0..=1.0, 170.0, pal) { out.settings_changed = true; }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Vocal Remover (Karaoke)");
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if toggle_switch(ui, &mut settings.audio.fx.vocal_remover, pal) { out.settings_changed = true; }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("8D Spatial Panning");
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if toggle_switch(ui, &mut settings.audio.fx.spatial_8d, pal) { out.settings_changed = true; }
                                            });
                                        });
                                    }
                                    SoundTab::Ambience => {
                                        ui.horizontal_wrapped(|ui| {
                                            for p in AMBIENCE_PRESETS {
                                                if pill_button(ui, None, p.label, settings.audio.ambience.preset == p.id, pal).clicked() {
                                                    settings.audio.ambience.enabled = p.enabled;
                                                    settings.audio.ambience.preset = p.id.to_string();
                                                    settings.audio.ambience.rain = p.rain;
                                                    settings.audio.ambience.fireplace = p.fireplace;
                                                    settings.audio.ambience.ocean = p.ocean;
                                                    settings.audio.ambience.brown_noise = p.brown_noise;
                                                    settings.audio.ambience.thunder = p.thunder;
                                                    out.settings_changed = true;
                                                }
                                            }
                                        });
                                        ui.add_space(6.0);
                                        for (lbl, v) in [
                                            ("Rain", &mut settings.audio.ambience.rain),
                                            ("Fireplace", &mut settings.audio.ambience.fireplace),
                                            ("Ocean", &mut settings.audio.ambience.ocean),
                                            ("Brown Noise", &mut settings.audio.ambience.brown_noise),
                                            ("Thunder", &mut settings.audio.ambience.thunder),
                                        ] {
                                            ui.horizontal(|ui| {
                                                ui.label(lbl);
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if sleek_slider(ui, v, 0.0..=1.0, 175.0, pal) {
                                                        settings.audio.ambience.enabled = true;
                                                        settings.audio.ambience.preset = "custom".to_string();
                                                        out.settings_changed = true;
                                                    }
                                                });
                                            });
                                        }
                                    }
                                }
                            }
                            PlayerPopover::Tools => {
                                ui.label(RichText::new("Sleep Timer").size(12.0).color(pal.text_muted));
                                ui.horizontal_wrapped(|ui| {
                                    if pill_button(ui, None, "Off", !sleep_active, pal).clicked() { out.set_sleep_mode = Some(SleepChoice::Off); }
                                    if pill_button(ui, None, "End of Track", false, pal).clicked() { out.set_sleep_mode = Some(SleepChoice::EndOfTrack); }
                                    for m in [15u64, 30, 45, 60] {
                                        if pill_button(ui, None, &format!("{m}m"), false, pal).clicked() {
                                            out.set_sleep_mode = Some(SleepChoice::Minutes(m));
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                let ab_lbl = match ab_loop {
                                    (None, _) => "Set A-B Loop Start (A)",
                                    (Some(_), None) => "Set A-B Loop End (B)",
                                    (Some(_), Some(_)) => "Clear A-B Loop",
                                };
                                ui.horizontal_wrapped(|ui| {
                                    if pill_button(ui, Some(Icon::Scissors), ab_lbl, ab_loop.0.is_some(), pal).clicked() {
                                        out.cycle_ab_loop = true;
                                    }
                                    if ab_loop.0.is_some() && ab_loop.1.is_some() && pill_button(ui, Some(Icon::Download), "Export Clip", true, pal).clicked() {
                                        out.export_ab_clip = true;
                                    }
                                });
                                ui.add_space(6.0);
                                if pill_button(ui, Some(Icon::Star), "Bookmark Current Moment", false, pal).clicked() {
                                    out.add_bookmark = true;
                                }
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.label("Live 32-Band FFT Visualizer");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.visualizer_enabled, pal) {
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Waveform Seekbar");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.waveform_seekbar, pal) {
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                            }
                            PlayerPopover::Modes => {
                                let mode_btn = |ui: &mut Ui, ic: Icon, lbl: &str, active: bool| -> bool {
                                    pill_button(ui, Some(ic), lbl, active, pal).clicked()
                                };
                                ui.vertical(|ui| {
                                    if mode_btn(ui, Icon::Island, if island_open { "Close Dynamic Island" } else { "Floating Dynamic Island" }, island_open) {
                                        out.toggle_island = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                    if mode_btn(ui, Icon::MiniPlayer, if mini_open { "Close Floating Mini-Player" } else { "Floating Mini-Player" }, mini_open) {
                                        out.toggle_mini_player = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                    if mode_btn(ui, Icon::ListMusic, if lyrics_overlay_open { "Close Floating Lyrics Bar" } else { "Floating Desktop Lyrics" }, lyrics_overlay_open) {
                                        out.toggle_lyrics_overlay = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                    if mode_btn(ui, Icon::Tv, if lounge_open { "Exit Lounge Mode" } else { "Ambient Lounge Mode" }, lounge_open) {
                                        out.toggle_lounge = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                    if mode_btn(ui, Icon::Sparkles, if kinetic_open { "Turn Off Kinetic Stage" } else { "Kinetic Music-Video Stage" }, kinetic_open) {
                                        out.toggle_kinetic = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                    if mode_btn(ui, Icon::Compass, if galaxy_enabled { "Turn Off Music Galaxy" } else { "Activate Music Galaxy" }, galaxy_enabled) {
                                        out.toggle_galaxy = true;
                                        *active_popover = PlayerPopover::None;
                                    }
                                });
                            }
                            PlayerPopover::None => {}
                        }
                    });
                paint_specular_top(ui.painter(), fr.response.rect, pal);
            });

        // Click anywhere outside the popover and outside the trigger buttons to close!
        if !just_toggled_popover && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                let inside_pop = area_resp.response.rect.contains(pos);
                let inside_triggers = modes_rect.contains(pos) || tools_rect.contains(pos) || sound_rect.contains(pos);
                if !inside_pop && !inside_triggers {
                    *active_popover = PlayerPopover::None;
                }
            }
        }
    }

    out
}

/// Now Playing Overlay with 3 Layouts (Split / Cinema / Minimal), FFT Visualizer, Lyrics Translation, Saved Queues & Up Next!
#[allow(clippy::too_many_arguments)]
pub fn show_now_playing_overlay(
    ui: &mut Ui,
    snap: &PlaybackSnapshot,
    art_tex: Option<egui::TextureId>,
    spectrum: &[f32],
    visualizer_enabled: bool,
    queue: &[Track],
    queue_index: isize,
    lyrics: Option<&LyricsData>,
    translated_lyrics: &[String],
    lyrics_loading: bool,
    bookmarks: &[TrackBookmark],
    saved_queues: &[SavedQueueSnapshot],
    save_q_name: &mut String,
    tab: &mut NowPlayingTab,
    layout_mode: &mut String,
    loader_style: &str,
    pal: Palette,
    on_select_queue: &mut Option<usize>,
    on_remove_queue: &mut Option<usize>,
    on_move_queue: &mut Option<(usize, usize)>,
    on_seek_ms: &mut Option<u64>,
    on_shuffle_next: &mut bool,
    on_dedupe_queue: &mut bool,
    on_clear_queue: &mut bool,
    on_save_queue: &mut Option<String>,
    on_save_queue_as_playlist: &mut bool,
    on_restore_queue: &mut Option<SavedQueueSnapshot>,
    on_delete_saved_queue: &mut Option<String>,
    on_translate_lyrics: &mut bool,
    on_close: &mut bool,
) {
    let track = snap.current_track.as_ref();
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);

    ui.horizontal(|ui| {
        ui.label(RichText::new("NOW PLAYING").size(11.5).strong().color(pal.accent));
        ui.add_space(12.0);
        for (id, lbl) in [("split", "Split"), ("cinema", "Cinema"), ("minimal", "Minimal")] {
            if pill_button(ui, None, lbl, layout_mode == id, pal).clicked() {
                *layout_mode = id.to_string();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, Some(Icon::Close), "Close", false, pal).clicked() {
                *on_close = true;
            }
        });
    });
    ui.add_space(10.0);

    if layout_mode == "cinema" || layout_mode == "minimal" {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            let side = if layout_mode == "minimal" { 340.0 } else { 290.0 };
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            paint_artwork(ui.painter(), art_rect, art_tex, false, pal);
            ui.add_space(16.0);
            if let Some(tr) = track {
                ui.label(RichText::new(&tr.title).size(24.0).strong());
                ui.label(RichText::new(&tr.artist).size(15.0).color(pal.text_muted));
            }
            if layout_mode == "cinema" {
                if let Some(ly) = lyrics {
                    if let Some(line) = ly.synced.iter().rev().find(|l| l.time_ms <= snap.position_ms + 180) {
                        ui.add_space(16.0);
                        ui.label(RichText::new(&line.text).size(22.0).strong().color(pal.accent));
                    }
                }
            }
        });
        return;
    }

    ui.columns(2, |cols| {
        // Left: Large SDF Rounded Artwork + Live 32-band GPU FFT Visualizer
        cols[0].vertical_centered(|ui| {
            ui.add_space(14.0);
            let side = (ui.available_width() * 0.72).clamp(210.0, 340.0);
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            paint_artwork(ui.painter(), art_rect, art_tex, false, pal);
            ui.add_space(14.0);
            if let Some(tr) = track {
                ui.label(RichText::new(&tr.title).size(20.0).strong());
                ui.label(RichText::new(&tr.artist).size(14.0).color(pal.text_muted));
            }
            if visualizer_enabled {
                ui.add_space(16.0);
                let (viz_rect, _) = ui.allocate_exact_size(Vec2::new(side, 56.0), Sense::hover());
                let count = spectrum.len().max(1);
                let bw = (viz_rect.width() / count as f32).max(3.0);
                for (i, &v) in spectrum.iter().enumerate() {
                    let h = (v.clamp(0.04, 1.0) * viz_rect.height()).max(3.0);
                    let x = viz_rect.left() + i as f32 * bw;
                    let r = Rect::from_min_max(Pos2::new(x + 1.0, viz_rect.bottom() - h), Pos2::new(x + bw - 1.5, viz_rect.bottom()));
                    ui.painter().rect_filled(r, CornerRadius::same(2), blend_color(pal.accent, Color32::WHITE, v * 0.35));
                }
                if snap.is_playing { ui.ctx().request_repaint_after(std::time::Duration::from_millis(33)); }
            }
        });

        // Right: Tabbed Queue / Synced Lyrics / Saved Queues / Bookmarks
        cols[1].vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                if pill_button(ui, None, &format!("Up Next ({})", queue.len()), *tab == NowPlayingTab::UpNext, pal).clicked() { *tab = NowPlayingTab::UpNext; }
                if pill_button(ui, None, "Lyrics", *tab == NowPlayingTab::Lyrics, pal).clicked() { *tab = NowPlayingTab::Lyrics; }
                if pill_button(ui, None, &format!("Snapshots ({})", saved_queues.len()), *tab == NowPlayingTab::SavedQueues, pal).clicked() { *tab = NowPlayingTab::SavedQueues; }
                if pill_button(ui, None, &format!("Bookmarks ({})", bookmarks.len()), *tab == NowPlayingTab::Bookmarks, pal).clicked() { *tab = NowPlayingTab::Bookmarks; }
            });
            ui.add_space(8.0);

            match *tab {
                NowPlayingTab::UpNext => {
                    ui.horizontal_wrapped(|ui| {
                        if pill_button(ui, Some(Icon::Shuffle), "Shuffle Next", false, pal).clicked() { *on_shuffle_next = true; }
                        if pill_button(ui, None, "Dedupe", false, pal).clicked() { *on_dedupe_queue = true; }
                        if !queue.is_empty() && pill_button(ui, Some(Icon::Plus), "Save as Playlist", false, pal).clicked() {
                            *on_save_queue_as_playlist = true;
                        }
                        if pill_button(ui, Some(Icon::Trash), "Clear", false, pal).clicked() { *on_clear_queue = true; }
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new("Drag any track row to reorder the queue").size(11.0).color(pal.text_muted));
                    ui.add_space(4.0);
                    let drag_id = egui::Id::new("np_q_drag_src");
                    let mut drag_src: Option<usize> = ui.ctx().data_mut(|d| d.get_temp(drag_id));
                    let mut drop_dst: Option<usize> = None;
                    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
                    let pointer_released = ui.input(|i| i.pointer.any_released());

                    egui::ScrollArea::vertical().id_salt("np_q_scroll").show(ui, |ui| {
                        let qlen = queue.len();
                        for (idx, tr) in queue.iter().enumerate() {
                            let active = idx as isize == queue_index;
                            let is_dragged = drag_src == Some(idx);
                            let row_resp = ui.horizontal(|ui| {
                                let (h_rect, h_resp) = ui.allocate_exact_size(Vec2::new(18.0, 30.0), Sense::drag());
                                let h_col = if is_dragged || h_resp.hovered() { pal.accent } else { with_alpha(pal.text_muted, 150) };
                                for dy in [-4.0, 0.0, 4.0] {
                                    ui.painter().line_segment(
                                        [Pos2::new(h_rect.left() + 3.0, h_rect.center().y + dy), Pos2::new(h_rect.right() - 3.0, h_rect.center().y + dy)],
                                        Stroke::new(1.5_f32, h_col),
                                    );
                                }
                                if h_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                }
                                if h_resp.drag_started() {
                                    drag_src = Some(idx);
                                }

                                let row = ui.add(
                                    egui::Button::new(
                                        RichText::new(format!("{}. {} — {}", idx + 1, truncate_chars(&tr.title, 25), truncate_chars(&tr.artist, 17)))
                                            .size(12.5)
                                            .color(if active { pal.accent } else { pal.text }),
                                    )
                                    .fill(if is_dragged {
                                        with_alpha(pal.accent, 42)
                                    } else if active {
                                        pal.accent_soft
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if is_dragged { Stroke::new(1.0_f32, pal.accent) } else { Stroke::NONE })
                                    .sense(Sense::click_and_drag())
                                    .min_size(Vec2::new((ui.available_width() - 108.0).max(110.0), 30.0)),
                                );
                                if row.drag_started() {
                                    drag_src = Some(idx);
                                } else if row.clicked() && drag_src.is_none() {
                                    *on_select_queue = Some(idx);
                                }
                                if idx > 0 && icon_button(ui, Icon::MoveUp, 24.0, false, pal.accent, pal.text_muted, hov_bg, "Move up").clicked() {
                                    *on_move_queue = Some((idx, idx - 1));
                                }
                                if idx + 1 < qlen && icon_button(ui, Icon::MoveDown, 24.0, false, pal.accent, pal.text_muted, hov_bg, "Move down").clicked() {
                                    *on_move_queue = Some((idx, idx + 1));
                                }
                                if icon_button(ui, Icon::Close, 24.0, false, pal.accent, pal.text_muted, hov_bg, "Remove").clicked() {
                                    *on_remove_queue = Some(idx);
                                }
                            });

                            if let (Some(src), Some(pos)) = (drag_src, pointer_pos) {
                                let rr = row_resp.response.rect;
                                if pos.y >= rr.top() && pos.y <= rr.bottom() && pos.x >= rr.left() && pos.x <= rr.right() {
                                    drop_dst = Some(idx);
                                    if src != idx {
                                        let y = if src < idx { rr.bottom() } else { rr.top() };
                                        ui.painter().line_segment(
                                            [Pos2::new(rr.left() + 4.0, y), Pos2::new(rr.right() - 4.0, y)],
                                            Stroke::new(2.5_f32, pal.accent),
                                        );
                                        ui.painter().circle_filled(Pos2::new(rr.left() + 4.0, y), 3.5, pal.accent);
                                    }
                                }
                            }
                        }
                    });

                    if let Some(src) = drag_src {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        if pointer_released {
                            if let Some(dst) = drop_dst {
                                if src != dst {
                                    *on_move_queue = Some((src, dst));
                                }
                            }
                            drag_src = None;
                        }
                    }
                    ui.ctx().data_mut(|d| {
                        if let Some(s) = drag_src {
                            d.insert_temp(drag_id, s);
                        } else {
                            d.remove_temp::<usize>(drag_id);
                        }
                    });
                }
                NowPlayingTab::Lyrics => {
                    if lyrics_loading {
                        ui.vertical_centered(|ui| {
                            ui.add_space(64.0);
                            paint_app_loader(ui, 34.0, loader_style, pal.accent);
                            ui.add_space(8.0);
                            ui.label(RichText::new("Fetching synced lyrics...").color(pal.text_muted));
                        });
                    } else if let Some(ly) = lyrics {
                        if !ly.synced.is_empty() {
                            if pill_button(ui, Some(Icon::Sparkles), "Translate to English", !translated_lyrics.is_empty(), pal).clicked() {
                                *on_translate_lyrics = true;
                            }
                            ui.add_space(6.0);
                        }
                        egui::ScrollArea::vertical().id_salt("np_ly_scroll").show(ui, |ui| {
                            if !ly.synced.is_empty() {
                                let mut active_i: isize = -1;
                                for (i, line) in ly.synced.iter().enumerate() {
                                    if line.time_ms <= snap.position_ms + 180 { active_i = i as isize; }
                                }
                                for (i, line) in ly.synced.iter().enumerate() {
                                    let is_act = i as isize == active_i;
                                    let txt = RichText::new(&line.text)
                                        .size(if is_act { 20.0 } else { 15.0 })
                                        .strong()
                                        .color(if is_act { pal.text } else { with_alpha(pal.text_muted, 165) });
                                    if ui.add(egui::Label::new(txt).sense(Sense::click())).clicked() {
                                        *on_seek_ms = Some(line.time_ms);
                                    }
                                    if let Some(tr_line) = translated_lyrics.get(i).filter(|s| !s.is_empty()) {
                                        ui.label(RichText::new(tr_line).size(12.5).italics().color(pal.accent));
                                    }
                                    ui.add_space(6.0);
                                }
                            } else if let Some(plain) = ly.plain.as_deref() {
                                ui.label(RichText::new(plain).size(15.0));
                            } else {
                                ui.label(RichText::new("No lyrics available for this song.").color(pal.text_muted));
                            }
                        });
                    } else {
                        ui.label(RichText::new("Play a song to view synced lyrics.").color(pal.text_muted));
                    }
                }
                NowPlayingTab::SavedQueues => {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(save_q_name).hint_text("Snapshot name...").desired_width(190.0));
                        if pill_button(ui, Some(Icon::Plus), "Save Queue", true, pal).clicked() && !save_q_name.trim().is_empty() {
                            *on_save_queue = Some(save_q_name.trim().to_string());
                            save_q_name.clear();
                        }
                    });
                    ui.add_space(8.0);
                    for sq in saved_queues {
                        ui.horizontal(|ui| {
                            if pill_button(ui, Some(Icon::Play), &format!("{} ({} tracks)", sq.name, sq.queue.len()), false, pal).clicked() {
                                *on_restore_queue = Some(sq.clone());
                            }
                            if icon_button(ui, Icon::Trash, 26.0, false, pal.accent, pal.text_muted, hov_bg, "Delete snapshot").clicked() {
                                *on_delete_saved_queue = Some(sq.id.clone());
                            }
                        });
                    }
                }
                NowPlayingTab::Bookmarks => {
                    if bookmarks.is_empty() {
                        ui.label(RichText::new("Use Tools → Bookmark to save favorite moments.").color(pal.text_muted));
                    } else {
                        for bm in bookmarks {
                            if pill_button(ui, Some(Icon::Star), &format!("{} — {}", format_time_ms(bm.time_ms), bm.label), false, pal).clicked() {
                                *on_seek_ms = Some(bm.time_ms);
                            }
                        }
                    }
                }
            }
        });
    });
}

/// Ambient Fullscreen Lounge Mode (Clock + Large Artwork + Synced Lyrics + Clean Controls).
#[allow(clippy::too_many_arguments)]
pub fn show_lounge_overlay(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    art_tex: Option<egui::TextureId>,
    lyrics: Option<&LyricsData>,
    pal: Palette,
    on_toggle_play: &mut bool,
    on_prev: &mut bool,
    on_next: &mut bool,
    on_close: &mut bool,
) {
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("lounge_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(8, 9, 14));
            p.circle_filled(rect.center(), rect.width().max(rect.height()) * 0.45, with_alpha(pal.mesh_c1, 45));
            p.circle_filled(Pos2::new(rect.right() - 180.0, rect.top() + 180.0), 260.0, with_alpha(pal.accent, 28));

            let clock = chrono::Local::now().format("%H:%M").to_string();
            p.text(Pos2::new(rect.left() + 36.0, rect.top() + 42.0), egui::Align2::LEFT_CENTER, clock, FontId::proportional(34.0), with_alpha(Color32::WHITE, 210));

            let close_r = Rect::from_min_size(Pos2::new(rect.right() - 120.0, rect.top() + 24.0), Vec2::new(96.0, 32.0));
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(close_r));
            if pill_button(&mut cui, Some(Icon::Close), "Exit", false, pal).clicked() {
                *on_close = true;
            }

            let center_r = Rect::from_center_size(rect.center(), Vec2::new(520.0, 440.0));
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(center_r));
            bui.vertical_centered(|ui| {
                let (ar, _) = ui.allocate_exact_size(Vec2::splat(250.0), Sense::hover());
                paint_artwork(ui.painter(), ar, art_tex, false, pal);
                ui.add_space(18.0);
                if let Some(tr) = snap.current_track.as_ref() {
                    ui.label(RichText::new(&tr.title).size(26.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(&tr.artist).size(15.0).color(Color32::from_rgb(175, 180, 196)));
                }
                if let Some(ly) = lyrics {
                    if let Some(line) = ly.synced.iter().rev().find(|l| l.time_ms <= snap.position_ms + 180) {
                        ui.add_space(14.0);
                        ui.label(RichText::new(&line.text).size(19.0).strong().color(pal.accent));
                    }
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(148.0);
                    if pill_button(ui, Some(Icon::SkipBack), "", false, pal).clicked() { *on_prev = true; }
                    if pill_button(ui, Some(if snap.is_playing { Icon::Pause } else { Icon::Play }), if snap.is_playing { "Pause" } else { "Play" }, true, pal).clicked() { *on_toggle_play = true; }
                    if pill_button(ui, Some(Icon::SkipForward), "", false, pal).clicked() { *on_next = true; }
                });
            });
        });
}

/// Full-viewport GPU Kinetic Music-Video Stage!
#[allow(clippy::too_many_arguments)]
pub fn show_kinetic_stage(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    lyrics: Option<&LyricsData>,
    spectrum: &[f32],
    style: &mut KineticStyle,
    pal: Palette,
    on_toggle_play: &mut bool,
    on_prev: &mut bool,
    on_next: &mut bool,
    on_close: &mut bool,
) {
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    let screen = ctx.screen_rect();
    let t = ctx.input(|i| i.time) as f32;
    let bass = if spectrum.len() >= 4 {
        (spectrum[0] + spectrum[1] + spectrum[2] + spectrum[3]) * 0.25
    } else if snap.is_playing {
        0.24 + 0.16 * (t * 4.0).sin().max(0.0).powi(3)
    } else {
        0.04
    };

    egui::Area::new(Id::new("kinetic_stage_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(7, 8, 13));
            let cx = rect.center().x;
            let cy = rect.center().y;

            match *style {
                KineticStyle::Silk => {
                    for layer in 0..4 {
                        let y_base = cy + (layer as f32 - 1.5) * 64.0;
                        let amp = (34.0 + bass * 110.0) * (1.0 - layer as f32 * 0.15);
                        let pts: Vec<Pos2> = (0..=48)
                            .map(|i| {
                                let nx = i as f32 / 48.0;
                                let x = rect.left() + nx * rect.width();
                                let wave = (nx * 4.5 + t * 1.1 + layer as f32 * 1.4).sin() * amp
                                    + (nx * 9.0 - t * 1.7 + layer as f32).cos() * (18.0 + bass * 55.0);
                                Pos2::new(x, y_base + wave)
                            })
                            .collect();
                        let col = with_alpha(blend_color(pal.accent, Color32::from_rgb(56, 189, 248), layer as f32 * 0.25), (60.0 + bass * 90.0) as u8);
                        p.add(egui::Shape::line(pts, Stroke::new(2.2_f32 + bass * 2.4, col)));
                    }
                }
                KineticStyle::Rings => {
                    for i in 0..6 {
                        let phase = (t * 0.35 + i as f32 / 6.0).fract();
                        let rad = 50.0 + phase * rect.width().min(rect.height()) * 0.55 + bass * 35.0;
                        let alpha = ((1.0 - phase) * (110.0 + bass * 90.0)) as u8;
                        p.circle_stroke(Pos2::new(cx, cy), rad, Stroke::new(2.0_f32, with_alpha(pal.accent, alpha)));
                    }
                }
                KineticStyle::Starfield => {
                    for i in 0..120 {
                        let seed = i as f32 * 12.9898;
                        let sx = (seed.sin() * 43758.5453).fract() * 2.0 - 1.0;
                        let sy = ((seed * 1.7).cos() * 21345.123).fract() * 2.0 - 1.0;
                        let z = 1.0 - ((t * (0.28 + bass * 0.55) + (i as f32 * 0.037)).fract() * 0.96);
                        let px = cx + (sx / z) * (rect.width() * 0.35);
                        let py = cy + (sy / z) * (rect.height() * 0.35);
                        let sz = ((1.0 - z) * 3.4).max(0.8);
                        p.circle_filled(Pos2::new(px, py), sz, with_alpha(Color32::WHITE, ((1.0 - z) * 220.0) as u8));
                    }
                }
                KineticStyle::Editorial => {
                    let r = rect.width().min(rect.height()) * (0.36 + bass * 0.14);
                    p.circle_filled(Pos2::new(cx, cy), r, with_alpha(pal.accent, 34));
                }
            }

            let active_lyric = lyrics.and_then(|l| {
                l.synced.iter().rev().find(|s| s.time_ms <= snap.position_ms + 180).map(|s| s.text.as_str())
            });
            if let Some(line) = active_lyric {
                p.text(Pos2::new(cx, cy), egui::Align2::CENTER_CENTER, line, FontId::proportional(38.0 + bass * 8.0), Color32::WHITE);
            } else if let Some(tr) = snap.current_track.as_ref() {
                p.text(Pos2::new(cx, cy - 16.0), egui::Align2::CENTER_CENTER, &tr.title, FontId::proportional(36.0 + bass * 5.0), Color32::WHITE);
                p.text(Pos2::new(cx, cy + 28.0), egui::Align2::CENTER_CENTER, &tr.artist, FontId::proportional(18.0), Color32::from_rgb(180, 185, 200));
            }

            let hud_top = Rect::from_min_size(Pos2::new(rect.left() + 24.0, rect.top() + 20.0), Vec2::new(rect.width() - 48.0, 36.0));
            let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(hud_top).layout(Layout::left_to_right(Align::Center)));
            if pill_button(&mut top_ui, None, "Liquid Silk", *style == KineticStyle::Silk, pal).clicked() { *style = KineticStyle::Silk; }
            if pill_button(&mut top_ui, None, "Pulse Rings", *style == KineticStyle::Rings, pal).clicked() { *style = KineticStyle::Rings; }
            if pill_button(&mut top_ui, None, "Starfield", *style == KineticStyle::Starfield, pal).clicked() { *style = KineticStyle::Starfield; }
            if pill_button(&mut top_ui, None, "Editorial", *style == KineticStyle::Editorial, pal).clicked() { *style = KineticStyle::Editorial; }
            top_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, Some(Icon::Close), "Turn Off (Esc)", false, pal).clicked() { *on_close = true; }
            });

            let hud_bot = Rect::from_center_size(Pos2::new(cx, rect.bottom() - 42.0), Vec2::new(220.0, 44.0));
            let mut bot_ui = ui.new_child(egui::UiBuilder::new().max_rect(hud_bot).layout(Layout::left_to_right(Align::Center)));
            if pill_button(&mut bot_ui, Some(Icon::SkipBack), "", false, pal).clicked() { *on_prev = true; }
            if pill_button(&mut bot_ui, Some(if snap.is_playing { Icon::Pause } else { Icon::Play }), if snap.is_playing { "Pause" } else { "Play" }, true, pal).clicked() { *on_toggle_play = true; }
            if pill_button(&mut bot_ui, Some(Icon::SkipForward), "", false, pal).clicked() { *on_next = true; }
        });
}

#[derive(Default)]
pub struct FloatingWindowOutput {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub seek_ms: Option<u64>,
    pub volume: Option<f32>,
    pub toggle_mute: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub like_current: bool,
    pub play_taste: bool,
    pub restore_main: bool,
    pub close_self: bool,
}

/// Native OS Always-On-Top Dynamic Island with silky cubic-eased morph animation + Win32 hardware-clipped pill region (ZERO black box!).
#[allow(clippy::too_many_arguments)]
pub fn show_dynamic_island_viewport(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    art_circle_tex: Option<egui::TextureId>,
    art_round_tex: Option<egui::TextureId>,
    shuffle: bool,
    repeat_mode: &str,
    loader_style: &str,
    opacity: f32,
    expanded: &mut bool,
    pal: Palette,
) -> FloatingWindowOutput {
    let mut out = FloatingWindowOutput::default();
    let vid = ViewportId::from_hash_of("liquidytm_dynamic_island");
    let canvas_w = 424.0;
    let canvas_h = 152.0;
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 22);

    let screen_w = crate::backend::primary_screen_width();
    let init_x = ((screen_w - canvas_w) * 0.5).max(20.0);

    ctx.show_viewport_immediate(
        vid,
        ViewportBuilder::default()
            .with_title("LiquidYTM Dynamic Island")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false)
            .with_position([init_x, 8.0])
            .with_inner_size([canvas_w, canvas_h]),
        |vctx, _| {
            if vctx.input(|i| i.viewport().close_requested()) {
                out.close_self = true;
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(vctx, |ui| {
                    let full = ui.max_rect();

                    // Smooth cubic ease-out spring morph between compact pill (268x46) and rich media card (412x140)
                    let raw_t = vctx.animate_bool_with_time(Id::new("di_morph"), *expanded, 0.34);
                    let t = 1.0 - (1.0 - raw_t).powi(3);
                    if raw_t > 0.005 && raw_t < 0.995 {
                        vctx.request_repaint_after(std::time::Duration::from_millis(16));
                    }

                    let pill_w = egui::lerp(268.0..=412.0, t);
                    let pill_h = egui::lerp(46.0..=140.0, t);
                    let pill_rect = Rect::from_min_size(
                        Pos2::new(full.center().x - pill_w * 0.5, full.top() + 4.0),
                        Vec2::new(pill_w, pill_h),
                    );
                    let radius = egui::lerp(23.0..=24.0, t) as u8;

                    // Hardware-clip the OS window strictly to the exact animated pill rect (ZERO black box + true desktop click-through!)
                    let ppp = vctx.pixels_per_point();
                    let rgn_key = (
                        (pill_rect.left() * ppp).round() as i32,
                        (pill_rect.top() * ppp).round() as i32,
                        (pill_rect.right() * ppp).round() as i32,
                        (pill_rect.bottom() * ppp).round() as i32,
                        (radius as f32 * ppp).round() as i32,
                    );
                    let last_rgn = vctx.data(|d| d.get_temp::<(i32, i32, i32, i32, i32)>(Id::new("di_last_rgn")));
                    if last_rgn != Some(rgn_key) {
                        vctx.data_mut(|d| d.insert_temp(Id::new("di_last_rgn"), rgn_key));
                        crate::backend::set_window_rounded_region_by_title(
                            "LiquidYTM Dynamic Island",
                            rgn_key.0,
                            rgn_key.1,
                            rgn_key.2,
                            rgn_key.3,
                            rgn_key.4,
                        );
                    }

                    // Stable hover hysteresis so moving the mouse never flickers or gets stuck!
                    let ptr_pos = vctx.input(|i| i.pointer.hover_pos());
                    let hit_rect = if *expanded { pill_rect.expand(12.0) } else { pill_rect.expand(4.0) };
                    *expanded = ptr_pos.map(|p| hit_rect.contains(p)).unwrap_or(false);

                    if ui.interact(pill_rect, ui.id().with("idrag"), Sense::drag()).dragged() {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    let alpha = (opacity.clamp(0.85, 1.0) * 255.0) as u8;
                    ui.painter().rect(
                        pill_rect,
                        CornerRadius::same(radius),
                        Color32::from_rgba_unmultiplied(12, 13, 18, alpha),
                        Stroke::new(1.0_f32, blend_color(Color32::from_rgba_unmultiplied(255, 255, 255, 32), pal.accent, t * 0.4)),
                        egui::StrokeKind::Inside,
                    );

                    let track = snap.current_track.as_ref();
                    let pad = Vec2::new(egui::lerp(12.0..=16.0, t), egui::lerp(7.0..=12.0, t));
                    let content_rect = pill_rect.shrink2(pad);
                    let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
                    iui.set_clip_rect(pill_rect.shrink(4.0));

                    if t < 0.45 {
                        // COMPACT PILL VIEW
                        iui.horizontal_centered(|ui| {
                            let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                            if track.is_some() {
                                paint_artwork(ui.painter(), ar, art_circle_tex, true, pal);
                            } else {
                                paint_brand_logo(ui.painter(), ar, pal.accent);
                            }
                            if aresp.clicked() { out.restore_main = true; }
                            ui.add_space(4.0);
                            let label_txt = track
                                .map(|tr| truncate_chars(&tr.title, 18))
                                .unwrap_or_else(|| "LiquidYTM • Ready".to_string());
                            ui.label(RichText::new(label_txt).size(12.5).strong().color(Color32::WHITE));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if snap.is_loading {
                                    paint_app_loader(ui, 16.0, loader_style, pal.accent);
                                } else if track.is_some() {
                                    if icon_button(ui, if snap.is_playing { Icon::Pause } else { Icon::Play }, 26.0, false, pal.accent, Color32::WHITE, hov_bg, "Play/Pause").clicked() {
                                        out.toggle_play = true;
                                    }
                                    if snap.is_playing {
                                        paint_mini_eq(ui, Vec2::new(12.0, 12.0), pal.accent);
                                    }
                                } else if icon_button(ui, Icon::Maximize, 26.0, false, pal.accent, Color32::WHITE, hov_bg, "Open Player").clicked() {
                                    out.restore_main = true;
                                }
                            });
                        });
                    } else {
                        // EXPANDED MEDIA CARD VIEW
                        iui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                                if track.is_some() {
                                    paint_artwork(ui.painter(), ar, art_round_tex, false, pal);
                                } else {
                                    paint_brand_logo(ui.painter(), ar, pal.accent);
                                }
                                if aresp.clicked() { out.restore_main = true; }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(truncate_chars(track.map(|t| t.title.as_str()).unwrap_or("Nothing playing"), 27))
                                            .size(13.5)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                    ui.label(
                                        RichText::new(truncate_chars(track.map(|t| t.artist.as_str()).unwrap_or("Click Open or Play My Taste"), 30))
                                            .size(11.5)
                                            .color(Color32::from_rgb(161, 161, 170)),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, Icon::Close, 26.0, false, pal.accent, Color32::from_rgb(200, 200, 210), hov_bg, "Close Island").clicked() {
                                        out.close_self = true;
                                    }
                                    if icon_button(ui, Icon::Maximize, 26.0, false, pal.accent, Color32::from_rgb(200, 200, 210), hov_bg, "Open Full Player").clicked() {
                                        out.restore_main = true;
                                    }
                                });
                            });

                            ui.add_space(8.0);
                            if let Some(tr) = track {
                                let dur = snap.duration_ms.max(tr.duration_secs * 1000).max(1);
                                let frac = (snap.position_ms as f32 / dur as f32).clamp(0.0, 1.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format_time_ms(snap.position_ms)).size(10.5).monospace().color(Color32::from_rgb(161, 161, 170)));
                                    let bar_w = (ui.available_width() - 40.0).max(120.0);
                                    let (pr, presp) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::click_and_drag());
                                    let track_r = Rect::from_center_size(pr.center(), Vec2::new(pr.width(), 4.0));
                                    ui.painter().rect_filled(track_r, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 38));
                                    ui.painter().rect_filled(Rect::from_min_size(track_r.min, Vec2::new(track_r.width() * frac, 4.0)), CornerRadius::same(2), pal.accent);
                                    if presp.hovered() || presp.dragged() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        if (presp.clicked() || presp.dragged()) && presp.interact_pointer_pos().is_some() {
                                            let px = presp.interact_pointer_pos().unwrap().x;
                                            let r = ((px - track_r.left()) / track_r.width().max(1.0)).clamp(0.0, 1.0);
                                            out.seek_ms = Some((r * dur as f32) as u64);
                                        }
                                    }
                                    ui.label(RichText::new(format_time_ms(dur)).size(10.5).monospace().color(Color32::from_rgb(161, 161, 170)));
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if icon_button(ui, Icon::Shuffle, 26.0, shuffle, pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Shuffle").clicked() { out.toggle_shuffle = true; }
                                    if icon_button(ui, Icon::SkipBack, 28.0, false, pal.accent, Color32::WHITE, hov_bg, "Prev").clicked() { out.prev = true; }
                                    if icon_button(ui, if snap.is_playing { Icon::Pause } else { Icon::Play }, 30.0, true, pal.accent, Color32::WHITE, hov_bg, "Play/Pause").clicked() { out.toggle_play = true; }
                                    if icon_button(ui, Icon::SkipForward, 28.0, false, pal.accent, Color32::WHITE, hov_bg, "Next").clicked() { out.next = true; }
                                    let rep_ic = if repeat_mode == "one" { Icon::RepeatOne } else { Icon::Repeat };
                                    if icon_button(ui, rep_ic, 26.0, repeat_mode != "off", pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Repeat").clicked() { out.cycle_repeat = true; }
                                    ui.add_space(8.0);
                                    let mut v = if snap.muted { 0.0 } else { snap.volume };
                                    if icon_button(ui, if snap.muted || v == 0.0 { Icon::VolumeMuted } else { Icon::VolumeHigh }, 24.0, snap.muted, pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Mute").clicked() { out.toggle_mute = true; }
                                    if sleek_slider(ui, &mut v, 0.0..=1.0, 96.0, pal) {
                                        out.volume = Some(v);
                                    }
                                });
                            } else {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if pill_button(ui, Some(Icon::Dices), "Play My Taste", true, pal).clicked() { out.play_taste = true; }
                                    if pill_button(ui, Some(Icon::Maximize), "Open Full Player", false, pal).clicked() { out.restore_main = true; }
                                });
                            }
                        });
                    }
                });
        },
    );
    out
}

/// Full-Featured Resizable Always-On-Top Floating Mini-Player (Progress Bar, Play/Pause, Prev/Next, Shuffle, Repeat, Like, Volume & 3 Skins!).
#[allow(clippy::too_many_arguments)]
pub fn show_mini_player_viewport(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    art_tex: Option<egui::TextureId>,
    shuffle: bool,
    repeat_mode: &str,
    skin: &str,
    opacity: f32,
    pal: Palette,
) -> FloatingWindowOutput {
    let mut out = FloatingWindowOutput::default();
    let vid = ViewportId::from_hash_of("liquidytm_mini_player");
    let (init_sz, min_sz) = match skin {
        "square" => (Vec2::new(304.0, 360.0), Vec2::new(264.0, 320.0)),
        "pill" => (Vec2::new(480.0, 144.0), Vec2::new(396.0, 134.0)),
        _ => (Vec2::new(456.0, 176.0), Vec2::new(368.0, 160.0)),
    };
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 24);

    ctx.show_viewport_immediate(
        vid,
        ViewportBuilder::default()
            .with_title("LiquidYTM Mini Player")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(true)
            .with_min_inner_size(min_sz)
            .with_inner_size(init_sz),
        |vctx, _| {
            if vctx.input(|i| i.viewport().close_requested()) {
                out.close_self = true;
            }

            // Smooth 8-direction frameless edge & corner resizing on Mini-Player!
            let full_scr = vctx.screen_rect();
            let mut on_resize_edge = false;
            if let Some(pos) = vctx.input(|i| i.pointer.hover_pos()) {
                let edge = 7.0;
                let l = pos.x <= full_scr.left() + edge;
                let r = pos.x >= full_scr.right() - edge;
                let t = pos.y <= full_scr.top() + edge;
                let b = pos.y >= full_scr.bottom() - edge;
                let rdir = match (l, r, t, b) {
                    (true, _, true, _) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
                    (_, true, true, _) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
                    (true, _, _, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
                    (_, true, _, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
                    (true, _, _, _) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
                    (_, true, _, _) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
                    (_, _, true, _) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
                    (_, _, _, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
                    _ => None,
                };
                if let Some((dir, cur)) = rdir {
                    on_resize_edge = true;
                    vctx.set_cursor_icon(cur);
                    if vctx.input(|i| i.pointer.primary_pressed()) {
                        vctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                    }
                }
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(vctx, |ui| {
                    let rect = ui.max_rect().shrink(2.0);
                    let radius = if skin == "pill" { 24 } else { 16 };
                    let ppp = vctx.pixels_per_point();
                    let rgn_key = (
                        (rect.left() * ppp).round() as i32,
                        (rect.top() * ppp).round() as i32,
                        (rect.right() * ppp).round() as i32,
                        (rect.bottom() * ppp).round() as i32,
                        (radius as f32 * ppp).round() as i32,
                    );
                    if vctx.data(|d| d.get_temp::<(i32, i32, i32, i32, i32)>(Id::new("mp_last_rgn"))) != Some(rgn_key) {
                        vctx.data_mut(|d| d.insert_temp(Id::new("mp_last_rgn"), rgn_key));
                        crate::backend::set_window_rounded_region_by_title(
                            "LiquidYTM Mini Player",
                            rgn_key.0,
                            rgn_key.1,
                            rgn_key.2,
                            rgn_key.3,
                            rgn_key.4,
                        );
                    }

                    if !on_resize_edge && ui.interact(rect.shrink(7.0), ui.id().with("mp_drag"), Sense::drag()).dragged() {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    let alpha = (opacity.clamp(0.85, 1.0) * 255.0) as u8;
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(radius),
                        Color32::from_rgba_unmultiplied(15, 17, 24, alpha),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                        egui::StrokeKind::Inside,
                    );

                    // Subtle bottom-right resize grip indicator
                    let g = rect.right_bottom() - Vec2::new(8.0, 8.0);
                    let grip_col = Color32::from_rgba_unmultiplied(255, 255, 255, 55);
                    ui.painter().line_segment([g + Vec2::new(-5.0, 2.0), g + Vec2::new(2.0, -5.0)], Stroke::new(1.1_f32, grip_col));
                    ui.painter().line_segment([g + Vec2::new(-1.0, 2.0), g + Vec2::new(2.0, -1.0)], Stroke::new(1.1_f32, grip_col));

                    let track = snap.current_track.as_ref();
                    let dur_ms = snap.duration_ms.max(track.map(|t| t.duration_secs * 1000).unwrap_or(0));
                    let pos_ms = snap.position_ms.min(dur_ms.max(1));
                    let frac = if dur_ms > 0 { (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
                    let liked = track.and_then(|t| t.like_status.as_deref()) == Some("LIKE");
                    let rep_ic = if repeat_mode == "one" { Icon::RepeatOne } else { Icon::Repeat };

                    // Generous 18px inner margin so ZERO controls ever touch the outer border!
                    let inner_rect = rect.shrink(18.0);
                    let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));
                    iui.set_clip_rect(inner_rect);
                    iui.vertical(|ui| {
                        let iw = ui.available_width();
                        let max_title_chars = ((iw - 140.0) / 7.2).clamp(14.0, 42.0) as usize;
                        if skin == "square" {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("MINI PLAYER").size(10.0).color(Color32::from_rgb(148, 154, 170)));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, Icon::Close, 24.0, false, pal.accent, Color32::from_rgb(210, 214, 224), hov_bg, "Close Mini Player").clicked() { out.close_self = true; }
                                    if icon_button(ui, Icon::Maximize, 24.0, false, pal.accent, Color32::from_rgb(210, 214, 224), hov_bg, "Restore Full App").clicked() { out.restore_main = true; }
                                    if track.is_some() && icon_button(ui, if liked { Icon::HeartFilled } else { Icon::Heart }, 24.0, liked, pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Like").clicked() { out.like_current = true; }
                                });
                            });
                            ui.add_space(6.0);
                            let art_side = (ui.available_height() - 154.0).clamp(84.0, 200.0);
                            ui.vertical_centered(|ui| {
                                let (ar, _) = ui.allocate_exact_size(Vec2::splat(art_side), Sense::hover());
                                if track.is_some() { paint_artwork(ui.painter(), ar, art_tex, false, pal); } else { paint_brand_logo(ui.painter(), ar, pal.accent); }
                                ui.add_space(8.0);
                                ui.label(RichText::new(truncate_chars(track.map(|t| t.title.as_str()).unwrap_or("Nothing playing"), max_title_chars + 8)).size(13.5).strong().color(Color32::WHITE));
                                ui.label(RichText::new(truncate_chars(track.map(|t| t.artist.as_str()).unwrap_or("LiquidYTM"), max_title_chars + 10)).size(11.5).color(Color32::from_rgb(161, 161, 170)));
                            });
                            ui.add_space(8.0);
                        } else {
                            ui.horizontal(|ui| {
                                let art_sz = if skin == "pill" { 38.0 } else { 46.0 };
                                let (ar, _) = ui.allocate_exact_size(Vec2::splat(art_sz), Sense::hover());
                                if track.is_some() { paint_artwork(ui.painter(), ar, art_tex, skin == "pill", pal); } else { paint_brand_logo(ui.painter(), ar, pal.accent); }
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(RichText::new(truncate_chars(track.map(|t| t.title.as_str()).unwrap_or("Nothing playing"), max_title_chars)).size(13.5).strong().color(Color32::WHITE));
                                    ui.label(RichText::new(truncate_chars(track.map(|t| t.artist.as_str()).unwrap_or("LiquidYTM Mini Player"), max_title_chars + 4)).size(11.5).color(Color32::from_rgb(161, 161, 170)));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, Icon::Close, 26.0, false, pal.accent, Color32::from_rgb(215, 218, 226), hov_bg, "Close Mini Player").clicked() { out.close_self = true; }
                                    if icon_button(ui, Icon::Maximize, 26.0, false, pal.accent, Color32::from_rgb(215, 218, 226), hov_bg, "Restore Full App").clicked() { out.restore_main = true; }
                                    if track.is_some() && icon_button(ui, if liked { Icon::HeartFilled } else { Icon::Heart }, 26.0, liked, pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Like").clicked() { out.like_current = true; }
                                });
                            });
                            ui.add_space(if skin == "pill" { 8.0 } else { 10.0 });
                        }

                        // Interactive Progress Bar + Elapsed / Total Timestamps
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format_time_ms(pos_ms)).size(10.5).monospace().color(Color32::from_rgb(161, 161, 170)));
                            let bar_w = (ui.available_width() - 46.0).max(80.0);
                            let (pr, presp) = ui.allocate_exact_size(Vec2::new(bar_w, 14.0), Sense::click_and_drag());
                            let track_r = Rect::from_center_size(pr.center(), Vec2::new(pr.width(), 4.5));
                            ui.painter().rect_filled(track_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(255, 255, 255, 38));
                            let fill_w = track_r.width() * frac;
                            ui.painter().rect_filled(Rect::from_min_size(track_r.min, Vec2::new(fill_w, 4.5)), CornerRadius::same(3), pal.accent);
                            if presp.hovered() || presp.dragged() {
                                ui.painter().circle_filled(Pos2::new(track_r.left() + fill_w, track_r.center().y), 5.5, Color32::WHITE);
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                if dur_ms > 0 && (presp.clicked() || presp.dragged()) {
                                    if let Some(hp) = presp.interact_pointer_pos() {
                                        let r = ((hp.x - track_r.left()) / track_r.width().max(1.0)).clamp(0.0, 1.0);
                                        out.seek_ms = Some((r * dur_ms as f32) as u64);
                                    }
                                }
                            }
                            ui.label(RichText::new(format_time_ms(dur_ms)).size(10.5).monospace().color(Color32::from_rgb(161, 161, 170)));
                        });

                        ui.add_space(if skin == "pill" { 6.0 } else { 10.0 });

                        // Full Transport + Shuffle + Repeat + Volume Row (adapts smoothly to width!)
                        let wide_controls = skin != "square" && iw >= 340.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if icon_button(ui, Icon::Shuffle, 26.0, shuffle, pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Shuffle (Random)").clicked() { out.toggle_shuffle = true; }
                            if icon_button(ui, Icon::SkipBack, 28.0, false, pal.accent, Color32::WHITE, hov_bg, "Previous").clicked() { out.prev = true; }
                            if icon_button(ui, if snap.is_playing { Icon::Pause } else { Icon::Play }, 30.0, true, pal.accent, Color32::WHITE, hov_bg, "Play / Pause").clicked() { out.toggle_play = true; }
                            if icon_button(ui, Icon::SkipForward, 28.0, false, pal.accent, Color32::WHITE, hov_bg, "Next").clicked() { out.next = true; }
                            if icon_button(ui, rep_ic, 26.0, repeat_mode != "off", pal.accent, Color32::from_rgb(180, 184, 196), hov_bg, "Repeat").clicked() { out.cycle_repeat = true; }

                            if wide_controls {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let mut v = if snap.muted { 0.0 } else { snap.volume };
                                    ui.label(RichText::new(format!("{}%", (v * 100.0) as u32)).size(10.5).monospace().color(Color32::from_rgb(170, 174, 186)));
                                    let sl_w = (iw - 255.0).clamp(64.0, 140.0);
                                    if sleek_slider(ui, &mut v, 0.0..=1.0, sl_w, pal) {
                                        out.volume = Some(v);
                                    }
                                    if icon_button(ui, if snap.muted || v == 0.0 { Icon::VolumeMuted } else { Icon::VolumeHigh }, 24.0, snap.muted, pal.accent, Color32::from_rgb(185, 190, 202), hov_bg, "Mute").clicked() {
                                        out.toggle_mute = true;
                                    }
                                });
                            }
                        });

                        if !wide_controls {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                let mut v = if snap.muted { 0.0 } else { snap.volume };
                                if icon_button(ui, if snap.muted || v == 0.0 { Icon::VolumeMuted } else { Icon::VolumeHigh }, 24.0, snap.muted, pal.accent, Color32::from_rgb(185, 190, 202), hov_bg, "Mute").clicked() {
                                    out.toggle_mute = true;
                                }
                                let sw = (ui.available_width() - 44.0).max(70.0);
                                if sleek_slider(ui, &mut v, 0.0..=1.0, sw, pal) {
                                    out.volume = Some(v);
                                }
                                ui.label(RichText::new(format!("{}%", (v * 100.0) as u32)).size(10.5).monospace().color(Color32::from_rgb(170, 174, 186)));
                            });
                        }
                    });
                });
        },
    );
    out
}

/// Native OS Always-On-Top Floating Desktop Lyrics Bar!
pub fn show_lyrics_overlay_viewport(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    lyrics: Option<&LyricsData>,
    pal: Palette,
) -> bool {
    let mut close_req = false;
    let vid = ViewportId::from_hash_of("liquidytm_lyrics_overlay");
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 24);
    ctx.show_viewport_immediate(
        vid,
        ViewportBuilder::default()
            .with_title("LiquidYTM Lyrics")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_inner_size([560.0, 86.0]),
        |vctx, _| {
            if vctx.input(|i| i.viewport().close_requested()) {
                close_req = true;
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(vctx, |ui| {
                    let rect = ui.max_rect().shrink(2.0);
                    if ui.interact(rect, ui.id().with("ly_drag"), Sense::drag()).dragged() {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(16),
                        Color32::from_rgba_unmultiplied(10, 11, 17, 220),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
                        egui::StrokeKind::Inside,
                    );
                    let active = lyrics
                        .and_then(|l| l.synced.iter().rev().find(|s| s.time_ms <= snap.position_ms + 180))
                        .map(|s| s.text.as_str())
                        .unwrap_or(snap.current_track.as_ref().map(|t| t.title.as_str()).unwrap_or("Synced Lyrics Overlay"));

                    let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(16.0, 10.0))));
                    iui.horizontal_centered(|ui| {
                        ui.label(RichText::new(active).size(18.0).strong().color(Color32::WHITE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Close, 24.0, false, pal.accent, Color32::from_rgb(180, 180, 195), hov_bg, "Close").clicked() {
                                close_req = true;
                            }
                        });
                    });
                });
        },
    );
    close_req
}
