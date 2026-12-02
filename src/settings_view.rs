use egui::{Align, Color32, CornerRadius, Layout, RichText, Sense, Stroke, Ui, Vec2};

use crate::data::{
    decode_preset_code, encode_preset_code, ShareablePresetPayload, AUTOEQ_PROFILES, EQ_LABELS,
    EQ_PRESETS, LOADER_STYLES, PROGRESS_BAR_STYLES, PROGRESS_THUMB_SHAPES, THEME_PRESETS,
};
use crate::icons::Icon;
use crate::logger;
use crate::models::{
    AccountInfo, AppSettings, AppUpdateInfo, AudioDeviceInfo, BinaryStatus, CacheStats,
    LocalPlaylistSummary, ShelfItem,
};
use crate::theme::{color_to_hex, paint_app_loader, parse_hex};
use crate::views::{ViewAction, ViewCtx};
use crate::widgets::{
    collapsible_section, paint_custom_seekbar, paint_progress_thumb, pill_button, sleek_slider,
    styled_search_input, toggle_switch,
};

#[allow(clippy::too_many_arguments)]
pub fn show_settings_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    tab: &mut usize,
    settings: &mut AppSettings,
    account: &AccountInfo,
    devices: &[AudioDeviceInfo],
    binaries: Option<&BinaryStatus>,
    cache_stats: Option<&CacheStats>,
    update_info: Option<&AppUpdateInfo>,
    local_playlists: &[LocalPlaylistSummary],
    remote_playlists: &[ShelfItem],
    cookie_input: &mut String,
    autoeq_query: &mut String,
    preset_code_input: &mut String,
    blocked_artist_input: &mut String,
    blocked_kw_input: &mut String,
) {
    ui.horizontal_wrapped(|ui| {
        for (i, (ic, lbl)) in [
            (Icon::Sparkles, "Appearance"),
            (Icon::Sliders, "Audio & EQ"),
            (Icon::Tv, "Desktop"),
            (Icon::Download, "Downloads"),
            (Icon::User, "Account"),
            (Icon::ListMusic, "Logs"),
        ]
        .iter()
        .enumerate()
        {
            if pill_button(ui, Some(*ic), lbl, *tab == i, vctx.pal).clicked() {
                *tab = i;
            }
        }
    });
    ui.add_space(16.0);

    match *tab {
        0 => {
            // 1. Themes (20 rich studio themes in a responsive equal-width grid — NEVER overflows!)
            let theme_sum = format!("{} studio themes", THEME_PRESETS.len());
            collapsible_section(ui, "set_themes", Icon::Sparkles, "Color Themes & Presets", &theme_sum, vctx.pal, |ui| {
                ui.label(RichText::new("Pick a crisp dark, OLED, or light studio theme — or match your playing artwork automatically.").size(12.0).color(vctx.pal.text_muted));
                ui.add_space(10.0);
                let avail_w = ui.available_width().max(240.0);
                let gap = 8.0;
                let cols = ((avail_w + gap) / 178.0).floor().clamp(2.0, 4.0) as usize;
                let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).floor().max(110.0);
                for row in THEME_PRESETS.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for p in row {
                            let active = if p.accent_auto {
                                settings.glass.theme_mode == "adaptive" && settings.glass.accent_auto
                            } else {
                                settings.glass.custom_colors_enabled
                                    && settings.glass.bg_color.eq_ignore_ascii_case(p.bg)
                                    && settings.glass.accent_color.eq_ignore_ascii_case(p.accent)
                            };
                            let bg_c = parse_hex(p.bg, Color32::BLACK);
                            let surf_c = parse_hex(p.surface, Color32::DARK_GRAY);
                            let acc_c = parse_hex(p.accent, vctx.pal.accent);
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 38.0), Sense::click());
                            let fill = if active { vctx.pal.accent_soft } else if resp.hovered() { vctx.pal.card_hover } else { vctx.pal.card };
                            let stroke = Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, if active { vctx.pal.accent } else { vctx.pal.border });
                            ui.painter().rect(r, CornerRadius::same(10), fill, stroke, egui::StrokeKind::Inside);
                            for (ci, c) in [bg_c, surf_c, acc_c].iter().enumerate() {
                                let center = egui::Pos2::new(r.left() + 14.0 + ci as f32 * 13.0, r.center().y);
                                ui.painter().circle_filled(center, 5.5, *c);
                                ui.painter().circle_stroke(center, 5.5, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)));
                            }
                            let tclip = ui.painter().with_clip_rect(egui::Rect::from_min_max(egui::Pos2::new(r.left() + 52.0, r.top()), egui::Pos2::new(r.right() - 8.0, r.bottom())).intersect(ui.clip_rect()));
                            tclip.text(egui::Pos2::new(r.left() + 52.0, r.center().y), egui::Align2::LEFT_CENTER, p.name, egui::FontId::proportional(12.0), vctx.pal.text);
                            if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if resp.clicked() {
                                settings.glass.theme_mode = p.mode.to_string();
                                settings.glass.custom_colors_enabled = !p.accent_auto;
                                settings.glass.bg_color = p.bg.to_string();
                                settings.glass.surface_color = p.surface.to_string();
                                settings.glass.accent_auto = p.accent_auto;
                                settings.glass.accent_color = p.accent.to_string();
                                settings.glass.text_color = p.text.to_string();
                                settings.glass.muted_text_color = p.muted.to_string();
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });
            ui.add_space(8.0);

            // 2. Custom Palette & Wallpaper
            collapsible_section(ui, "set_colors", Icon::Edit, "Custom Palette & Wallpaper", &settings.glass.accent_color.clone(), vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Auto accent color from playing album cover");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.accent_auto, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Enable custom color overrides");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.custom_colors_enabled, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(14.0, 8.0);
                    let mut pick = |ui: &mut Ui, label: &str, hex: &mut String, fallback: Color32| {
                        ui.horizontal(|ui| {
                            let mut c = parse_hex(hex, fallback);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                *hex = color_to_hex(c);
                                settings.glass.custom_colors_enabled = true;
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                            ui.label(RichText::new(label).size(12.5));
                        });
                    };
                    if !settings.glass.accent_auto {
                        pick(ui, "Accent", &mut settings.glass.accent_color, Color32::from_rgb(225, 29, 72));
                    }
                    pick(ui, "Background", &mut settings.glass.bg_color, Color32::from_rgb(9, 10, 13));
                    pick(ui, "Surface", &mut settings.glass.surface_color, Color32::from_rgb(18, 20, 26));
                    pick(ui, "Text", &mut settings.glass.text_color, Color32::from_rgb(244, 244, 245));
                    pick(ui, "Muted Text", &mut settings.glass.muted_text_color, Color32::from_rgb(156, 163, 175));
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("Custom Background Wallpaper:");
                    if pill_button(ui, Some(Icon::Folder), "Choose Image", false, vctx.pal).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                            settings.glass.wallpaper_path = p.to_string_lossy().to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                    if !settings.glass.wallpaper_path.is_empty() && pill_button(ui, Some(Icon::Close), "Clear", false, vctx.pal).clicked() {
                        settings.glass.wallpaper_path.clear();
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
                if !settings.glass.wallpaper_path.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(format!("Wallpaper Dimming: {}%", (settings.glass.wallpaper_dim * 100.0) as u32));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if sleek_slider(ui, &mut settings.glass.wallpaper_dim, 0.1..=0.92, 200.0, vctx.pal) {
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        });
                    });
                }
            });
            ui.add_space(8.0);

            // 3. Song Progress Bar & Playhead Point Style (with Interactive Live Preview!)
            let pb_sum = format!("{} • {}", settings.glass.progress_bar_style, settings.glass.progress_thumb_shape);
            collapsible_section(ui, "set_progbar", Icon::Sliders, "Song Progress Bar & Playhead Style", &pb_sum, vctx.pal, |ui| {
                // Synthetic smooth sample waveform for the Settings preview when "waveform" is picked
                let sample_peaks: Vec<f32> = (0..64)
                    .map(|i| {
                        let x = i as f32 * 0.27;
                        (0.32 + 0.35 * (x.sin().abs()) + 0.25 * ((x * 2.1 + 0.8).cos().abs())).clamp(0.14, 0.98)
                    })
                    .collect();

                // Interactive Live Preview Card (scrubbable!)
                let prev_id = egui::Id::new("set_prog_preview_val");
                let mut prev_val: f32 = ui.ctx().data_mut(|d| *d.get_temp_mut_or(prev_id, 0.56_f32));
                egui::Frame::NONE
                    .fill(vctx.pal.card)
                    .stroke(Stroke::new(1.0_f32, vctx.pal.border_strong))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("LIVE PREVIEW").size(10.5).strong().color(vctx.pal.accent));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("Drag to test scrub feel").size(11.0).color(vctx.pal.text_muted));
                                });
                            });
                            ui.add_space(8.0);
                            let (pr, presp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click_and_drag());
                            let hov = ui.ctx().animate_bool_with_time(presp.id.with("pvh"), presp.hovered() || presp.dragged(), 0.22);
                            let hratio = if presp.hovered() || presp.dragged() {
                                presp.hover_pos().map(|hp| ((hp.x - pr.left()) / pr.width().max(1.0)).clamp(0.0, 1.0))
                            } else {
                                None
                            };
                            if presp.clicked() || presp.dragged() {
                                if let Some(hr) = hratio {
                                    prev_val = hr;
                                }
                            }
                            if presp.hovered() || presp.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            paint_custom_seekbar(
                                ui,
                                pr,
                                prev_val,
                                (prev_val + 0.22).min(1.0),
                                hratio,
                                hov,
                                true,
                                false,
                                &settings.glass.progress_bar_style,
                                &settings.glass.progress_thumb_shape,
                                settings.glass.progress_thumb_always,
                                Some(&sample_peaks),
                                210_000,
                                (None, None),
                                &[],
                                &[],
                                vctx.pal,
                            );
                        });
                    });
                ui.ctx().data_mut(|d| d.insert_temp(prev_id, prev_val));

                ui.add_space(12.0);
                ui.label(RichText::new("Progress Bar Track Style").size(13.0).strong());
                ui.add_space(6.0);
                let avail_w = ui.available_width().max(240.0);
                let gap = 10.0;
                let cols = if avail_w >= 620.0 { 3 } else if avail_w >= 390.0 { 2 } else { 1 };
                let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).floor().max(150.0);
                let mini_peaks: Vec<f32> = (0..22)
                    .map(|i| (0.25 + 0.55 * ((i as f32 * 0.6).sin().abs())).clamp(0.18, 0.95))
                    .collect();

                for row in PROGRESS_BAR_STYLES.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (id, label, desc) in row {
                            let active = settings.glass.progress_bar_style == *id;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 72.0), Sense::click());
                            let fill = if active { vctx.pal.accent_soft } else if resp.hovered() { vctx.pal.card_hover } else { vctx.pal.card };
                            let stroke = Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, if active { vctx.pal.accent } else { vctx.pal.border });
                            ui.painter().rect(r, CornerRadius::same(11), fill, stroke, egui::StrokeKind::Inside);

                            let preview_rect = egui::Rect::from_min_max(
                                egui::Pos2::new(r.left() + 12.0, r.top() + 10.0),
                                egui::Pos2::new(r.right() - 12.0, r.top() + 28.0),
                            );
                            paint_custom_seekbar(
                                ui,
                                preview_rect,
                                0.62,
                                0.85,
                                None,
                                if active { 0.4 } else { 0.0 },
                                true,
                                false,
                                id,
                                &settings.glass.progress_thumb_shape,
                                true,
                                Some(&mini_peaks),
                                0,
                                (None, None),
                                &[],
                                &[],
                                vctx.pal,
                            );

                            let tclip = ui.painter().with_clip_rect(r.shrink(8.0).intersect(ui.clip_rect()));
                            tclip.text(egui::Pos2::new(r.left() + 12.0, r.top() + 44.0), egui::Align2::LEFT_CENTER, *label, egui::FontId::proportional(12.5), vctx.pal.text);
                            tclip.text(egui::Pos2::new(r.left() + 12.0, r.top() + 59.0), egui::Align2::LEFT_CENTER, *desc, egui::FontId::proportional(10.5), vctx.pal.text_muted);

                            if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if resp.clicked() {
                                settings.glass.progress_bar_style = (*id).to_string();
                                settings.audio.waveform_seekbar = *id == "waveform";
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        }
                    });
                    ui.add_space(gap);
                }

                ui.add_space(8.0);
                ui.label(RichText::new("Playhead Point / Thumb Shape").size(13.0).strong());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    for (id, label) in PROGRESS_THUMB_SHAPES {
                        let active = settings.glass.progress_thumb_shape == *id;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(136.0, 38.0), Sense::click());
                        let fill = if active { vctx.pal.accent_soft } else if resp.hovered() { vctx.pal.card_hover } else { vctx.pal.card };
                        let stroke = Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, if active { vctx.pal.accent } else { vctx.pal.border });
                        ui.painter().rect(r, CornerRadius::same(10), fill, stroke, egui::StrokeKind::Inside);

                        let icon_pos = egui::Pos2::new(r.left() + 20.0, r.center().y);
                        if *id == "none" {
                            ui.painter().line_segment(
                                [egui::Pos2::new(icon_pos.x - 8.0, icon_pos.y), egui::Pos2::new(icon_pos.x + 8.0, icon_pos.y)],
                                Stroke::new(2.5_f32, vctx.pal.accent),
                            );
                        } else {
                            paint_progress_thumb(ui.painter(), icon_pos, id, 0.95, vctx.pal);
                        }
                        ui.painter().text(
                            egui::Pos2::new(r.left() + 36.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            *label,
                            egui::FontId::proportional(12.0),
                            if active { vctx.pal.text } else { vctx.pal.text_muted },
                        );
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        if resp.clicked() {
                            settings.glass.progress_thumb_shape = (*id).to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("Always show playhead point shape (even when not hovering)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.progress_thumb_always, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
            });
            ui.add_space(8.0);

            // 4. Motion, Loading Animation & Eco Mode (Clean aligned 3x2 / 2x3 equal-size grid!)
            let loader_sum = format!("{}{}", settings.glass.loader_style, if settings.glass.eco_mode { " • Eco" } else { "" });
            collapsible_section(ui, "set_motion", Icon::Sparkles, "Loading Animation & Motion", &loader_sum, vctx.pal, |ui| {
                ui.label(RichText::new("Loading Indicator Style (live preview)").size(13.0).strong());
                ui.add_space(8.0);
                let avail_w = ui.available_width().max(240.0);
                let gap = 10.0;
                let cols = if avail_w >= 620.0 { 3 } else if avail_w >= 390.0 { 2 } else { 1 };
                let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).floor().max(150.0);
                for row in LOADER_STYLES.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (id, label, desc) in row {
                            let active = settings.glass.loader_style == *id;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 58.0), Sense::click());
                            let fill = if active { vctx.pal.accent_soft } else if resp.hovered() { vctx.pal.card_hover } else { vctx.pal.card };
                            let stroke = Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, if active { vctx.pal.accent } else { vctx.pal.border });
                            ui.painter().rect(r, CornerRadius::same(11), fill, stroke, egui::StrokeKind::Inside);

                            let loader_rect = egui::Rect::from_center_size(egui::Pos2::new(r.left() + 28.0, r.center().y), Vec2::splat(26.0));
                            let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(loader_rect));
                            lui.set_clip_rect(r.intersect(ui.clip_rect()));
                            paint_app_loader(&mut lui, 26.0, id, if active { vctx.pal.accent } else { vctx.pal.text });

                            let tclip = ui.painter().with_clip_rect(egui::Rect::from_min_max(egui::Pos2::new(r.left() + 50.0, r.top() + 4.0), egui::Pos2::new(r.right() - 10.0, r.bottom() - 4.0)).intersect(ui.clip_rect()));
                            tclip.text(egui::Pos2::new(r.left() + 50.0, r.top() + 20.0), egui::Align2::LEFT_CENTER, *label, egui::FontId::proportional(13.0), vctx.pal.text);
                            tclip.text(egui::Pos2::new(r.left() + 50.0, r.top() + 39.0), egui::Align2::LEFT_CENTER, *desc, egui::FontId::proportional(11.0), vctx.pal.text_muted);

                            if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if resp.clicked() {
                                settings.glass.loader_style = (*id).to_string();
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        }
                    });
                    ui.add_space(gap);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Auto-scroll Home carousels (Listen Again & Featured)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.auto_scroll_carousels, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Eco Power Mode (pauses carousel auto-scroll & extra motion)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.eco_mode, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
            });
            ui.add_space(8.0);

            // 4. Layout, Borders, Player Bar, Sidebar & Floating Skins
            let lay_sum = format!("{} • {}px • {}%", settings.glass.player_bar_style, settings.glass.border_radius, settings.glass.ui_scale);
            collapsible_section(ui, "set_layout", Icon::Sliders, "Interface Layout, Borders & Skins", &lay_sum, vctx.pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Player Bar Style:");
                    for (id, lbl) in [("dock", "Floating Dock"), ("flush", "Flush Edge"), ("capsule", "Centered Capsule")] {
                        if pill_button(ui, None, lbl, settings.glass.player_bar_style == id, vctx.pal).clicked() {
                            settings.glass.player_bar_style = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Layout Density:");
                    for (id, lbl) in [("compact", "Compact"), ("default", "Comfortable"), ("cozy", "Spacious")] {
                        if pill_button(ui, None, lbl, settings.glass.density == id, vctx.pal).clicked() {
                            settings.glass.density = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Panel Borders:");
                    for (id, lbl) in [("hairline", "Subtle Hairline"), ("crisp", "Crisp Outline"), ("borderless", "Borderless")] {
                        if pill_button(ui, None, lbl, settings.glass.border_style == id, vctx.pal).clicked() {
                            settings.glass.border_style = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Album Art Style:");
                    for (id, lbl) in [("soft", "Soft Rounded"), ("sharp", "Sharp Modern"), ("vinyl", "Vinyl Sleeve Hover")] {
                        if pill_button(ui, None, lbl, settings.glass.art_shape == id, vctx.pal).clicked() {
                            settings.glass.art_shape = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Now Playing Layout:");
                    for (id, lbl) in [("split", "Split Studio"), ("cinema", "Cinema"), ("minimal", "Minimal")] {
                        if pill_button(ui, None, lbl, settings.glass.now_playing_layout == id, vctx.pal).clicked() {
                            settings.glass.now_playing_layout = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Mini-Player Skin:");
                    for (id, lbl) in [("bar", "Compact Bar"), ("square", "Square Art"), ("pill", "Floating Pill")] {
                        if pill_button(ui, None, lbl, settings.glass.mini_player_skin == id, vctx.pal).clicked() {
                            settings.glass.mini_player_skin = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(format!("Corner Roundness: {}px", settings.glass.border_radius));
                    let mut r = settings.glass.border_radius as f32;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if sleek_slider(ui, &mut r, 0.0..=22.0, 200.0, vctx.pal) {
                            settings.glass.border_radius = r.round() as u32;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(format!("UI Scale: {}%", settings.glass.ui_scale));
                    let mut sc = settings.glass.ui_scale as f32;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if sleek_slider(ui, &mut sc, 88.0..=118.0, 200.0, vctx.pal) {
                            settings.glass.ui_scale = sc.round() as u32;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(format!("Floating Island / Mini-Player Opacity: {}%", (settings.glass.mini_window_opacity * 100.0) as u32));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if sleek_slider(ui, &mut settings.glass.mini_window_opacity, 0.6..=1.0, 200.0, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Zen Mode (hide sidebar completely)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.zen_mode, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Compact Sidebar Rail (icons only)");
                    let mut is_rail = settings.glass.sidebar_mode == "rail";
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut is_rail, vctx.pal) {
                            settings.glass.sidebar_mode = if is_rail { "rail".to_string() } else { "expanded".to_string() };
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Visible Sidebar Shortcuts").size(12.5).strong());
                ui.horizontal_wrapped(|ui| {
                    for (id, lbl) in [("explore", "Explore"), ("radio", "Live Radio"), ("stats", "Stats"), ("downloads", "Downloads")] {
                        let visible = !settings.glass.hidden_sidebar_items.iter().any(|x| x == id);
                        if pill_button(ui, if visible { Some(Icon::Check) } else { None }, lbl, visible, vctx.pal).clicked() {
                            if visible {
                                settings.glass.hidden_sidebar_items.push(id.to_string());
                            } else {
                                settings.glass.hidden_sidebar_items.retain(|x| x != id);
                            }
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
            });
        }
        1 => {
            // Audio Output & DSP
            let q_sum = settings.audio.streaming_quality.clone();
            collapsible_section(ui, "set_audio_out", Icon::VolumeHigh, "Output Device, Quality & Smart Playback", &q_sum, vctx.pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Output Device:");
                    let cur = settings.audio.output_device.as_deref().unwrap_or("System Default");
                    egui::ComboBox::from_id_salt("out_dev_cb")
                        .selected_text(cur)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(settings.audio.output_device.is_none(), "System Default").clicked() {
                                settings.audio.output_device = None;
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                            for d in devices {
                                let sel = settings.audio.output_device.as_deref() == Some(d.name.as_str());
                                if ui.selectable_label(sel, &d.name).clicked() {
                                    settings.audio.output_device = Some(d.name.clone());
                                    vctx.actions.push(ViewAction::SettingsChanged);
                                }
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Streaming Quality:");
                    for q in ["maximum", "high", "normal", "saver"] {
                        if pill_button(ui, None, q, settings.audio.streaming_quality == q, vctx.pal).clicked() {
                            settings.audio.streaming_quality = q.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                for (lbl, flag) in [
                    ("Loudness Normalization (-14 LUFS)", &mut settings.audio.normalize_loudness),
                    ("Auto-pause on headphones disconnect", &mut settings.audio.auto_pause_on_device_change),
                    ("Auto-resume when headphones reconnect", &mut settings.audio.auto_resume_on_device_reconnect),
                    ("SponsorBlock auto-skip intros/outros", &mut settings.audio.sponsorblock_enabled),
                    ("Gapless pre-buffering (pre-warms next 2 songs)", &mut settings.audio.gapless),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(lbl);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if toggle_switch(ui, flag, vctx.pal) {
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        });
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("Interactive Waveform Seekbar");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut is_wave = settings.glass.progress_bar_style == "waveform";
                        if toggle_switch(ui, &mut is_wave, vctx.pal) {
                            settings.audio.waveform_seekbar = is_wave;
                            settings.glass.progress_bar_style = if is_wave { "waveform".to_string() } else { "line".to_string() };
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(format!("Crossfade: {:.1}s", settings.audio.crossfade_secs));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if sleek_slider(ui, &mut settings.audio.crossfade_secs, 0.0..=6.0, 190.0, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
            });
            ui.add_space(8.0);

            // 10-Band EQ + AutoEQ + Shareable Preset Codes
            let eq_sum = settings.audio.eq.preset.clone();
            collapsible_section(ui, "set_eq", Icon::Sliders, "10-Band EQ, AutoEQ Headphones & Preset Codes", &eq_sum, vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Enable 10-Band Equalizer");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.audio.eq.enabled, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, bands) in EQ_PRESETS {
                        if pill_button(ui, None, name, settings.audio.eq.preset == *name, vctx.pal).clicked() {
                            settings.audio.eq.enabled = true;
                            settings.audio.eq.preset = (*name).to_string();
                            settings.audio.eq.bands = *bands;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(8.0);
                // Vertical 10-band EQ sliders
                ui.horizontal(|ui| {
                    for i in 0..10 {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(format!("{:+.0}", settings.audio.eq.bands[i])).size(10.0).color(vctx.pal.text_muted));
                            if ui.add(egui::Slider::new(&mut settings.audio.eq.bands[i], -12.0..=12.0).vertical().show_value(false)).changed() {
                                settings.audio.eq.preset = "Custom".to_string();
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                            ui.label(RichText::new(EQ_LABELS[i]).size(10.5).color(vctx.pal.text_muted));
                        });
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new("AutoEQ Headphone Correction (28 Harman Profiles)").size(12.5).strong());
                let sw = (ui.available_width() * 0.65).clamp(180.0, 340.0);
                styled_search_input(ui, autoeq_query, "Search AirPods, Sony XM5, HD 600, DT 770...", sw, vctx.pal);
                let q = autoeq_query.to_lowercase();
                ui.horizontal_wrapped(|ui| {
                    for prof in AUTOEQ_PROFILES.iter().filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.brand.to_lowercase().contains(&q)).take(10) {
                        let lbl = format!("{} {}", prof.brand, prof.name);
                        if pill_button(ui, None, &lbl, settings.audio.eq.preset == lbl, vctx.pal).clicked() {
                            settings.audio.eq.enabled = true;
                            settings.audio.eq.preset = lbl;
                            settings.audio.eq.preamp_db = prof.preamp_db;
                            settings.audio.eq.bands = prof.bands;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new("Shareable LYTM1 Sound Preset Codes").size(12.5).strong());
                ui.horizontal_wrapped(|ui| {
                    if pill_button(ui, Some(Icon::Share), "Copy My Preset Code", false, vctx.pal).clicked() {
                        let code = encode_preset_code(&ShareablePresetPayload {
                            eq: settings.audio.eq.clone(),
                            fx: settings.audio.fx.clone(),
                            ambience: settings.audio.ambience.clone(),
                            speed: settings.audio.playback_speed,
                            pitch: settings.audio.pitch_semitones,
                        });
                        ui.ctx().copy_text(code);
                        vctx.actions.push(ViewAction::Toast("Copied LYTM1 preset code to clipboard!".to_string()));
                    }
                    ui.add(egui::TextEdit::singleline(preset_code_input).hint_text("Paste LYTM1:... code").desired_width(200.0));
                    if pill_button(ui, Some(Icon::Check), "Import", true, vctx.pal).clicked() {
                        match decode_preset_code(preset_code_input) {
                            Ok(p) => {
                                settings.audio.eq = p.eq;
                                settings.audio.fx = p.fx;
                                settings.audio.ambience = p.ambience;
                                settings.audio.playback_speed = p.speed;
                                settings.audio.pitch_semitones = p.pitch;
                                preset_code_input.clear();
                                vctx.actions.push(ViewAction::SettingsChanged);
                                vctx.actions.push(ViewAction::Toast("Imported LYTM1 sound preset!".to_string()));
                            }
                            Err(e) => vctx.actions.push(ViewAction::Toast(e)),
                        }
                    }
                });
            });
        }
        2 => {
            let desk_sum = if settings.mini_player_on_close { "Dynamic Island on close" } else { "Standard" };
            collapsible_section(ui, "set_desk", Icon::Island, "Windows Desktop, Dynamic Island & Integrations", desk_sum, vctx.pal, |ui| {
                for (lbl, flag) in [
                    ("Always-on-top Dynamic Island when closing app", &mut settings.mini_player_on_close),
                    ("Windows Media Keys (SMTC)", &mut settings.media_keys_enabled),
                    ("Discord Rich Presence", &mut settings.discord_rpc_enabled),
                    ("Restore queue & session on startup", &mut settings.restore_session),
                    ("Enable Last.fm / ListenBrainz Scrobbling", &mut settings.scrobble_enabled),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(lbl);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if toggle_switch(ui, flag, vctx.pal) {
                                vctx.actions.push(ViewAction::SettingsChanged);
                            }
                        });
                    });
                }
                if settings.scrobble_enabled {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("ListenBrainz Token:");
                        if ui.add(egui::TextEdit::singleline(&mut settings.listenbrainz_token).password(true).desired_width(240.0)).changed() {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                }
            });
            ui.add_space(8.0);

            collapsible_section(ui, "set_skip", Icon::Sliders, "Smart Skip Filters (Auto-Skip Disliked & Blocked)", &format!("{} rules", settings.blocked_artists.len() + settings.blocked_keywords.len()), vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Automatically skip disliked songs");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.skip_disliked, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(blocked_artist_input).hint_text("Block artist name...").desired_width(200.0));
                    if pill_button(ui, Some(Icon::Plus), "Block Artist", false, vctx.pal).clicked() && !blocked_artist_input.trim().is_empty() {
                        settings.blocked_artists.push(blocked_artist_input.trim().to_string());
                        blocked_artist_input.clear();
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let mut remove_idx = None;
                    for (i, a) in settings.blocked_artists.iter().enumerate() {
                        if pill_button(ui, Some(Icon::Close), a, false, vctx.pal).clicked() { remove_idx = Some(i); }
                    }
                    if let Some(i) = remove_idx {
                        settings.blocked_artists.remove(i);
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(blocked_kw_input).hint_text("Block title keyword (e.g. remix, clean)...").desired_width(240.0));
                    if pill_button(ui, Some(Icon::Plus), "Block Keyword", false, vctx.pal).clicked() && !blocked_kw_input.trim().is_empty() {
                        settings.blocked_keywords.push(blocked_kw_input.trim().to_string());
                        blocked_kw_input.clear();
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let mut remove_idx = None;
                    for (i, k) in settings.blocked_keywords.iter().enumerate() {
                        if pill_button(ui, Some(Icon::Close), k, false, vctx.pal).clicked() { remove_idx = Some(i); }
                    }
                    if let Some(i) = remove_idx {
                        settings.blocked_keywords.remove(i);
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
            });
        }
        3 => {
            let dl_sum = settings.downloads.format.clone();
            collapsible_section(ui, "set_dl", Icon::Download, "Downloads, Format, Local Music Folders & Cache", &dl_sum, vctx.pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Download Format:");
                    for (id, lbl) in [("best", "Original Best"), ("opus", "Opus"), ("m4a", "M4A / AAC"), ("mp3", "MP3 320k"), ("flac", "FLAC Lossless")] {
                        if pill_button(ui, None, lbl, settings.downloads.format == id, vctx.pal).clicked() {
                            settings.downloads.format = id.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Offline Mode (play only cached & downloaded songs)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.downloads.offline_mode, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Embed album artwork thumbnail in downloaded files");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.downloads.embed_thumbnail, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Folder: {}", if settings.downloads.directory.is_empty() { "Default Music/LiquidYTM" } else { &settings.downloads.directory }));
                    if pill_button(ui, Some(Icon::Folder), "Choose Folder", false, vctx.pal).clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            settings.downloads.directory = folder.to_string_lossy().to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Local Music Folders:");
                    if pill_button(ui, Some(Icon::Plus), "Add Folder", false, vctx.pal).clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            let s = folder.to_string_lossy().to_string();
                            if !settings.downloads.local_music_folders.contains(&s) {
                                settings.downloads.local_music_folders.push(s);
                                vctx.actions.push(ViewAction::SettingsChanged);
                                vctx.actions.push(ViewAction::ScanLocalFolders);
                            }
                        }
                    }
                    if pill_button(ui, Some(Icon::Refresh), "Rescan", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::ScanLocalFolders);
                    }
                });
                if let Some(cs) = cache_stats {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Audio Cache: {:.1} MB ({} files)", cs.used_bytes as f64 / 1_048_576.0, cs.file_count));
                        if pill_button(ui, Some(Icon::Trash), "Clear Cache", false, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::ClearCache);
                        }
                    });
                }
            });
            ui.add_space(8.0);

            let smart_sum = if settings.downloads.smart_downloads {
                format!("ON • {} playlist(s)", settings.downloads.smart_playlist_ids.len())
            } else {
                "Off".to_string()
            };
            collapsible_section(ui, "set_smart_dl", Icon::Refresh, "Auto-Download Playlists (Offline Sync)", &smart_sum, vctx.pal, |ui| {
                ui.label(
                    RichText::new("Automatically download any new or missing songs in selected playlists on startup and whenever you open them (2 concurrent downloads max).")
                        .size(12.0)
                        .color(vctx.pal.text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Enable Automatic Playlist Downloads");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.downloads.smart_downloads, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                            if settings.downloads.smart_downloads {
                                vctx.actions.push(ViewAction::SyncSmartDownloads);
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if pill_button(ui, Some(Icon::Refresh), "Sync Auto-Download Playlists Now", settings.downloads.smart_downloads, vctx.pal).clicked() {
                        if !settings.downloads.smart_downloads {
                            settings.downloads.smart_downloads = true;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                        vctx.actions.push(ViewAction::SyncSmartDownloads);
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Select Playlists to Keep Downloaded Offline").size(12.5).strong());
                ui.add_space(4.0);
                let mut candidates: Vec<(String, String)> = vec![("LM".to_string(), "Liked Music".to_string())];
                for pl in remote_playlists {
                    if !candidates.iter().any(|(id, _)| id == &pl.id) {
                        candidates.push((pl.id.clone(), pl.title.clone()));
                    }
                }
                for pl in local_playlists {
                    if !candidates.iter().any(|(id, _)| id == &pl.id) {
                        candidates.push((pl.id.clone(), format!("{} (Local)", pl.title)));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for (pid, title) in candidates {
                        let active = settings.downloads.smart_playlist_ids.iter().any(|x| x == &pid);
                        if pill_button(ui, if active { Some(Icon::Check) } else { Some(Icon::Plus) }, &title, active, vctx.pal).clicked() {
                            if active {
                                settings.downloads.smart_playlist_ids.retain(|x| x != &pid);
                            } else {
                                settings.downloads.smart_playlist_ids.push(pid);
                                settings.downloads.smart_downloads = true;
                                vctx.actions.push(ViewAction::SyncSmartDownloads);
                            }
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
            });
        }
        4 => {
            collapsible_section(ui, "set_acc", Icon::User, "YouTube Music Account & Pure-Rust Engine", if account.logged_in { "Signed in" } else { "Guest" }, vctx.pal, |ui| {
                ui.label(format!("Account: {} ({})", account.name.as_deref().unwrap_or(if account.logged_in { "Signed in" } else { "Guest Mode" }), account.auth_source));
                if account.logged_in {
                    if pill_button(ui, Some(Icon::Close), "Sign Out", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::Logout);
                    }
                } else {
                    ui.label(RichText::new("Paste Netscape cookies.txt or raw Cookie header from music.youtube.com, or pick a cookies.txt file:").size(12.0).color(vctx.pal.text_muted));
                    ui.add(egui::TextEdit::multiline(cookie_input).desired_rows(3).desired_width(f32::INFINITY));
                    ui.horizontal_wrapped(|ui| {
                        if pill_button(ui, Some(Icon::Check), "Import Cookies & Sign In", true, vctx.pal).clicked() && !cookie_input.trim().is_empty() {
                            vctx.actions.push(ViewAction::ImportCookies(cookie_input.clone()));
                            cookie_input.clear();
                        }
                        if pill_button(ui, Some(Icon::Folder), "Load cookies.txt File", false, vctx.pal).clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("Cookies", &["txt"]).pick_file() {
                                if let Ok(raw) = std::fs::read_to_string(&p) {
                                    vctx.actions.push(ViewAction::ImportCookies(raw));
                                }
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                if let Some(bin) = binaries {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("yt-dlp: {} • ffmpeg: {}", if bin.ytdlp_installed { "Ready" } else { "Missing" }, if bin.ffmpeg_installed { "Ready" } else { "Missing" }));
                        if pill_button(ui, Some(Icon::Refresh), "Update yt-dlp", false, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::UpdateYtDlp);
                        }
                        if pill_button(ui, Some(Icon::Refresh), "Check App Updates", false, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::CheckUpdates);
                        }
                    });
                }
                if let Some(up) = update_info {
                    ui.label(RichText::new(if up.update_available {
                        format!("Update available: v{} (current v{})", up.latest_version, up.current_version)
                    } else {
                        format!("You're up to date (v{})", up.current_version)
                    }).color(vctx.pal.accent));
                }
            });
        }
        _ => {
            let entries = logger::get_entries();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("100% Pure-Rust Engine Logs ({} entries • Zero WebView2)", entries.len())).size(13.0).color(vctx.pal.text_muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill_button(ui, Some(Icon::Trash), "Clear Logs", false, vctx.pal).clicked() {
                        logger::clear();
                    }
                    if pill_button(ui, Some(Icon::Download), "Export to Desktop", false, vctx.pal).clicked() {
                        let txt = logger::format_plain_text("LiquidYTM 100% Pure-Rust Native Engine\n");
                        let dest = dirs::desktop_dir().unwrap_or_default().join("liquidytm-native-logs.txt");
                        let _ = std::fs::write(&dest, txt);
                        vctx.actions.push(ViewAction::Toast(format!("Exported logs to {}", dest.display())));
                    }
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("logs_scroll").max_height(430.0).show(ui, |ui| {
                for e in entries.iter().rev().take(150) {
                    let col = match e.level.as_str() {
                        "ERROR" => Color32::from_rgb(248, 113, 113),
                        "WARN" => Color32::from_rgb(251, 191, 36),
                        _ => vctx.pal.text_muted,
                    };
                    ui.label(RichText::new(format!("[{}] [{}] {}: {}", e.timestamp, e.level, e.scope, e.message)).size(11.5).monospace().color(col));
                }
            });
        }
    }
}
