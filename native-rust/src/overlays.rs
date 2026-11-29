use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
    ViewportBuilder, ViewportCommand, ViewportId,
};

use crate::models::{AppSettings, LyricsData, PlaybackSnapshot, Track, TrackBookmark};
use crate::theme::{
    blend_color, format_time_ms, paint_app_loader, paint_mini_eq, with_alpha, EQ_LABELS,
    EQ_PRESETS, Palette,
};
use crate::widgets::{paint_artwork, pill_button, small_icon_btn, toggle_switch, truncate_chars};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlayerPopover {
    None,
    Sound,
    Tools,
    Modes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NowPlayingTab {
    UpNext,
    Lyrics,
    Bookmarks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KineticStyle {
    Silk,
    Rings,
    Starfield,
}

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
    pub toggle_now_playing: bool,
    pub toggle_island: bool,
    pub toggle_kinetic: bool,
    pub toggle_galaxy: bool,
    pub settings_changed: bool,
    pub set_sleep_mins: Option<u64>,
    pub cycle_ab_loop: bool,
    pub add_bookmark: bool,
}

impl Default for PlayerBarOutput {
    fn default() -> Self {
        Self {
            toggle_play: false,
            prev: false,
            next: false,
            seek_ms: None,
            volume: None,
            toggle_mute: false,
            toggle_shuffle: false,
            cycle_repeat: false,
            like_current: false,
            download_current: false,
            toggle_now_playing: false,
            toggle_island: false,
            toggle_kinetic: false,
            toggle_galaxy: false,
            settings_changed: false,
            set_sleep_mins: None,
            cycle_ab_loop: false,
            add_bookmark: false,
        }
    }
}

/// Bottom Glass Player Bar with seekbar, transport, custom loader, volume & Sound/Tools/Modes mini-windows!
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
    kinetic_open: bool,
    galaxy_enabled: bool,
    active_popover: &mut PlayerPopover,
    ab_loop: (Option<u64>, Option<u64>),
    bookmarks: &[TrackBookmark],
    sleep_ends_at_ms: Option<i64>,
    pal: Palette,
) -> PlayerBarOutput {
    let mut out = PlayerBarOutput::default();
    let track = snap.current_track.as_ref();
    let dur_ms = snap.duration_ms.max(track.map(|t| t.duration_secs * 1000).unwrap_or(0));
    let pos_ms = snap.position_ms.min(dur_ms.max(1));
    let progress = if dur_ms > 0 { (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0) } else { 0.0 };
    let is_live = track.map(|t| t.video_id.starts_with("live_")).unwrap_or(false);

    egui::TopBottomPanel::bottom("player_bar")
        .exact_height(84.0)
        .frame(
            egui::Frame::NONE
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(16, 8)),
        )
        .show(ctx, |ui| {
            // Full-width Interactive Seekbar
            let (seek_rect, seek_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::click_and_drag());
            let track_h = if seek_resp.hovered() || seek_resp.dragged() { 5.5 } else { 3.5 };
            let bar_rect = Rect::from_center_size(seek_rect.center(), Vec2::new(seek_rect.width(), track_h));
            ui.painter().rect_filled(bar_rect, CornerRadius::same(3), pal.border_strong);

            if snap.buffered_ratio > 0.0 {
                let buf_rect = Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width() * snap.buffered_ratio.clamp(0.0, 1.0), track_h));
                ui.painter().rect_filled(buf_rect, CornerRadius::same(3), with_alpha(Color32::WHITE, 55));
            }
            // A-B Loop highlight
            if dur_ms > 0 {
                if let Some(a) = ab_loop.0 {
                    let a_x = bar_rect.left() + bar_rect.width() * (a as f32 / dur_ms as f32).clamp(0.0, 1.0);
                    let b_x = ab_loop.1.map(|b| bar_rect.left() + bar_rect.width() * (b as f32 / dur_ms as f32).clamp(0.0, 1.0)).unwrap_or(a_x + 4.0);
                    ui.painter().rect_filled(
                        Rect::from_min_max(Pos2::new(a_x, bar_rect.top() - 1.0), Pos2::new(b_x.max(a_x + 3.0), bar_rect.bottom() + 1.0)),
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(56, 189, 248, 175),
                    );
                }
                for bm in bookmarks {
                    let bx = bar_rect.left() + bar_rect.width() * (bm.time_ms as f32 / dur_ms as f32).clamp(0.0, 1.0);
                    ui.painter().circle_filled(Pos2::new(bx, bar_rect.center().y), 3.0, Color32::from_rgb(250, 204, 21));
                }
            }

            let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width() * progress, track_h));
            ui.painter().rect_filled(fill_rect, CornerRadius::same(3), pal.accent);
            if seek_resp.hovered() || seek_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().circle_filled(Pos2::new(fill_rect.right(), bar_rect.center().y), 5.5, Color32::WHITE);
                if let Some(hp) = seek_resp.hover_pos() {
                    let ratio = ((hp.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                    if dur_ms > 0 && (seek_resp.clicked() || seek_resp.dragged()) {
                        out.seek_ms = Some((ratio * dur_ms as f32) as u64);
                    }
                }
            }

            ui.add_space(4.0);

            // 3-Column Player Row
            ui.columns(3, |cols| {
                // LEFT: Transport + Time
                cols[0].horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if small_icon_btn(ui, "⏮", false, "Previous", pal) {
                        out.prev = true;
                    }
                    // Accent Play/Pause circular button with customizable AppLoader!
                    let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                    let scale = if p_resp.hovered() { 1.06 } else { 1.0 };
                    ui.painter().circle_filled(p_rect.center(), 19.0 * scale, pal.accent);
                    if snap.is_loading {
                        let mut lu = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(p_rect.center(), Vec2::splat(20.0))));
                        paint_app_loader(&mut lu, 20.0, &settings.glass.loader_style, Color32::WHITE);
                    } else if snap.is_playing {
                        ui.painter().text(p_rect.center(), egui::Align2::CENTER_CENTER, "⏸", FontId::proportional(16.0), Color32::WHITE);
                    } else {
                        ui.painter().text(p_rect.center() + Vec2::new(1.5, 0.0), egui::Align2::CENTER_CENTER, "▶", FontId::proportional(15.0), Color32::WHITE);
                    }
                    if p_resp.clicked() {
                        out.toggle_play = true;
                    }
                    if p_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if small_icon_btn(ui, "⏭", false, "Next", pal) {
                        out.next = true;
                    }
                    ui.add_space(4.0);
                    if is_live {
                        ui.label(RichText::new("● LIVE").size(11.5).strong().color(pal.accent));
                    } else {
                        ui.label(
                            RichText::new(format!("{} / {}", format_time_ms(pos_ms), format_time_ms(dur_ms)))
                                .size(12.0)
                                .monospace()
                                .color(pal.text_muted),
                        );
                    }
                });

                // CENTER: Current Track + Quick Like / Download
                cols[1].horizontal_centered(|ui| {
                    if let Some(tr) = track {
                        let (a_rect, a_resp) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                        paint_artwork(ui.painter(), a_rect, art_tex, false, 7.0, pal);
                        if a_resp.clicked() {
                            out.toggle_now_playing = true;
                        }
                        if a_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            let title_resp = ui.add(
                                egui::Label::new(RichText::new(truncate_chars(&tr.title, 28)).size(13.0).strong().color(pal.text))
                                    .sense(Sense::click()),
                            );
                            if title_resp.clicked() {
                                out.toggle_now_playing = true;
                            }
                            ui.label(RichText::new(truncate_chars(&tr.artist, 30)).size(11.5).color(pal.text_muted));
                        });
                        let liked = tr.like_status.as_deref() == Some("LIKE");
                        if small_icon_btn(ui, if liked { "♥" } else { "♡" }, liked, "Like", pal) {
                            out.like_current = true;
                        }
                        if small_icon_btn(ui, if tr.is_downloaded { "✓" } else { "⬇" }, tr.is_downloaded, "Download", pal) {
                            out.download_current = true;
                        }
                    } else {
                        ui.label(RichText::new("Select any track to start listening").size(12.5).color(pal.text_muted));
                    }
                });

                // RIGHT: Volume + Shuffle/Repeat + 3 Grouped Mini-Window Buttons (Sound / Tools / Modes)
                cols[2].with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if small_icon_btn(ui, if now_playing_open { "▾" } else { "▴" }, now_playing_open, "Now Playing & Lyrics", pal) {
                        out.toggle_now_playing = true;
                    }

                    let modes_on = *active_popover == PlayerPopover::Modes || island_open || kinetic_open || galaxy_enabled;
                    if pill_button(ui, "Modes", modes_on, pal).clicked() {
                        *active_popover = if *active_popover == PlayerPopover::Modes { PlayerPopover::None } else { PlayerPopover::Modes };
                    }
                    let tools_on = *active_popover == PlayerPopover::Tools || sleep_ends_at_ms.is_some() || ab_loop.0.is_some();
                    if pill_button(ui, "Tools", tools_on, pal).clicked() {
                        *active_popover = if *active_popover == PlayerPopover::Tools { PlayerPopover::None } else { PlayerPopover::Tools };
                    }
                    let sound_on = *active_popover == PlayerPopover::Sound || settings.audio.eq.enabled || settings.audio.ambience.enabled;
                    if pill_button(ui, "Sound", sound_on, pal).clicked() {
                        *active_popover = if *active_popover == PlayerPopover::Sound { PlayerPopover::None } else { PlayerPopover::Sound };
                    }

                    let rep_label = match repeat_mode { "one" => "🔂", "all" => "🔁", _ => "↻" };
                    if small_icon_btn(ui, rep_label, repeat_mode != "off", "Repeat", pal) {
                        out.cycle_repeat = true;
                    }
                    if small_icon_btn(ui, "🔀", shuffle, "Shuffle", pal) {
                        out.toggle_shuffle = true;
                    }

                    let mut vol = if snap.muted { 0.0 } else { snap.volume };
                    let s = ui.add(egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false).custom_formatter(|v, _| format!("{}%", (v * 100.0) as u32)));
                    ui.spacing_mut().slider_width = 72.0;
                    if s.changed() {
                        out.volume = Some(vol);
                    }
                    if small_icon_btn(ui, if snap.muted || vol == 0.0 { "🔇" } else { "🔊" }, snap.muted, "Mute (M)", pal) {
                        out.toggle_mute = true;
                    }
                });
            });
        });

    // Floating Mini-Window Popovers (Order::Foreground -> ALWAYS cleanly ABOVE Home Taste FAB!)
    if *active_popover != PlayerPopover::None {
        let screen = ctx.screen_rect();
        let pop_w = 340.0;
        let pop_pos = Pos2::new((screen.right() - pop_w - 16.0).max(16.0), (screen.bottom() - 420.0).max(64.0));
        egui::Area::new(egui::Id::new("player_mini_window"))
            .order(egui::Order::Foreground)
            .fixed_pos(pop_pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(blend_color(pal.surface, Color32::BLACK, 0.08))
                    .stroke(Stroke::new(1.0, pal.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                    })
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(pop_w - 28.0);
                        ui.horizontal(|ui| {
                            let heading = match *active_popover {
                                PlayerPopover::Sound => "Sound, EQ & Ambience",
                                PlayerPopover::Tools => "Playback Tools",
                                PlayerPopover::Modes => "Visual & Floating Modes",
                                PlayerPopover::None => "",
                            };
                            ui.label(RichText::new(heading).size(14.0).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if small_icon_btn(ui, "✕", false, "Close", pal) {
                                    *active_popover = PlayerPopover::None;
                                }
                            });
                        });
                        ui.separator();

                        match *active_popover {
                            PlayerPopover::Sound => {
                                ui.horizontal(|ui| {
                                    ui.label("10-Band Equalizer");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.eq.enabled, pal) {
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                                ui.horizontal_wrapped(|ui| {
                                    for (name, bands) in EQ_PRESETS {
                                        if pill_button(ui, name, settings.audio.eq.preset == *name, pal).clicked() {
                                            settings.audio.eq.enabled = true;
                                            settings.audio.eq.preset = (*name).to_string();
                                            settings.audio.eq.bands = *bands;
                                            out.settings_changed = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("Speed");
                                    if ui.add(egui::Slider::new(&mut settings.audio.playback_speed, 0.5..=2.0).suffix("x")).changed() {
                                        out.settings_changed = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Pitch");
                                    if ui.add(egui::Slider::new(&mut settings.audio.pitch_semitones, -6.0..=6.0).suffix(" st")).changed() {
                                        out.settings_changed = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Reverb");
                                    if ui.add(egui::Slider::new(&mut settings.audio.fx.reverb_mix, 0.0..=0.8)).changed() {
                                        out.settings_changed = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Vocal Remover (Karaoke)");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.fx.vocal_remover, pal) {
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Ambient Rain & Cozy Noise");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.ambience.enabled, pal) {
                                            if settings.audio.ambience.enabled && settings.audio.ambience.rain == 0.0 {
                                                settings.audio.ambience.rain = 0.35;
                                            }
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                                if settings.audio.ambience.enabled {
                                    ui.horizontal(|ui| {
                                        ui.label("Rain");
                                        if ui.add(egui::Slider::new(&mut settings.audio.ambience.rain, 0.0..=1.0)).changed() {
                                            out.settings_changed = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Fire");
                                        if ui.add(egui::Slider::new(&mut settings.audio.ambience.fireplace, 0.0..=1.0)).changed() {
                                            out.settings_changed = true;
                                        }
                                    });
                                }
                            }
                            PlayerPopover::Tools => {
                                ui.label(RichText::new("Sleep Timer").size(12.5).color(pal.text_muted));
                                ui.horizontal_wrapped(|ui| {
                                    for mins in [0u64, 15, 30, 45, 60] {
                                        let lbl = if mins == 0 { "Off".to_string() } else { format!("{mins}m") };
                                        if pill_button(ui, &lbl, mins == 0 && sleep_ends_at_ms.is_none(), pal).clicked() {
                                            out.set_sleep_mins = Some(mins);
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                                let ab_label = match ab_loop {
                                    (None, _) => "Set Loop Point A",
                                    (Some(_), None) => "Set Loop Point B",
                                    (Some(_), Some(_)) => "Clear A-B Loop",
                                };
                                if pill_button(ui, ab_label, ab_loop.0.is_some(), pal).clicked() {
                                    out.cycle_ab_loop = true;
                                }
                                ui.add_space(4.0);
                                if pill_button(ui, "★ Bookmark Current Timestamp", false, pal).clicked() {
                                    out.add_bookmark = true;
                                }
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label("Live FFT Audio Visualizer");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if toggle_switch(ui, &mut settings.audio.visualizer_enabled, pal) {
                                            out.settings_changed = true;
                                        }
                                    });
                                });
                            }
                            PlayerPopover::Modes => {
                                if pill_button(ui, if island_open { "✓ Dynamic Island Active" } else { "Open Floating Dynamic Island" }, island_open, pal).clicked() {
                                    out.toggle_island = true;
                                    *active_popover = PlayerPopover::None;
                                }
                                ui.add_space(4.0);
                                if pill_button(ui, if kinetic_open { "✓ Turn Off Kinetic Stage" } else { "Launch Kinetic Music Stage" }, kinetic_open, pal).clicked() {
                                    out.toggle_kinetic = true;
                                    *active_popover = PlayerPopover::None;
                                }
                                ui.add_space(4.0);
                                if pill_button(ui, if galaxy_enabled { "✓ Music Galaxy Enabled" } else { "Activate Music Galaxy" }, galaxy_enabled, pal).clicked() {
                                    out.toggle_galaxy = true;
                                    *active_popover = PlayerPopover::None;
                                }
                                ui.add_space(4.0);
                                if pill_button(ui, if now_playing_open { "Close Now Playing" } else { "Open Now Playing & Lyrics" }, now_playing_open, pal).clicked() {
                                    out.toggle_now_playing = true;
                                    *active_popover = PlayerPopover::None;
                                }
                            }
                            PlayerPopover::None => {}
                        }
                    });
            });
    }

    out
}

/// Full-viewport Now Playing Overlay (Artwork + 32-bar GPU FFT Visualizer + Synced Lyrics + Up Next Queue).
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
    lyrics_loading: bool,
    bookmarks: &[TrackBookmark],
    tab: &mut NowPlayingTab,
    loader_style: &str,
    pal: Palette,
    on_select_queue: &mut Option<usize>,
    on_remove_queue: &mut Option<usize>,
    on_seek_ms: &mut Option<u64>,
    on_shuffle_next: &mut bool,
    on_dedupe_queue: &mut bool,
    on_close: &mut bool,
) {
    let track = snap.current_track.as_ref();
    ui.horizontal(|ui| {
        ui.label(RichText::new("NOW PLAYING").size(12.0).strong().color(pal.accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, "✕ Close", false, pal).clicked() {
                *on_close = true;
            }
        });
    });
    ui.add_space(10.0);

    ui.columns(2, |cols| {
        // Left Stage: Big Artwork + Track Info + Live 32-bar GPU Visualizer
        cols[0].vertical_centered(|ui| {
            ui.add_space(18.0);
            let side = (ui.available_width() * 0.72).clamp(200.0, 340.0);
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            paint_artwork(ui.painter(), art_rect, art_tex, false, 14.0, pal);
            ui.add_space(14.0);
            if let Some(tr) = track {
                ui.label(RichText::new(&tr.title).size(20.0).strong().color(pal.text));
                ui.label(RichText::new(&tr.artist).size(14.0).color(pal.text_muted));
            }
            if visualizer_enabled {
                ui.add_space(16.0);
                let (viz_rect, _) = ui.allocate_exact_size(Vec2::new(side, 54.0), Sense::hover());
                let count = spectrum.len().max(1);
                let bw = (viz_rect.width() / count as f32).max(3.0);
                for (i, &v) in spectrum.iter().enumerate() {
                    let h = (v.clamp(0.04, 1.0) * viz_rect.height()).max(3.0);
                    let x = viz_rect.left() + i as f32 * bw;
                    let r = Rect::from_min_max(
                        Pos2::new(x + 1.0, viz_rect.bottom() - h),
                        Pos2::new(x + bw - 1.5, viz_rect.bottom()),
                    );
                    ui.painter().rect_filled(r, CornerRadius::same(2), blend_color(pal.accent, Color32::WHITE, v * 0.35));
                }
                if snap.is_playing {
                    ui.ctx().request_repaint();
                }
            }
        });

        // Right Stage: Tabs (Up Next / Synced Lyrics / Bookmarks)
        cols[1].vertical(|ui| {
            ui.horizontal(|ui| {
                if pill_button(ui, &format!("Up Next ({})", queue.len()), *tab == NowPlayingTab::UpNext, pal).clicked() {
                    *tab = NowPlayingTab::UpNext;
                }
                if pill_button(ui, "Lyrics", *tab == NowPlayingTab::Lyrics, pal).clicked() {
                    *tab = NowPlayingTab::Lyrics;
                }
                if pill_button(ui, &format!("Bookmarks ({})", bookmarks.len()), *tab == NowPlayingTab::Bookmarks, pal).clicked() {
                    *tab = NowPlayingTab::Bookmarks;
                }
            });
            ui.add_space(8.0);

            match *tab {
                NowPlayingTab::UpNext => {
                    ui.horizontal(|ui| {
                        if pill_button(ui, "🔀 Shuffle Next", false, pal).clicked() {
                            *on_shuffle_next = true;
                        }
                        if pill_button(ui, "Dedupe", false, pal).clicked() {
                            *on_dedupe_queue = true;
                        }
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().id_salt("np_queue_scroll").show(ui, |ui| {
                        for (idx, tr) in queue.iter().enumerate() {
                            let active = idx as isize == queue_index;
                            ui.horizontal(|ui| {
                                let row_resp = ui.add(
                                    egui::Button::new(
                                        RichText::new(format!("{}. {} — {}", idx + 1, truncate_chars(&tr.title, 28), truncate_chars(&tr.artist, 20)))
                                            .size(12.5)
                                            .color(if active { pal.accent } else { pal.text }),
                                    )
                                    .fill(if active { pal.accent_soft } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new((ui.available_width() - 34.0).max(120.0), 30.0)),
                                );
                                if row_resp.clicked() {
                                    *on_select_queue = Some(idx);
                                }
                                if small_icon_btn(ui, "✕", false, "Remove from queue", pal) {
                                    *on_remove_queue = Some(idx);
                                }
                            });
                        }
                    });
                }
                NowPlayingTab::Lyrics => {
                    if lyrics_loading {
                        ui.vertical_centered(|ui| {
                            ui.add_space(60.0);
                            paint_app_loader(ui, 30.0, loader_style, pal.accent);
                            ui.label(RichText::new("Fetching synced lyrics...").color(pal.text_muted));
                        });
                    } else if let Some(ly) = lyrics {
                        egui::ScrollArea::vertical().id_salt("np_lyrics_scroll").show(ui, |ui| {
                            if !ly.synced.is_empty() {
                                let mut active_i: isize = -1;
                                for (i, line) in ly.synced.iter().enumerate() {
                                    if line.time_ms <= snap.position_ms + 180 {
                                        active_i = i as isize;
                                    }
                                }
                                for (i, line) in ly.synced.iter().enumerate() {
                                    let is_act = i as isize == active_i;
                                    let txt = RichText::new(&line.text)
                                        .size(if is_act { 20.0 } else { 15.5 })
                                        .strong()
                                        .color(if is_act { pal.text } else { with_alpha(pal.text_muted, 170) });
                                    if ui.add(egui::Label::new(txt).sense(Sense::click())).clicked() {
                                        *on_seek_ms = Some(line.time_ms);
                                    }
                                    ui.add_space(6.0);
                                }
                            } else if let Some(plain) = ly.plain.as_deref() {
                                ui.label(RichText::new(plain).size(15.0).color(pal.text));
                            } else {
                                ui.label(RichText::new("No lyrics found for this track.").color(pal.text_muted));
                            }
                        });
                    } else {
                        ui.label(RichText::new("Play a track to see synced lyrics.").color(pal.text_muted));
                    }
                }
                NowPlayingTab::Bookmarks => {
                    if bookmarks.is_empty() {
                        ui.label(RichText::new("Use Tools → Bookmark to pin favorite moments in this track.").color(pal.text_muted));
                    } else {
                        for bm in bookmarks {
                            if pill_button(ui, &format!("★ {} — {}", format_time_ms(bm.time_ms), bm.label), false, pal).clicked() {
                                *on_seek_ms = Some(bm.time_ms);
                            }
                        }
                    }
                }
            }
        });
    });
}

/// Full-viewport GPU Kinetic Music-Video Stage (Liquid Silk, Pulse Rings, Starfield + Kinetic Lyrics).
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
    ctx.request_repaint();
    let screen = ctx.screen_rect();
    let t = ctx.input(|i| i.time) as f32;
    let bass = if spectrum.len() >= 4 {
        (spectrum[0] + spectrum[1] + spectrum[2] + spectrum[3]) * 0.25
    } else if snap.is_playing {
        0.25 + 0.18 * (t * 4.0).sin().max(0.0).powi(3)
    } else {
        0.04
    };

    egui::Area::new(egui::Id::new("kinetic_stage_overlay"))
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
                        p.add(egui::Shape::line(pts, Stroke::new(2.2 + bass * 2.4, col)));
                    }
                }
                KineticStyle::Rings => {
                    for i in 0..6 {
                        let phase = (t * 0.35 + i as f32 / 6.0).fract();
                        let rad = 50.0 + phase * rect.width().min(rect.height()) * 0.55 + bass * 35.0;
                        let alpha = ((1.0 - phase) * (110.0 + bass * 90.0)) as u8;
                        p.circle_stroke(Pos2::new(cx, cy), rad, Stroke::new(2.0, with_alpha(pal.accent, alpha)));
                    }
                }
                KineticStyle::Starfield => {
                    for i in 0..110 {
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
            }

            // Center Kinetic Lyric or Track Hero
            let active_lyric = lyrics.and_then(|l| {
                l.synced.iter().rev().find(|s| s.time_ms <= snap.position_ms + 180).map(|s| s.text.as_str())
            });
            if let Some(line) = active_lyric {
                p.text(
                    Pos2::new(cx, cy),
                    egui::Align2::CENTER_CENTER,
                    line,
                    FontId::proportional(38.0 + bass * 8.0),
                    Color32::WHITE,
                );
            } else if let Some(tr) = snap.current_track.as_ref() {
                p.text(Pos2::new(cx, cy - 14.0), egui::Align2::CENTER_CENTER, &tr.title, FontId::proportional(34.0 + bass * 5.0), Color32::WHITE);
                p.text(Pos2::new(cx, cy + 28.0), egui::Align2::CENTER_CENTER, &tr.artist, FontId::proportional(18.0), Color32::from_rgb(180, 185, 200));
            }

            // Top HUD bar
            let hud_top = Rect::from_min_size(Pos2::new(rect.left() + 24.0, rect.top() + 20.0), Vec2::new(rect.width() - 48.0, 36.0));
            let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(hud_top).layout(Layout::left_to_right(Align::Center)));
            if pill_button(&mut top_ui, "Liquid Silk", *style == KineticStyle::Silk, pal).clicked() { *style = KineticStyle::Silk; }
            if pill_button(&mut top_ui, "Pulse Rings", *style == KineticStyle::Rings, pal).clicked() { *style = KineticStyle::Rings; }
            if pill_button(&mut top_ui, "Starfield", *style == KineticStyle::Starfield, pal).clicked() { *style = KineticStyle::Starfield; }
            top_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "✕ Turn Off (Esc)", false, pal).clicked() { *on_close = true; }
            });

            // Bottom Transport HUD
            let hud_bot = Rect::from_center_size(Pos2::new(cx, rect.bottom() - 42.0), Vec2::new(220.0, 44.0));
            let mut bot_ui = ui.new_child(egui::UiBuilder::new().max_rect(hud_bot).layout(Layout::left_to_right(Align::Center)));
            if pill_button(&mut bot_ui, "⏮", false, pal).clicked() { *on_prev = true; }
            if pill_button(&mut bot_ui, if snap.is_playing { "⏸ Pause" } else { "▶ Play" }, true, pal).clicked() { *on_toggle_play = true; }
            if pill_button(&mut bot_ui, "⏭", false, pal).clicked() { *on_next = true; }
        });
}

pub struct IslandOutput {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub volume: Option<f32>,
    pub restore_main: bool,
    pub close_island: bool,
}

/// Native OS Always-On-Top Borderless Dynamic Island Floating Viewport (100% Pure Rust, Zero WebView2!).
pub fn show_dynamic_island_viewport(
    ctx: &egui::Context,
    snap: &PlaybackSnapshot,
    art_tex: Option<egui::TextureId>,
    loader_style: &str,
    expanded: &mut bool,
    pal: Palette,
) -> IslandOutput {
    let mut out = IslandOutput {
        toggle_play: false,
        prev: false,
        next: false,
        volume: None,
        restore_main: false,
        close_island: false,
    };

    let vid = ViewportId::from_hash_of("liquidytm_dynamic_island");
    let target_size = if *expanded { Vec2::new(400.0, 128.0) } else { Vec2::new(260.0, 48.0) };

    ctx.show_viewport_immediate(
        vid,
        ViewportBuilder::default()
            .with_title("LiquidYTM Dynamic Island")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false)
            .with_inner_size(target_size),
        |vctx, _class| {
            let hovered = vctx.input(|i| i.pointer.has_pointer());
            if hovered != *expanded {
                *expanded = hovered;
                let next_sz = if *expanded { Vec2::new(400.0, 128.0) } else { Vec2::new(260.0, 48.0) };
                vctx.send_viewport_cmd(ViewportCommand::InnerSize(next_sz));
            }

            if vctx.input(|i| i.viewport().close_requested()) {
                out.close_island = true;
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(vctx, |ui| {
                    let rect = ui.max_rect().shrink(2.0);
                    let drag_resp = ui.interact(rect, ui.id().with("island_drag"), Sense::drag());
                    if drag_resp.dragged() {
                        vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    let radius = if *expanded { 20 } else { 22 };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(radius),
                        Color32::from_rgba_unmultiplied(12, 13, 19, 244),
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
                        egui::StrokeKind::Inside,
                    );

                    let track = snap.current_track.as_ref();
                    let inner = rect.shrink2(Vec2::new(12.0, 7.0));
                    let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(inner));

                    if !*expanded {
                        iui.horizontal_centered(|ui| {
                            let (a_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            paint_artwork(ui.painter(), a_rect, art_tex, true, 14.0, pal);
                            ui.label(
                                RichText::new(truncate_chars(track.map(|t| t.title.as_str()).unwrap_or("LiquidYTM"), 18))
                                    .size(12.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if snap.is_loading {
                                    paint_app_loader(ui, 15.0, loader_style, pal.accent);
                                } else if small_icon_btn(ui, if snap.is_playing { "⏸" } else { "▶" }, false, "Play/Pause", pal) {
                                    out.toggle_play = true;
                                }
                                if snap.is_playing {
                                    paint_mini_eq(ui, Vec2::new(12.0, 12.0), pal.accent);
                                }
                            });
                        });
                    } else {
                        iui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let (a_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                paint_artwork(ui.painter(), a_rect, art_tex, false, 8.0, pal);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new(truncate_chars(track.map(|t| t.title.as_str()).unwrap_or("Nothing playing"), 28))
                                            .size(13.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                    ui.label(
                                        RichText::new(truncate_chars(track.map(|t| t.artist.as_str()).unwrap_or("LiquidYTM"), 30))
                                            .size(11.0)
                                            .color(Color32::from_rgb(161, 161, 170)),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if small_icon_btn(ui, "✕", false, "Close Island", pal) {
                                        out.close_island = true;
                                    }
                                    if small_icon_btn(ui, "⤢", false, "Open Full Player", pal) {
                                        out.restore_main = true;
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            // Mini progress bar
                            let dur = snap.duration_ms.max(track.map(|t| t.duration_secs * 1000).unwrap_or(1));
                            let frac = (snap.position_ms as f32 / dur as f32).clamp(0.0, 1.0);
                            let (pr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
                            ui.painter().rect_filled(pr, CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 36));
                            ui.painter().rect_filled(Rect::from_min_size(pr.min, Vec2::new(pr.width() * frac, 4.0)), CornerRadius::same(2), pal.accent);

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if small_icon_btn(ui, "⏮", false, "Previous", pal) { out.prev = true; }
                                if small_icon_btn(ui, if snap.is_playing { "⏸" } else { "▶" }, true, "Play/Pause", pal) { out.toggle_play = true; }
                                if small_icon_btn(ui, "⏭", false, "Next", pal) { out.next = true; }
                                ui.add_space(8.0);
                                ui.label(RichText::new("🔊").size(12.0));
                                let mut v = if snap.muted { 0.0 } else { snap.volume };
                                ui.spacing_mut().slider_width = 96.0;
                                if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false)).changed() {
                                    out.volume = Some(v);
                                }
                                ui.label(RichText::new(format!("{}%", (v * 100.0) as u32)).size(11.0).color(Color32::from_rgb(161, 161, 170)));
                            });
                        });
                    }
                });
        },
    );

    out
}

pub fn eq_bands_ui(ui: &mut Ui, bands: &mut [f32; 10], pal: Palette) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for i in 0..10 {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(format!("{:+.0}", bands[i])).size(10.0).color(pal.text_muted));
                if ui.add(egui::Slider::new(&mut bands[i], -12.0..=12.0).vertical().show_value(false)).changed() {
                    changed = true;
                }
                ui.label(RichText::new(EQ_LABELS[i]).size(10.5).color(pal.text_muted));
            });
        }
    });
    changed
}
