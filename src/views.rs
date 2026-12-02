use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

use crate::backend::{ArtworkCache, NativeBackend};
use crate::data::{BUILTIN_RADIO, TASTE_VIBES};
use crate::icons::{icon_button, paint_icon, Icon};
use crate::innertube::shelf_item_to_track;
use crate::models::{
    ArtistDetail, DownloadItem, ExploreResponse, HomeResponse, ListeningStats,
    LocalPlaylistSummary, PinnedItem, PlaylistDetail, RadioStation, SearchResponse, Shelf,
    ShelfItem, Track,
};
use crate::theme::{blend_color, glass_panel_frame, paint_app_loader, with_alpha, Palette};
use crate::widgets::{
    horizontal_carousel, media_card, page_loader_center, paint_artwork, pill_button, sleek_slider,
    styled_search_input, track_row, truncate_chars, TrackRowAction,
};

#[derive(Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Explore,
    Search { query: String, filter: String },
    Library { tab: usize },
    Playlist { id: String, is_local: bool, smart_kind: Option<String> },
    Artist { browse_id: String },
    Stats,
    Radio,
    Galaxy,
    Downloads,
    Settings { tab: usize },
}

pub enum ViewAction {
    Navigate(Route),
    Toast(String),
    PlayTrack(Track, Option<Vec<Track>>),
    PlayNext(Track),
    AddToQueue(Track),
    StartRadio(Track),
    LikeTrack(Track),
    DownloadTrack(Track),
    DownloadPlaylist(String, Vec<Track>),
    ToggleAutoDownloadPlaylist(String, String, Vec<Track>),
    SyncSmartDownloads,
    CancelDownload(String),
    CancelAllDownloads,
    RemoveDownloadEntry(String),
    OpenAddToPlaylist(Track),
    CopyTrackLink(Track),
    RefreshHome(Option<String>),
    RefreshExplore,
    RefreshStats,
    RefreshLibraries,
    TogglePin(PinnedItem),
    Unpin(String),
    SubscribeArtist(String, bool),
    PlayLiveRadio(RadioStation),
    AddCustomRadio(RadioStation),
    DeleteCustomRadio(String),
    ReorderPlaylist { id: String, tracks: Vec<Track> },
    RemoveFromLocalPlaylist { playlist_id: String, video_id: String },
    ExportPlaylist(PlaylistDetail),
    ImportPlaylistFile,
    OpenCreatePlaylist,
    SettingsChanged,
    ImportCookies(String),
    Logout,
    ClearCache,
    ScanLocalFolders,
    UpdateYtDlp,
    CheckUpdates,
    TriggerTasteCycle,
    BuildTasteVibe(String, String, String, u32),
}

pub struct ViewCtx<'a> {
    pub backend: &'a Arc<NativeBackend>,
    pub art: &'a mut ArtworkCache,
    pub egui_ctx: &'a egui::Context,
    pub pal: Palette,
    pub current_track_id: Option<&'a str>,
    pub is_playing: bool,
    pub loader_style: &'a str,
    pub auto_scroll: bool,
    pub eco_mode: bool,
    pub vinyl_sleeve: bool,
    pub active_downloads: &'a [DownloadItem],
    pub downloaded_vids: &'a std::collections::HashSet<String>,
    pub actions: Vec<ViewAction>,
}

fn render_inline_download_strip(ui: &mut Ui, vctx: &mut ViewCtx<'_>, video_id: &str) {
    let Some(dl) = vctx
        .active_downloads
        .iter()
        .find(|d| d.video_id == video_id && (d.status == "downloading" || d.status == "queued"))
    else {
        return;
    };
    let is_active = dl.status == "downloading";
    let pct = dl.progress.clamp(0.0, 100.0);
    let dl_id = dl.id.clone();
    let mut info = if is_active {
        if pct > 0.1 {
            format!("Downloading {:.0}%", pct)
        } else {
            "Downloading • Connecting…".to_string()
        }
    } else {
        "Queued for download…".to_string()
    };
    if is_active && !dl.speed.is_empty() {
        info.push_str(&format!(" • {}", dl.speed));
    }
    if is_active && !dl.eta.is_empty() {
        info.push_str(&format!(" • ETA {}", dl.eta));
    }

    egui::Frame::NONE
        .fill(with_alpha(vctx.pal.accent, if is_active { 22 } else { 10 }))
        .stroke(Stroke::new(1.0_f32, with_alpha(vctx.pal.accent, if is_active { 95 } else { 45 })))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if is_active {
                    paint_app_loader(ui, 12.0, vctx.loader_style, vctx.pal.accent);
                }
                ui.label(
                    RichText::new(info)
                        .size(11.0)
                        .strong()
                        .color(if is_active { vctx.pal.accent } else { vctx.pal.text_muted }),
                );
                let bar_w = (ui.available_width() - 82.0).clamp(60.0, 260.0);
                let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 5.0), Sense::hover());
                ui.painter().rect_filled(bar_r, CornerRadius::same(3), vctx.pal.border_strong);
                if is_active && pct > 0.1 {
                    let fw = bar_r.width() * (pct / 100.0);
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_r.min, Vec2::new(fw.max(4.0), 5.0)),
                        CornerRadius::same(3),
                        vctx.pal.accent,
                    );
                } else if is_active {
                    let phase = (ui.input(|i| i.time) as f32 * 0.75).fract();
                    let seg_w = bar_r.width() * 0.34;
                    let sx = bar_r.left() + (bar_r.width() + seg_w) * phase - seg_w;
                    let fill_r = Rect::from_min_max(
                        Pos2::new(sx.max(bar_r.left()), bar_r.top()),
                        Pos2::new((sx + seg_w).min(bar_r.right()), bar_r.bottom()),
                    );
                    if fill_r.width() > 1.0 {
                        ui.painter().rect_filled(fill_r, CornerRadius::same(3), vctx.pal.accent);
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                } else {
                    let qw = bar_r.width() * 0.10;
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_r.min, Vec2::new(qw, 5.0)),
                        CornerRadius::same(3),
                        with_alpha(vctx.pal.text_muted, 110),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill_button(ui, Some(Icon::Close), "Cancel", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::CancelDownload(dl_id));
                    }
                });
            });
        });
    ui.add_space(3.0);
}

impl<'a> ViewCtx<'a> {
    pub fn tex(&mut self, url: &str, circle: bool) -> Option<egui::TextureId> {
        self.art.get_or_request(url, circle, self.backend.rt.handle(), &self.backend.tx, self.egui_ctx)
    }
}

fn dispatch_row_action(vctx: &mut ViewCtx<'_>, act: TrackRowAction, tr: Track, list: Option<Vec<Track>>) {
    match act {
        TrackRowAction::Play => vctx.actions.push(ViewAction::PlayTrack(tr, list)),
        TrackRowAction::PlayNext => vctx.actions.push(ViewAction::PlayNext(tr)),
        TrackRowAction::AddToQueue => vctx.actions.push(ViewAction::AddToQueue(tr)),
        TrackRowAction::Like => vctx.actions.push(ViewAction::LikeTrack(tr)),
        TrackRowAction::Download => vctx.actions.push(ViewAction::DownloadTrack(tr)),
        TrackRowAction::AddToPlaylist => vctx.actions.push(ViewAction::OpenAddToPlaylist(tr)),
        TrackRowAction::StartRadio => vctx.actions.push(ViewAction::StartRadio(tr)),
        TrackRowAction::OpenArtist(aid) => vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: aid })),
        TrackRowAction::CopyLink => vctx.actions.push(ViewAction::CopyTrackLink(tr)),
        _ => {}
    }
}

fn render_shelf(ui: &mut Ui, vctx: &mut ViewCtx<'_>, shelf: &Shelf, shelf_idx: usize, auto_scroll: bool) {
    ui.add_space(6.0);
    if let Some(strap) = shelf.strapline.as_deref().filter(|s| !s.is_empty()) {
        ui.label(RichText::new(strap.to_uppercase()).size(10.5).color(vctx.pal.text_muted));
    }
    ui.label(RichText::new(&shelf.title).size(20.0).strong().color(vctx.pal.text));
    ui.add_space(10.0);

    if shelf.kind == "quick_picks" {
        // Sleek 3-Column Compact Quick Picks Grid (just like YouTube Music!)
        let songs: Vec<Track> = shelf.items.iter().filter(|i| i.kind == "song" || i.kind == "video").map(shelf_item_to_track).collect();
        let cols_count = ((ui.available_width() / 285.0).floor() as usize).clamp(1, 3);
        let chunk_size = (shelf.items.len() + cols_count - 1) / cols_count.max(1);
        ui.columns(cols_count, |cols| {
            for (c_idx, col_ui) in cols.iter_mut().enumerate() {
                let start = c_idx * chunk_size;
                let end = (start + chunk_size).min(shelf.items.len());
                for idx in start..end {
                    let item = &shelf.items[idx];
                    let tex = vctx.tex(&item.thumbnail, item.kind == "artist");
                    if item.kind == "song" || item.kind == "video" {
                        let tr = shelf_item_to_track(item);
                        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
                        let is_dl = tr.is_downloaded || vctx.downloaded_vids.contains(&tr.video_id);
                        let act = track_row(
                            col_ui,
                            Id::new(("qp_row", shelf_idx, idx, &tr.video_id)),
                            &tr,
                            tex,
                            is_cur,
                            vctx.is_playing,
                            is_dl,
                            true,
                            false,
                            false,
                            false,
                            false,
                            vctx.pal,
                        );
                        dispatch_row_action(vctx, act, tr, Some(songs.clone()));
                    }
                }
            }
        });
    } else if shelf.kind == "list" {
        let songs: Vec<Track> = shelf.items.iter().filter(|i| i.kind == "song" || i.kind == "video").map(shelf_item_to_track).collect();
        for (idx, item) in shelf.items.iter().enumerate() {
            let tex = vctx.tex(&item.thumbnail, item.kind == "artist");
            if item.kind == "song" || item.kind == "video" {
                let tr = shelf_item_to_track(item);
                let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
                let is_dl = tr.is_downloaded || vctx.downloaded_vids.contains(&tr.video_id);
                let act = track_row(
                    ui,
                    Id::new(("lst_row", shelf_idx, idx, &tr.video_id)),
                    &tr,
                    tex,
                    is_cur,
                    vctx.is_playing,
                    is_dl,
                    false,
                    false,
                    false,
                    false,
                    false,
                    vctx.pal,
                );
                dispatch_row_action(vctx, act, tr, Some(songs.clone()));
            } else {
                let clicked = ui
                    .horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                        paint_artwork(ui.painter(), ar, tex, item.kind == "artist", vctx.pal);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&item.title).size(13.5).strong());
                            ui.label(RichText::new(&item.subtitle).size(11.5).color(vctx.pal.text_muted));
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .clicked();
                if clicked { open_shelf_item(vctx, item, shelf); }
            }
        }
    } else {
        let card_w = 176.0;
        let gap = 14.0;
        let total_w = shelf.items.len() as f32 * (card_w + gap);
        let row_h = card_w - 20.0 + 70.0;
        let pal = vctx.pal;
        let eco = vctx.eco_mode;
        let vinyl = vctx.vinyl_sleeve;
        let salt = format!("shelf_car_{}_{}", shelf_idx, shelf.title);
        horizontal_carousel(ui, &salt, auto_scroll, eco, pal, total_w, row_h, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, item) in shelf.items.iter().enumerate() {
                let is_artist = item.kind == "artist";
                let tex = vctx.tex(&item.thumbnail, is_artist);
                if media_card(
                    ui,
                    Id::new(("car_card", shelf_idx, idx, &item.id)),
                    &item.title,
                    &item.subtitle,
                    tex,
                    is_artist,
                    vinyl,
                    card_w,
                    pal,
                ) {
                    open_shelf_item(vctx, item, shelf);
                }
            }
        });
    }
    ui.add_space(18.0);
}

fn open_shelf_item(vctx: &mut ViewCtx<'_>, item: &ShelfItem, shelf: &Shelf) {
    if item.kind == "song" || item.kind == "video" {
        let list: Vec<Track> = shelf.items.iter().filter(|i| i.kind == "song" || i.kind == "video").map(shelf_item_to_track).collect();
        vctx.actions.push(ViewAction::PlayTrack(shelf_item_to_track(item), Some(list)));
    } else if item.kind == "artist" {
        vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: item.id.clone() }));
    } else {
        vctx.actions.push(ViewAction::Navigate(Route::Playlist { id: item.id.clone(), is_local: false, smart_kind: None }));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_home_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    home: Option<&HomeResponse>,
    loading: bool,
    error: Option<&str>,
    active_mood: &mut String,
    pinned: &[PinnedItem],
    recent: &[Track],
    taste_idx: isize,
    taste_busy: bool,
    vibe_open: &mut bool,
    vibe_id: &mut String,
    discovery_pct: &mut u32,
) {
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    ui.horizontal(|ui| {
        if let Some(h) = home {
            egui::ScrollArea::horizontal()
                .id_salt("home_moods")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if pill_button(ui, None, "All", active_mood.is_empty(), vctx.pal).clicked() {
                            active_mood.clear();
                            vctx.actions.push(ViewAction::RefreshHome(None));
                        }
                        for chip in &h.chips {
                            if pill_button(ui, None, &chip.title, *active_mood == chip.params, vctx.pal).clicked() {
                                if *active_mood == chip.params {
                                    active_mood.clear();
                                    vctx.actions.push(ViewAction::RefreshHome(None));
                                } else {
                                    *active_mood = chip.params.clone();
                                    vctx.actions.push(ViewAction::RefreshHome(Some(chip.params.clone())));
                                }
                            }
                        }
                    });
                });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Refresh, 30.0, false, vctx.pal.accent, vctx.pal.text_muted, hov_bg, "Refresh Home").clicked() {
                let m = if active_mood.is_empty() { None } else { Some(active_mood.clone()) };
                vctx.actions.push(ViewAction::RefreshHome(m));
            }
        });
    });
    ui.add_space(12.0);

    // Pinned Quick Launch Grid
    if !pinned.is_empty() {
        ui.label(RichText::new("PINNED").size(10.5).color(vctx.pal.text_muted));
        ui.label(RichText::new("Quick Launch").size(19.0).strong());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for item in pinned.iter().take(6) {
                let is_art = item.kind == "artist";
                let tex = vctx.tex(&item.thumbnail, is_art);
                egui::Frame::NONE
                    .fill(vctx.pal.card)
                    .stroke(Stroke::new(1.0_f32, vctx.pal.border))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(218.0);
                        ui.horizontal(|ui| {
                            let (ar, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                            paint_artwork(ui.painter(), ar, tex, is_art, vctx.pal);
                            let resp = ui
                                .vertical(|ui| {
                                    ui.label(RichText::new(truncate_chars(&item.title, 18)).size(13.0).strong());
                                    ui.label(RichText::new(truncate_chars(&item.subtitle, 20)).size(11.0).color(vctx.pal.text_muted));
                                })
                                .response
                                .interact(Sense::click());
                            if resp.clicked() {
                                if is_art {
                                    vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: item.id.clone() }));
                                } else {
                                    vctx.actions.push(ViewAction::Navigate(Route::Playlist {
                                        id: item.id.clone(),
                                        is_local: item.is_local,
                                        smart_kind: item.smart_kind.clone(),
                                    }));
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Close, 22.0, false, vctx.pal.accent, vctx.pal.text_muted, hov_bg, "Unpin").clicked() {
                                    vctx.actions.push(ViewAction::Unpin(item.id.clone()));
                                }
                            });
                        });
                    });
            }
        });
        ui.add_space(18.0);
    }

    // Listen Again & Recent (Scrollbar-free Arrow Carousel with Gentle Auto-Scroll!)
    if !recent.is_empty() {
        ui.label(RichText::new("JUMP BACK IN").size(10.5).color(vctx.pal.text_muted));
        ui.label(RichText::new("Listen Again & Recent").size(20.0).strong());
        ui.add_space(8.0);
        let card_w = 172.0;
        let gap = 14.0;
        let total_w = recent.len() as f32 * (card_w + gap);
        let row_h = card_w - 20.0 + 70.0;
        let pal = vctx.pal;
        let auto = vctx.auto_scroll;
        let eco = vctx.eco_mode;
        let vinyl = vctx.vinyl_sleeve;
        horizontal_carousel(ui, "home_recent_car", auto, eco, pal, total_w, row_h, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, tr) in recent.iter().enumerate() {
                let tex = vctx.tex(&tr.thumbnail, false);
                if media_card(ui, Id::new(("rec_card", idx, &tr.video_id)), &tr.title, &tr.artist, tex, false, vinyl, card_w, pal) {
                    vctx.actions.push(ViewAction::PlayTrack(tr.clone(), Some(recent.to_vec())));
                }
            }
        });
        ui.add_space(18.0);
    }

    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading YouTube Music Home, New Releases & Charts...", vctx.pal);
    } else if let Some(err) = error {
        glass_panel_frame(vctx.pal, 12).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
            ui.label(RichText::new("Could not reach YouTube Music").size(15.0).strong());
            ui.label(RichText::new(err).size(12.5).color(vctx.pal.text_muted));
            ui.add_space(8.0);
            if pill_button(ui, Some(Icon::Refresh), "Retry", true, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::RefreshHome(None));
            }
        });
    } else if let Some(h) = home {
        for (i, shelf) in h.shelves.iter().enumerate() {
            let lower = shelf.title.to_lowercase();
            let auto = vctx.auto_scroll && (i == 0 || lower.contains("listen again") || lower.contains("forgotten") || lower.contains("mixed") || lower.contains("new release"));
            render_shelf(ui, vctx, shelf, i, auto);
        }
    }

    ui.add_space(80.0);

    // Fixed Bottom-Right "Play My Taste" FAB + Vibe Mixer (Order::Middle -> ALWAYS BELOW PlayerBar Popovers!)
    let screen = vctx.egui_ctx.screen_rect();
    let mut just_opened_vibe = false;
    let fab_anchor = Pos2::new((screen.right() - 20.0).max(200.0), (screen.bottom() - 108.0).max(100.0));
    let fab_area = egui::Area::new(Id::new("home_taste_fab"))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(fab_anchor)
        .show(vctx.egui_ctx, |ui| {
            ui.horizontal(|ui| {
                if pill_button(ui, Some(Icon::Sliders), "", *vibe_open, vctx.pal).on_hover_text("Vibe Mixer").clicked() {
                    *vibe_open = !*vibe_open;
                    if *vibe_open { just_opened_vibe = true; }
                }
                let lbl = if taste_idx < 0 {
                    "Play My Taste".to_string()
                } else {
                    format!("{}  >", TASTE_VIBES[taste_idx as usize % TASTE_VIBES.len()].1)
                };
                if taste_busy {
                    egui::Frame::NONE
                        .fill(vctx.pal.accent)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                paint_app_loader(ui, 15.0, vctx.loader_style, Color32::WHITE);
                                ui.label(RichText::new("Mixing...").size(12.5).strong().color(Color32::WHITE));
                            });
                        });
                } else if pill_button(ui, Some(Icon::Dices), &lbl, true, vctx.pal).clicked() {
                    vctx.actions.push(ViewAction::TriggerTasteCycle);
                }
            });
        });
    let fab_rect = fab_area.response.rect;

    if *vibe_open {
        let mix_anchor = Pos2::new((screen.right() - 20.0).max(320.0), (fab_rect.top() - 10.0).max(160.0));
        let mix_area = egui::Area::new(Id::new("home_vibe_mixer"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(mix_anchor)
            .show(vctx.egui_ctx, |ui| {
                glass_panel_frame(vctx.pal, 14)
                    .fill(vctx.pal.surface)
                    .stroke(Stroke::new(1.0_f32, vctx.pal.border_strong))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(304.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Vibe Mixer").size(14.5).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Close, 24.0, false, vctx.pal.accent, vctx.pal.text_muted, hov_bg, "Close").clicked() {
                                    *vibe_open = false;
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for (id, label, _) in TASTE_VIBES {
                                if pill_button(ui, None, label, *vibe_id == *id, vctx.pal).clicked() {
                                    *vibe_id = (*id).to_string();
                                }
                            }
                        });
                        ui.add_space(10.0);
                        ui.label(RichText::new(format!("Favorites {}%  /  Discovery {}%", 100 - *discovery_pct, *discovery_pct)).size(12.0).color(vctx.pal.text_muted));
                        let mut d = *discovery_pct as f32;
                        if sleek_slider(ui, &mut d, 0.0..=100.0, 272.0, vctx.pal) {
                            *discovery_pct = d.round() as u32;
                        }
                        ui.add_space(10.0);
                        if pill_button(ui, Some(Icon::Play), "Build & Play Vibe Queue", true, vctx.pal).clicked() {
                            if let Some((id, label, q)) = TASTE_VIBES.iter().find(|v| v.0 == vibe_id.as_str()).or(TASTE_VIBES.first()) {
                                *vibe_open = false;
                                vctx.actions.push(ViewAction::BuildTasteVibe((*id).to_string(), (*label).to_string(), (*q).to_string(), *discovery_pct));
                            }
                        }
                    });
            });
        // Click outside to close Vibe Mixer
        if !just_opened_vibe && vctx.egui_ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = vctx.egui_ctx.input(|i| i.pointer.interact_pos()) {
                if !mix_area.response.rect.contains(pos) && !fab_rect.contains(pos) {
                    *vibe_open = false;
                }
            }
        }
    }
}

pub fn show_explore_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, explore: Option<&ExploreResponse>, loading: bool) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading Charts, New Releases & Moods...", vctx.pal);
        return;
    }
    if let Some(ex) = explore {
        if !ex.moods.is_empty() {
            ui.label(RichText::new("Moods & Genres").size(20.0).strong());
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for m in &ex.moods {
                    if pill_button(ui, None, &m.title, false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::Navigate(Route::Search {
                            query: format!("{} music", m.title),
                            filter: "playlists".to_string(),
                        }));
                    }
                }
            });
            ui.add_space(16.0);
        }
        for (i, sh) in ex.shelves.iter().enumerate() {
            render_shelf(ui, vctx, sh, 100 + i, false);
        }
    } else if pill_button(ui, Some(Icon::Refresh), "Load Explore", true, vctx.pal).clicked() {
        vctx.actions.push(ViewAction::RefreshExplore);
    }
}

pub fn show_search_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, query: &str, filter: &str, result: Option<&SearchResponse>, loading: bool) {
    ui.horizontal_wrapped(|ui| {
        for (f, label) in [
            ("all", "All"),
            ("songs", "Songs"),
            ("videos", "Videos"),
            ("albums", "Albums"),
            ("artists", "Artists"),
            ("playlists", "Playlists"),
        ] {
            if pill_button(ui, None, label, filter == f, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::Navigate(Route::Search { query: query.to_string(), filter: f.to_string() }));
            }
        }
    });
    ui.add_space(12.0);
    if loading {
        page_loader_center(ui, vctx.loader_style, &format!("Searching YouTube Music for \"{query}\"..."), vctx.pal);
        return;
    }
    if let Some(res) = result {
        if let Some(top) = &res.top_result {
            ui.label(RichText::new("Top Result").size(19.0).strong());
            ui.add_space(6.0);
            let is_art = top.kind == "artist";
            let tex = vctx.tex(&top.thumbnail, is_art);
            glass_panel_frame(vctx.pal, 12).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(78.0), Sense::hover());
                    paint_artwork(ui.painter(), ar, tex, is_art, vctx.pal);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&top.title).size(19.0).strong());
                        ui.label(RichText::new(&top.subtitle).size(13.0).color(vctx.pal.text_muted));
                        ui.add_space(8.0);
                        if pill_button(ui, Some(Icon::Play), "Open / Play", true, vctx.pal).clicked() {
                            let dummy = Shelf { title: String::new(), strapline: None, kind: String::new(), items: vec![top.clone()] };
                            open_shelf_item(vctx, top, &dummy);
                        }
                    });
                });
            });
            ui.add_space(16.0);
        }
        for (i, sh) in res.shelves.iter().enumerate() {
            render_shelf(ui, vctx, sh, 200 + i, false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_library_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    tab: &mut usize,
    local_playlists: &[LocalPlaylistSummary],
    remote_playlists: &[ShelfItem],
    liked: &[Track],
    downloads: &[Track],
    local_tracks: &[Track],
    history: &[Track],
) {
    let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    ui.horizontal_wrapped(|ui| {
        for (i, lbl) in ["Playlists", "Liked Songs", "Downloads", "Local Files", "History"].iter().enumerate() {
            if pill_button(ui, None, lbl, *tab == i, vctx.pal).clicked() {
                *tab = i;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, Some(Icon::Plus), "New Playlist", true, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::OpenCreatePlaylist);
            }
            if pill_button(ui, Some(Icon::Folder), "Import .m3u8/.json", false, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::ImportPlaylistFile);
            }
            if icon_button(ui, Icon::Refresh, 30.0, false, vctx.pal.accent, vctx.pal.text_muted, hov_bg, "Sync library").clicked() {
                vctx.actions.push(ViewAction::RefreshLibraries);
            }
        });
    });
    ui.add_space(14.0);

    match *tab {
        0 => {
            ui.label(RichText::new("Smart Mixes").size(16.0).strong());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (ic, sk, lbl) in [
                    (Icon::Flame, "most_played", "Most Played"),
                    (Icon::Download, "recently_downloaded", "Recently Downloaded"),
                    (Icon::Sparkles, "forgotten_favorites", "Forgotten Favorites"),
                ] {
                    if pill_button(ui, Some(ic), lbl, false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::Navigate(Route::Playlist {
                            id: format!("smart_{sk}"),
                            is_local: true,
                            smart_kind: Some(sk.to_string()),
                        }));
                    }
                }
            });
            ui.add_space(16.0);
            ui.label(RichText::new("Your Playlists").size(16.0).strong());
            ui.add_space(8.0);
            let vinyl = vctx.vinyl_sleeve;
            ui.horizontal_wrapped(|ui| {
                for pl in local_playlists {
                    let tex = pl.thumbnail.as_deref().and_then(|u| vctx.tex(u, false));
                    if media_card(ui, Id::new(("lib_loc", &pl.id)), &pl.title, &format!("Local • {} songs", pl.track_count), tex, false, vinyl, 170.0, vctx.pal) {
                        vctx.actions.push(ViewAction::Navigate(Route::Playlist { id: pl.id.clone(), is_local: true, smart_kind: None }));
                    }
                }
                for pl in remote_playlists {
                    let tex = vctx.tex(&pl.thumbnail, false);
                    if media_card(ui, Id::new(("lib_rem", &pl.id)), &pl.title, &pl.subtitle, tex, false, vinyl, 170.0, vctx.pal) {
                        vctx.actions.push(ViewAction::Navigate(Route::Playlist { id: pl.id.clone(), is_local: false, smart_kind: None }));
                    }
                }
            });
        }
        1 => render_track_list(ui, vctx, liked, "lib_liked"),
        2 => render_track_list(ui, vctx, downloads, "lib_dl"),
        3 => {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} local audio files", local_tracks.len())).color(vctx.pal.text_muted));
                if pill_button(ui, Some(Icon::Refresh), "Rescan Folders", false, vctx.pal).clicked() {
                    vctx.actions.push(ViewAction::ScanLocalFolders);
                }
            });
            ui.add_space(8.0);
            render_track_list(ui, vctx, local_tracks, "lib_local");
        }
        _ => render_track_list(ui, vctx, history, "lib_hist"),
    }
}

fn render_track_list(ui: &mut Ui, vctx: &mut ViewCtx<'_>, tracks: &[Track], salt: &str) {
    if tracks.is_empty() {
        ui.label(RichText::new("No songs here yet.").color(vctx.pal.text_muted));
        return;
    }
    for (i, tr) in tracks.iter().enumerate() {
        let tex = vctx.tex(&tr.thumbnail, false);
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        let is_dl = tr.is_downloaded || vctx.downloaded_vids.contains(&tr.video_id);
        let act = track_row(ui, Id::new((salt, i, &tr.video_id)), tr, tex, is_cur, vctx.is_playing, is_dl, false, false, false, false, false, vctx.pal);
        dispatch_row_action(vctx, act, tr.clone(), Some(tracks.to_vec()));
        render_inline_download_strip(ui, vctx, &tr.video_id);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_playlist_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    detail: Option<&PlaylistDetail>,
    loading: bool,
    reorder_mode: &mut bool,
    filter_text: &mut String,
    sort_key: &mut usize,
    is_pinned: bool,
    is_auto_download: bool,
) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading playlist...", vctx.pal);
        return;
    }
    let Some(pl) = detail else {
        ui.label(RichText::new("Playlist not found.").color(vctx.pal.text_muted));
        return;
    };

    let hero_tex = vctx.tex(&pl.thumbnail, false);
    glass_panel_frame(vctx.pal, 14).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (ar, _) = ui.allocate_exact_size(Vec2::splat(136.0), Sense::hover());
            paint_artwork(ui.painter(), ar, hero_tex, false, vctx.pal);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(if pl.is_album { "ALBUM" } else if pl.is_local { "LOCAL PLAYLIST" } else { "PLAYLIST" }).size(11.0).color(vctx.pal.accent).strong());
                ui.label(RichText::new(&pl.title).size(24.0).strong());
                ui.label(RichText::new(&pl.subtitle).size(13.0).color(vctx.pal.text_muted));
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if pill_button(ui, Some(Icon::Play), "Play All", true, vctx.pal).clicked() {
                        if let Some(first) = pl.tracks.first() {
                            vctx.actions.push(ViewAction::PlayTrack(first.clone(), Some(pl.tracks.clone())));
                        }
                    }
                    if pill_button(ui, Some(Icon::Shuffle), "Smart Shuffle", false, vctx.pal).clicked() && !pl.tracks.is_empty() {
                        // Artist-spread smart shuffle so the same artist doesn't play back-to-back
                        let mut by_artist: std::collections::HashMap<String, Vec<Track>> = std::collections::HashMap::new();
                        for t in &pl.tracks {
                            by_artist.entry(t.artist.to_lowercase()).or_default().push(t.clone());
                        }
                        let mut groups: Vec<Vec<Track>> = by_artist.into_values().collect();
                        let seed = chrono::Utc::now().timestamp_millis().unsigned_abs() as usize;
                        for g in &mut groups {
                            for i in (1..g.len()).rev() {
                                let j = (seed.wrapping_mul(i + 19)) % (i + 1);
                                g.swap(i, j);
                            }
                        }
                        groups.sort_by(|a, b| b.len().cmp(&a.len()));
                        let mut spread = Vec::with_capacity(pl.tracks.len());
                        while groups.iter().any(|g| !g.is_empty()) {
                            for g in &mut groups {
                                if let Some(tr) = g.pop() {
                                    spread.push(tr);
                                }
                            }
                        }
                        if !spread.is_empty() {
                            vctx.actions.push(ViewAction::PlayTrack(spread[0].clone(), Some(spread)));
                        }
                    }
                    if pl.is_local && !pl.id.starts_with("smart_") && pill_button(ui, Some(Icon::Trash), "Deduplicate", false, vctx.pal).clicked() {
                        let mut seen = std::collections::HashSet::new();
                        let deduped: Vec<Track> = pl.tracks.iter().filter(|t| seen.insert(t.video_id.clone())).cloned().collect();
                        if deduped.len() < pl.tracks.len() {
                            let removed = pl.tracks.len() - deduped.len();
                            vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: deduped });
                            vctx.actions.push(ViewAction::Toast(format!("Removed {removed} duplicate track(s)")));
                        } else {
                            vctx.actions.push(ViewAction::Toast("No duplicates found in this playlist".to_string()));
                        }
                    }
                    if pill_button(ui, Some(Icon::MoveTop), if *reorder_mode { "Done Reordering" } else { "Reorder / Drag" }, *reorder_mode, vctx.pal).clicked() {
                        *reorder_mode = !*reorder_mode;
                    }
                    if !pl.tracks.is_empty() && pill_button(ui, Some(Icon::Download), "Download All", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::DownloadPlaylist(pl.title.clone(), pl.tracks.clone()));
                    }
                    if !pl.id.starts_with("smart_") {
                        let auto_lbl = if is_auto_download { "Auto-Download: ON" } else { "Auto-Download" };
                        let auto_ic = if is_auto_download { Icon::Check } else { Icon::Refresh };
                        if pill_button(ui, Some(auto_ic), auto_lbl, is_auto_download, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::ToggleAutoDownloadPlaylist(
                                pl.id.clone(),
                                pl.title.clone(),
                                pl.tracks.clone(),
                            ));
                        }
                    }
                    if pill_button(ui, Some(Icon::Pin), if is_pinned { "Pinned" } else { "Pin to Home" }, is_pinned, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::TogglePin(PinnedItem {
                            kind: if pl.is_album { "album".to_string() } else { "playlist".to_string() },
                            id: pl.id.clone(),
                            title: pl.title.clone(),
                            subtitle: pl.subtitle.clone(),
                            thumbnail: pl.thumbnail.clone(),
                            is_local: pl.is_local,
                            smart_kind: None,
                        }));
                    }
                    if pill_button(ui, Some(Icon::Download), "Export", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::ExportPlaylist(pl.clone()));
                    }
                });
            });
        });
    });

    ui.add_space(14.0);
    // Spacious Playlist Search & Multi-Order Sort Bar
    let search_w = (ui.available_width() * 0.42).clamp(260.0, 420.0);
    ui.horizontal_wrapped(|ui| {
        styled_search_input(ui, filter_text, "Search songs or artists in this playlist...", search_w, vctx.pal);
        ui.add_space(10.0);
        for (i, lbl) in [
            (0usize, "Custom"),
            (1, "Newest / Reverse"),
            (2, "Title A–Z"),
            (3, "Title Z–A"),
            (4, "Artist A–Z"),
            (5, "Album A–Z"),
            (6, "Longest"),
            (7, "Shortest"),
            (8, "Downloaded First"),
            (9, "Liked First"),
        ] {
            if pill_button(ui, None, lbl, *sort_key == i, vctx.pal).clicked() {
                *sort_key = i;
            }
        }
    });
    ui.add_space(10.0);

    let q = filter_text.trim().to_lowercase();
    let mut visible: Vec<(usize, &Track)> = pl
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| q.is_empty() || t.title.to_lowercase().contains(&q) || t.artist.to_lowercase().contains(&q))
        .collect();
    match *sort_key {
        1 => visible.reverse(),
        2 => visible.sort_by(|a, b| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase())),
        3 => visible.sort_by(|a, b| b.1.title.to_lowercase().cmp(&a.1.title.to_lowercase())),
        4 => visible.sort_by(|a, b| {
            a.1.artist
                .to_lowercase()
                .cmp(&b.1.artist.to_lowercase())
                .then_with(|| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase()))
        }),
        5 => visible.sort_by(|a, b| {
            let aa = a.1.album.as_deref().unwrap_or("~~~").to_lowercase();
            let ba = b.1.album.as_deref().unwrap_or("~~~").to_lowercase();
            aa.cmp(&ba).then_with(|| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase()))
        }),
        6 => visible.sort_by(|a, b| b.1.duration_secs.cmp(&a.1.duration_secs)),
        7 => visible.sort_by(|a, b| a.1.duration_secs.cmp(&b.1.duration_secs)),
        8 => visible.sort_by(|a, b| {
            let ad = a.1.is_downloaded || vctx.downloaded_vids.contains(&a.1.video_id);
            let bd = b.1.is_downloaded || vctx.downloaded_vids.contains(&b.1.video_id);
            bd.cmp(&ad).then_with(|| a.0.cmp(&b.0))
        }),
        9 => visible.sort_by(|a, b| {
            let al = a.1.like_status.as_deref() == Some("LIKE");
            let bl = b.1.like_status.as_deref() == Some("LIKE");
            bl.cmp(&al).then_with(|| a.0.cmp(&b.0))
        }),
        _ => {}
    }

    if pl.is_local && !pl.id.starts_with("smart_") && *sort_key != 0 && q.is_empty() && visible.len() > 1 {
        ui.horizontal(|ui| {
            if pill_button(ui, Some(Icon::Check), "Save This Sort Order to Playlist", true, vctx.pal).clicked() {
                let ordered: Vec<Track> = visible.iter().map(|(_, t)| (*t).clone()).collect();
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: ordered });
                *sort_key = 0;
                vctx.actions.push(ViewAction::Toast("Saved new playlist order!".to_string()));
            }
        });
        ui.add_space(6.0);
    }

    let len = pl.tracks.len();
    let dnd_enabled = *reorder_mode && q.is_empty() && *sort_key == 0 && len > 1;
    let drag_id = Id::new(("pl_drag_src", &pl.id));
    let mut drag_src: Option<usize> = if dnd_enabled {
        ui.ctx().data_mut(|d| d.get_temp(drag_id))
    } else {
        None
    };
    let mut drop_dst: Option<usize> = None;
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_released = ui.input(|i| i.pointer.any_released());

    if dnd_enabled {
        ui.label(
            RichText::new("Drag the ≡ handle on the left of any song (or use arrows) to reorder tracks")
                .size(11.5)
                .color(vctx.pal.accent),
        );
        ui.add_space(6.0);
    }

    for (orig_idx, tr) in visible {
        let tex = vctx.tex(&tr.thumbnail, false);
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        let is_dl = tr.is_downloaded || vctx.downloaded_vids.contains(&tr.video_id);
        let is_dragged = drag_src == Some(orig_idx);

        let mut act = TrackRowAction::None;
        let row_rect = if dnd_enabled {
            let hr = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (h_rect, h_resp) = ui.allocate_exact_size(Vec2::new(24.0, 56.0), Sense::drag());
                let h_col = if is_dragged || h_resp.hovered() {
                    vctx.pal.accent
                } else {
                    with_alpha(vctx.pal.text_muted, 165)
                };
                for dy in [-5.0, 0.0, 5.0] {
                    ui.painter().line_segment(
                        [Pos2::new(h_rect.left() + 5.0, h_rect.center().y + dy), Pos2::new(h_rect.right() - 5.0, h_rect.center().y + dy)],
                        Stroke::new(1.8_f32, h_col),
                    );
                }
                if h_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                if h_resp.drag_started() {
                    drag_src = Some(orig_idx);
                }
                act = track_row(
                    ui,
                    Id::new(("pl_row", &pl.id, orig_idx, &tr.video_id)),
                    tr,
                    tex,
                    is_cur,
                    vctx.is_playing,
                    is_dl,
                    false,
                    *reorder_mode,
                    orig_idx > 0,
                    orig_idx + 1 < len,
                    pl.is_local && !pl.id.starts_with("smart_"),
                    vctx.pal,
                );
            });
            hr.response.rect
        } else {
            let start_y = ui.cursor().top();
            act = track_row(
                ui,
                Id::new(("pl_row", &pl.id, orig_idx, &tr.video_id)),
                tr,
                tex,
                is_cur,
                vctx.is_playing,
                is_dl,
                false,
                *reorder_mode,
                orig_idx > 0,
                orig_idx + 1 < len,
                pl.is_local && !pl.id.starts_with("smart_"),
                vctx.pal,
            );
            Rect::from_min_max(Pos2::new(ui.min_rect().left(), start_y), Pos2::new(ui.min_rect().right(), ui.cursor().top()))
        };

        if dnd_enabled {
            if is_dragged {
                ui.painter().rect_stroke(
                    row_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.5_f32, vctx.pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if let (Some(src), Some(pos)) = (drag_src, pointer_pos) {
                if pos.y >= row_rect.top() && pos.y <= row_rect.bottom() && pos.x >= row_rect.left() && pos.x <= row_rect.right() {
                    drop_dst = Some(orig_idx);
                    if src != orig_idx {
                        let y = if src < orig_idx { row_rect.bottom() } else { row_rect.top() };
                        ui.painter().line_segment(
                            [Pos2::new(row_rect.left() + 4.0, y), Pos2::new(row_rect.right() - 4.0, y)],
                            Stroke::new(2.5_f32, vctx.pal.accent),
                        );
                        ui.painter().circle_filled(Pos2::new(row_rect.left() + 4.0, y), 4.0, vctx.pal.accent);
                    }
                }
            }
        }

        match act {
            TrackRowAction::MoveTop if orig_idx > 0 => {
                let mut next = pl.tracks.clone();
                let item = next.remove(orig_idx);
                next.insert(0, item);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::MoveUp if orig_idx > 0 => {
                let mut next = pl.tracks.clone();
                next.swap(orig_idx, orig_idx - 1);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::MoveDown if orig_idx + 1 < len => {
                let mut next = pl.tracks.clone();
                next.swap(orig_idx, orig_idx + 1);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::Remove => {
                vctx.actions.push(ViewAction::RemoveFromLocalPlaylist { playlist_id: pl.id.clone(), video_id: tr.video_id.clone() });
            }
            other => dispatch_row_action(vctx, other, tr.clone(), Some(pl.tracks.clone())),
        }
        render_inline_download_strip(ui, vctx, &tr.video_id);
    }

    if dnd_enabled {
        if let Some(src) = drag_src {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if pointer_released {
                if let Some(dst) = drop_dst {
                    if src != dst && src < pl.tracks.len() && dst < pl.tracks.len() {
                        let mut next = pl.tracks.clone();
                        let item = next.remove(src);
                        next.insert(dst, item);
                        vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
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
}

pub fn show_artist_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, artist: Option<&ArtistDetail>, loading: bool) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading artist...", vctx.pal);
        return;
    }
    let Some(ar) = artist else {
        ui.label(RichText::new("Artist not found.").color(vctx.pal.text_muted));
        return;
    };
    let tex = vctx.tex(&ar.thumbnail, true);
    glass_panel_frame(vctx.pal, 14).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(118.0), Sense::hover());
            paint_artwork(ui.painter(), r, tex, true, vctx.pal);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("ARTIST").size(11.0).color(vctx.pal.accent).strong());
                ui.label(RichText::new(&ar.name).size(26.0).strong());
                if let Some(subs) = &ar.subscribers {
                    ui.label(RichText::new(subs).size(13.0).color(vctx.pal.text_muted));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, Some(Icon::Play), "Play Top Songs", true, vctx.pal).clicked() {
                        if let Some(first) = ar.top_songs.first() {
                            vctx.actions.push(ViewAction::PlayTrack(first.clone(), Some(ar.top_songs.clone())));
                        }
                    }
                    if let Some(cid) = &ar.channel_id {
                        if pill_button(ui, Some(if ar.subscribed { Icon::Check } else { Icon::Plus }), if ar.subscribed { "Subscribed" } else { "Subscribe" }, ar.subscribed, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::SubscribeArtist(cid.clone(), !ar.subscribed));
                        }
                    }
                });
            });
        });
    });
    ui.add_space(14.0);
    if !ar.top_songs.is_empty() {
        ui.label(RichText::new("Top Songs").size(19.0).strong());
        ui.add_space(6.0);
        render_track_list(ui, vctx, &ar.top_songs, "artist_top");
        ui.add_space(16.0);
    }
    for (i, sh) in ar.shelves.iter().enumerate() {
        render_shelf(ui, vctx, sh, 300 + i, false);
    }
}

pub fn show_stats_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, stats: Option<&ListeningStats>, loading: bool) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading your listening insights...", vctx.pal);
        return;
    }
    let Some(st) = stats else {
        ui.label(RichText::new("Play songs in LiquidYTM to build your local Listening Wrapped!").color(vctx.pal.text_muted));
        return;
    };

    let tab_id = Id::new("stats_sub_tab");
    let mut sub_tab = ui.ctx().data_mut(|d| d.get_temp::<usize>(tab_id).unwrap_or(0));

    // Clean Header Row
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("LOCAL WRAPPED & ANALYTICS").size(10.5).color(vctx.pal.text_muted));
            ui.label(RichText::new("Listening Stats").size(26.0).strong());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, Some(Icon::Refresh), "Refresh", false, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::RefreshStats);
            }
        });
    });
    ui.add_space(12.0);

    // Aligned Segmented Sub-Tabs
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, (ic, lbl)) in [
            (Icon::BarChart, "Overview"),
            (Icon::ListMusic, "Top Tracks"),
            (Icon::User, "Top Artists"),
            (Icon::Disc, "Top Albums"),
        ]
        .iter()
        .enumerate()
        {
            if pill_button(ui, Some(*ic), lbl, sub_tab == i, vctx.pal).clicked() {
                sub_tab = i;
                ui.ctx().data_mut(|d| d.insert_temp(tab_id, sub_tab));
            }
        }
    });
    ui.add_space(16.0);

    // Persona Hero Banner (strictly padded, clean typography)
    egui::Frame::NONE
        .fill(blend_color(vctx.pal.card, vctx.pal.accent, 0.14))
        .stroke(Stroke::new(1.0_f32, with_alpha(vctx.pal.accent, 110)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).max(300.0));
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter().rect_filled(ir, CornerRadius::same(12), vctx.pal.accent_soft);
                paint_icon(ui.painter(), ir.shrink(11.0), Icon::Award, vctx.pal.accent);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(
                        RichText::new(format!("{}   •   Peak Listening Hour {:02}:00", st.listening_persona, st.peak_hour))
                            .size(17.5)
                            .strong()
                            .color(vctx.pal.text),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Avg {:.1} plays/day  •  {}% discovery  •  {} liked  •  {} offline  •  Best streak: {} days",
                            st.avg_plays_per_day, st.discovery_rate_pct, st.liked_count, st.downloaded_count, st.longest_streak_days
                        ))
                        .size(12.5)
                        .color(vctx.pal.text_muted),
                    );
                });
            });
        });
    ui.add_space(16.0);

    if sub_tab == 0 {
        // 3x2 Equal-Width Padded KPI Grid (NEVER misaligned, NEVER touching card borders!)
        let hours = st.total_minutes / 60;
        let mins = st.total_minutes % 60;
        let kpis = [
            (Icon::ListMusic, "Total Plays", format!("{}", st.total_plays), format!("{} unique tracks", st.unique_tracks)),
            (Icon::Clock, "Listening Time", if hours > 0 { format!("{hours}h {mins}m") } else { format!("{mins}m") }, format!("{} minutes total", st.total_minutes)),
            (Icon::User, "Artists Explored", format!("{}", st.unique_artists), st.top_artists.first().map(|a| format!("Top: {}", truncate_chars(&a.artist, 18))).unwrap_or_else(|| "Keep listening".to_string())),
            (Icon::Flame, "Active Streak", format!("{} days", st.streak_days), format!("Best record: {}d", st.longest_streak_days)),
            (Icon::Compass, "Discovery Rate", format!("{}%", st.discovery_rate_pct), if st.discovery_rate_pct >= 65 { "Explorer profile".to_string() } else { "Loyalist profile".to_string() }),
            (Icon::BarChart, "Daily Pace", format!("{:.1}", st.avg_plays_per_day), "plays per active day".to_string()),
        ];

        let gap = 12.0;
        let avail_w = ui.available_width().max(260.0).floor();
        let kpi_cols = if avail_w >= 640.0 { 3 } else if avail_w >= 400.0 { 2 } else { 1 };
        let card_w = ((avail_w - gap * (kpi_cols - 1) as f32) / kpi_cols as f32).floor().max(130.0);
        for row in kpis.chunks(kpi_cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (ic, lbl, val, sub) in row {
                    ui.allocate_ui_with_layout(Vec2::new(card_w, 92.0), Layout::top_down(Align::LEFT), |ui| {
                        egui::Frame::NONE
                            .fill(vctx.pal.card)
                            .stroke(Stroke::new(1.0_f32, vctx.pal.border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.set_width((card_w - 30.0).max(90.0));
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                        paint_icon(ui.painter(), ir, *ic, vctx.pal.accent);
                                        ui.label(RichText::new(*lbl).size(11.5).color(vctx.pal.text_muted));
                                    });
                                    ui.label(RichText::new(val).size(22.0).strong().color(vctx.pal.text));
                                    ui.label(RichText::new(truncate_chars(sub, 22)).size(11.0).color(vctx.pal.text_muted));
                                });
                            });
                    });
                }
            });
            ui.add_space(gap);
        }
        ui.add_space(4.0);

        // Clean 5-Week x 7-Day Listening Heatmap Calendar (strictly bounded inside avail_w!)
        if !st.heatmap_days.is_empty() {
            let max_heat = st.heatmap_days.iter().map(|d| d.plays).max().unwrap_or(1).max(1);
            egui::Frame::NONE
                .fill(vctx.pal.card)
                .stroke(Stroke::new(1.0_f32, vctx.pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    let inner_w = (avail_w - 34.0).max(200.0);
                    ui.set_width(inner_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("35-Day Activity Heatmap").size(15.0).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("More").size(11.0).color(vctx.pal.text_muted));
                            for ratio in [1.0_f32, 0.72, 0.45, 0.22, 0.0] {
                                let c = if ratio == 0.0 {
                                    with_alpha(vctx.pal.text_muted, 28)
                                } else {
                                    blend_color(vctx.pal.surface, vctx.pal.accent, ratio)
                                };
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
                                ui.painter().rect_filled(r, CornerRadius::same(3), c);
                            }
                            ui.label(RichText::new("Less").size(11.0).color(vctx.pal.text_muted));
                        });
                    });
                    ui.add_space(10.0);

                    let cell_gap = 5.0;
                    let cell_w = ((inner_w - cell_gap * 6.0) / 7.0).floor().max(22.0);
                    for week in st.heatmap_days.chunks(7) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = cell_gap;
                            for day in week {
                                let ratio = if day.plays == 0 { 0.0 } else { (day.plays as f32 / max_heat as f32).max(0.24) };
                                let col = if day.plays == 0 {
                                    with_alpha(vctx.pal.text_muted, 24)
                                } else {
                                    blend_color(vctx.pal.surface, vctx.pal.accent, ratio)
                                };
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 28.0), Sense::hover());
                                let stroke = if resp.hovered() {
                                    Stroke::new(1.5_f32, Color32::WHITE)
                                } else {
                                    Stroke::new(1.0_f32, vctx.pal.border)
                                };
                                ui.painter().rect(r, CornerRadius::same(6), col, stroke, egui::StrokeKind::Inside);
                                let dnum = day.date.get(8..).unwrap_or("");
                                let txt = if cell_w >= 54.0 && day.plays > 0 { format!("{dnum} ({})", day.plays) } else { dnum.to_string() };
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    txt,
                                    FontId::proportional(10.5),
                                    if day.plays > 0 { Color32::WHITE } else { vctx.pal.text_muted },
                                );
                                resp.on_hover_text(format!("{} ({})\n{} plays • {} min", day.label, day.date, day.plays, day.minutes));
                            }
                        });
                        ui.add_space(cell_gap);
                    }
                });
            ui.add_space(14.0);
        }

        // Responsive Bar Charts (3 columns when wide, cleanly stacked when narrower — NEVER overflows!)
        let hr_pairs: Vec<(String, u64)> = st.hourly_plays.iter().enumerate().map(|(h, &c)| (if h % 6 == 0 { format!("{h}h") } else { String::new() }, c)).collect();
        let hr_refs: Vec<(&str, u64)> = hr_pairs.iter().map(|(l, c)| (l.as_str(), *c)).collect();
        let daily_refs: Vec<(&str, u64)> = st.daily_plays.iter().map(|d| (d.day_label.as_str(), d.plays)).collect();
        let wd_refs: Vec<(&str, u64)> = st.weekday_plays.iter().map(|d| (d.day_label.as_str(), d.plays)).collect();
        if avail_w >= 720.0 {
            let chart_w = ((avail_w - gap * 2.0) / 3.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                draw_bar_chart_card(ui, "Last 7 Days", &daily_refs, vctx.pal.accent, chart_w, vctx.pal);
                draw_bar_chart_card(ui, "Day of Week", &wd_refs, Color32::from_rgb(56, 189, 248), chart_w, vctx.pal);
                draw_bar_chart_card(ui, "24-Hour Clock", &hr_refs, vctx.pal.accent, chart_w, vctx.pal);
            });
        } else {
            draw_bar_chart_card(ui, "Last 7 Days", &daily_refs, vctx.pal.accent, avail_w, vctx.pal);
            ui.add_space(gap);
            draw_bar_chart_card(ui, "Day of Week", &wd_refs, Color32::from_rgb(56, 189, 248), avail_w, vctx.pal);
            ui.add_space(gap);
            draw_bar_chart_card(ui, "24-Hour Clock", &hr_refs, vctx.pal.accent, avail_w, vctx.pal);
        }
        ui.add_space(14.0);

        // Responsive Top 5 Summary Cards (2 columns when wide, stacked when narrower!)
        if avail_w >= 680.0 {
            let half_w = ((avail_w - gap) / 2.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                render_top_tracks_card(ui, vctx, st, half_w, 5);
                render_top_artists_card(ui, vctx, st, half_w, 5);
            });
        } else {
            render_top_tracks_card(ui, vctx, st, avail_w, 5);
            ui.add_space(gap);
            render_top_artists_card(ui, vctx, st, avail_w, 5);
        }
    } else if sub_tab == 1 {
        render_top_tracks_card(ui, vctx, st, ui.available_width(), 25);
    } else if sub_tab == 2 {
        render_top_artists_card(ui, vctx, st, ui.available_width(), 25);
    } else {
        if st.top_albums.is_empty() {
            ui.label(RichText::new("No album data recorded yet.").color(vctx.pal.text_muted));
        } else {
            let vinyl = vctx.vinyl_sleeve;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(14.0);
                for (i, al) in st.top_albums.iter().enumerate() {
                    let tex = vctx.tex(&al.thumbnail, false);
                    if media_card(ui, Id::new(("top_alb", i, &al.album)), &al.album, &format!("{} • {} plays", al.artist, al.play_count), tex, false, vinyl, 174.0, vctx.pal) {
                        if let Some(id) = &al.album_id {
                            vctx.actions.push(ViewAction::Navigate(Route::Playlist { id: id.clone(), is_local: false, smart_kind: None }));
                        } else {
                            vctx.actions.push(ViewAction::Navigate(Route::Search { query: format!("{} {}", al.album, al.artist), filter: "albums".to_string() }));
                        }
                    }
                }
            });
        }
    }
    ui.add_space(28.0);
}

fn render_top_tracks_card(ui: &mut Ui, vctx: &mut ViewCtx<'_>, st: &ListeningStats, width: f32, limit: usize) {
    let max_plays = st.top_tracks.first().map(|t| t.play_count).unwrap_or(1).max(1);
    let inner_w = (width - 34.0).max(180.0);
    egui::Frame::NONE
        .fill(vctx.pal.card)
        .stroke(Stroke::new(1.0_f32, vctx.pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.label(RichText::new("Top Tracks").size(15.5).strong());
                ui.add_space(8.0);
                if st.top_tracks.is_empty() {
                    ui.label(RichText::new("No tracks played yet.").color(vctx.pal.text_muted));
                    return;
                }
                for (i, item) in st.top_tracks.iter().take(limit).enumerate() {
                    let tex = vctx.tex(&item.track.thumbnail, false);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(inner_w, 48.0), Sense::click());
                    let pclip = ui.clip_rect();
                    let rp = ui.painter().with_clip_rect(r.intersect(pclip));
                    if resp.hovered() {
                        rp.rect_filled(r, CornerRadius::same(8), vctx.pal.card_hover);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    rp.text(Pos2::new(r.left() + 14.0, r.center().y), egui::Align2::CENTER_CENTER, format!("#{}", i + 1), FontId::proportional(12.5), if i < 3 { vctx.pal.accent } else { vctx.pal.text_muted });
                    let ar = Rect::from_min_size(Pos2::new(r.left() + 30.0, r.center().y - 18.0), Vec2::splat(36.0));
                    paint_artwork(&rp, ar, tex, false, vctx.pal);
                    let text_left = ar.right() + 10.0;
                    let count_w = 64.0;
                    let tclip = rp.with_clip_rect(Rect::from_min_max(Pos2::new(text_left, r.top()), Pos2::new(r.right() - count_w, r.bottom())).intersect(pclip));
                    tclip.text(Pos2::new(text_left, r.top() + 15.0), egui::Align2::LEFT_CENTER, &item.track.title, FontId::proportional(13.0), vctx.pal.text);
                    tclip.text(Pos2::new(text_left, r.top() + 32.0), egui::Align2::LEFT_CENTER, &item.track.artist, FontId::proportional(11.5), vctx.pal.text_muted);
                    let frac = (item.play_count as f32 / max_plays as f32).clamp(0.08, 1.0);
                    let bar_w = ((r.right() - count_w - text_left).max(40.0)) * frac;
                    rp.rect_filled(Rect::from_min_size(Pos2::new(text_left, r.bottom() - 4.0), Vec2::new(bar_w, 2.5)), CornerRadius::same(2), with_alpha(vctx.pal.accent, 145));
                    rp.text(Pos2::new(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{} plays", item.play_count), FontId::proportional(11.5), vctx.pal.text_muted);
                    if resp.clicked() {
                        let list: Vec<Track> = st.top_tracks.iter().map(|x| x.track.clone()).collect();
                        vctx.actions.push(ViewAction::PlayTrack(item.track.clone(), Some(list)));
                    }
                }
            });
        });
}

fn render_top_artists_card(ui: &mut Ui, vctx: &mut ViewCtx<'_>, st: &ListeningStats, width: f32, limit: usize) {
    let max_plays = st.top_artists.first().map(|a| a.play_count).unwrap_or(1).max(1);
    let inner_w = (width - 34.0).max(180.0);
    egui::Frame::NONE
        .fill(vctx.pal.card)
        .stroke(Stroke::new(1.0_f32, vctx.pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.label(RichText::new("Top Artists").size(15.5).strong());
                ui.add_space(8.0);
                if st.top_artists.is_empty() {
                    ui.label(RichText::new("No artists played yet.").color(vctx.pal.text_muted));
                    return;
                }
                for (i, a) in st.top_artists.iter().take(limit).enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(inner_w, 48.0), Sense::click());
                    let pclip = ui.clip_rect();
                    let rp = ui.painter().with_clip_rect(r.intersect(pclip));
                    if resp.hovered() {
                        rp.rect_filled(r, CornerRadius::same(8), vctx.pal.card_hover);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    rp.text(Pos2::new(r.left() + 14.0, r.center().y), egui::Align2::CENTER_CENTER, format!("#{}", i + 1), FontId::proportional(12.5), if i < 3 { vctx.pal.accent } else { vctx.pal.text_muted });
                    let text_left = r.left() + 34.0;
                    let right_w = 104.0;
                    let tclip = rp.with_clip_rect(Rect::from_min_max(Pos2::new(text_left, r.top()), Pos2::new(r.right() - right_w, r.bottom())).intersect(pclip));
                    tclip.text(Pos2::new(text_left, r.top() + 18.0), egui::Align2::LEFT_CENTER, &a.artist, FontId::proportional(13.5), vctx.pal.text);
                    let frac = (a.play_count as f32 / max_plays as f32).clamp(0.08, 1.0);
                    let bar_w = ((r.right() - right_w - text_left).max(40.0)) * frac;
                    rp.rect_filled(Rect::from_min_size(Pos2::new(text_left, r.top() + 34.0), Vec2::new(bar_w, 3.5)), CornerRadius::same(2), vctx.pal.accent);
                    rp.text(Pos2::new(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{} plays • {}m", a.play_count, a.total_secs / 60), FontId::proportional(11.5), vctx.pal.text_muted);
                    if resp.clicked() {
                        if let Some(aid) = &a.artist_id {
                            vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: aid.clone() }));
                        } else {
                            vctx.actions.push(ViewAction::Navigate(Route::Search { query: a.artist.clone(), filter: "all".to_string() }));
                        }
                    }
                }
            });
        });
}

fn draw_bar_chart_card(ui: &mut Ui, title: &str, data: &[(&str, u64)], bar_col: Color32, card_w: f32, pal: Palette) {
    let inner_w = (card_w - 34.0).max(160.0);
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.label(RichText::new(title).size(14.5).strong());
                ui.add_space(10.0);
                let max_v = data.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 126.0), Sense::hover());
                let pclip = ui.clip_rect();
                let rp = ui.painter().with_clip_rect(rect.intersect(pclip));
                let n = data.len().max(1);
                let slot_w = rect.width() / n as f32;
                let chart_bottom = rect.bottom() - 22.0;
                rp.hline(rect.left()..=rect.right(), chart_bottom, Stroke::new(1.0_f32, pal.border));
                for (i, (lbl, v)) in data.iter().enumerate() {
                    let h = if *v == 0 { 3.0 } else { (rect.height() - 32.0) * (*v as f32 / max_v as f32).max(0.08) };
                    let x = rect.left() + i as f32 * slot_w + slot_w * 0.16;
                    let w = (slot_w * 0.68).max(3.5);
                    let br = Rect::from_min_max(Pos2::new(x, chart_bottom - h), Pos2::new(x + w, chart_bottom));
                    let hovered = ui.rect_contains_pointer(Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + w, rect.bottom())));
                    let fill = if *v > 0 {
                        if hovered { blend_color(bar_col, Color32::WHITE, 0.25) } else { bar_col }
                    } else {
                        with_alpha(pal.text_muted, 35)
                    };
                    rp.rect_filled(br, CornerRadius::same(3), fill);
                    if hovered && *v > 0 {
                        rp.text(Pos2::new(br.center().x, (br.top() - 9.0).max(rect.top() + 6.0)), egui::Align2::CENTER_CENTER, format!("{v}"), FontId::proportional(10.5), Color32::WHITE);
                    }
                    if !lbl.is_empty() {
                        rp.text(Pos2::new(x + w * 0.5, rect.bottom() - 8.0), egui::Align2::CENTER_CENTER, lbl, FontId::proportional(10.5), pal.text_muted);
                    }
                }
            });
        });
}

pub fn show_radio_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    custom_stations: &[RadioStation],
    new_name: &mut String,
    new_genre: &mut String,
    new_url: &mut String,
) {
    ui.label(RichText::new("24/7 LIVE STREAMS").size(10.5).color(vctx.pal.text_muted));
    ui.label(RichText::new("Live Radio Tuner").size(26.0).strong());
    ui.add_space(12.0);
    let vinyl = vctx.vinyl_sleeve;
    ui.horizontal_wrapped(|ui| {
        for (id, name, genre, url) in BUILTIN_RADIO {
            let st = RadioStation { id: (*id).to_string(), name: (*name).to_string(), genre: (*genre).to_string(), url: (*url).to_string(), thumbnail: String::new(), is_custom: false };
            if media_card(ui, Id::new(("radio_bi", *id)), name, genre, None, false, vinyl, 182.0, vctx.pal) {
                vctx.actions.push(ViewAction::PlayLiveRadio(st));
            }
        }
        for st in custom_stations {
            if media_card(ui, Id::new(("radio_cu", &st.id)), &st.name, &st.genre, None, false, vinyl, 182.0, vctx.pal) {
                vctx.actions.push(ViewAction::PlayLiveRadio(st.clone()));
            }
        }
    });

    ui.add_space(18.0);
    glass_panel_frame(vctx.pal, 12).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.label(RichText::new("Add Custom Radio Stream (MP3 / AAC / YouTube Live URL)").size(14.0).strong());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(new_name).hint_text("Station name").desired_width(150.0));
            ui.add(egui::TextEdit::singleline(new_genre).hint_text("Genre").desired_width(110.0));
            ui.add(egui::TextEdit::singleline(new_url).hint_text("Stream URL").desired_width(240.0));
            if pill_button(ui, Some(Icon::Plus), "Add Station", true, vctx.pal).clicked() && !new_name.trim().is_empty() && !new_url.trim().is_empty() {
                vctx.actions.push(ViewAction::AddCustomRadio(RadioStation {
                    id: format!("custom_{}", uuid::Uuid::new_v4().simple()),
                    name: new_name.trim().to_string(),
                    genre: if new_genre.trim().is_empty() { "Custom".to_string() } else { new_genre.trim().to_string() },
                    url: new_url.trim().to_string(),
                    thumbnail: String::new(),
                    is_custom: true,
                }));
                new_name.clear();
                new_genre.clear();
                new_url.clear();
            }
        });
        if !custom_stations.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for st in custom_stations {
                    if pill_button(ui, Some(Icon::Trash), &st.name, false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::DeleteCustomRadio(st.id.clone()));
                    }
                }
            });
        }
    });
}

pub fn show_galaxy_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, tracks: &[Track]) {
    ui.label(RichText::new("INTERACTIVE CONSTELLATION").size(10.5).color(vctx.pal.text_muted));
    ui.label(RichText::new("Music Galaxy").size(24.0).strong());
    ui.add_space(8.0);
    if tracks.is_empty() {
        ui.label(RichText::new("Play or like a few songs to populate your Music Galaxy!").color(vctx.pal.text_muted));
        return;
    }

    let size = Vec2::new(ui.available_width(), (ui.available_height() - 24.0).max(400.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(7, 9, 15));

    let t = ui.input(|i| i.time) as f32;
    let center = rect.center();
    let mut positions = Vec::with_capacity(tracks.len());
    for (i, tr) in tracks.iter().take(75).enumerate() {
        let angle = i as f32 * 2.39996 + t * 0.022;
        let rad = 34.0 + (i as f32).sqrt() * (rect.width().min(rect.height()) * 0.052);
        let pos = Pos2::new(center.x + angle.cos() * rad * 1.25, center.y + angle.sin() * rad * 0.85);
        positions.push((pos, tr));
    }

    for i in 0..positions.len() {
        for j in (i + 1)..positions.len().min(i + 5) {
            if positions[i].0.distance(positions[j].0) < 115.0 {
                p.line_segment([positions[i].0, positions[j].0], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)));
            }
        }
    }

    let hover = resp.hover_pos();
    for (pos, tr) in &positions {
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        let near = hover.map(|h| h.distance(*pos) < 16.0).unwrap_or(false);
        let r = if is_cur { 8.5 } else if near { 7.5 } else { 4.8 };
        let col = if is_cur || near { vctx.pal.accent } else { Color32::from_rgb(196, 206, 238) };
        p.circle_filled(*pos, r * 2.0, with_alpha(col, 42));
        p.circle_filled(*pos, r, col);
        if near || is_cur {
            p.text(Pos2::new(pos.x, pos.y - 16.0), egui::Align2::CENTER_CENTER, format!("{} — {}", tr.title, tr.artist), FontId::proportional(12.0), Color32::WHITE);
            if resp.clicked() {
                vctx.actions.push(ViewAction::PlayTrack((*tr).clone(), Some(tracks.to_vec())));
            }
        }
    }
    if !vctx.eco_mode {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

pub fn show_downloads_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, downloads: &[DownloadItem]) {
    let active_list: Vec<&DownloadItem> = downloads
        .iter()
        .filter(|d| d.status == "downloading" || d.status == "queued")
        .collect();
    let history_list: Vec<&DownloadItem> = downloads
        .iter()
        .filter(|d| d.status != "downloading" && d.status != "queued")
        .collect();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("OFFLINE DOWNLOADS").size(10.5).color(vctx.pal.text_muted));
            ui.label(RichText::new("Downloads").size(24.0).strong());
        });
        if !active_list.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(
                    ui,
                    Some(Icon::Close),
                    &format!("Cancel All ({})", active_list.len()),
                    true,
                    vctx.pal,
                )
                .clicked()
                {
                    vctx.actions.push(ViewAction::CancelAllDownloads);
                }
            });
        }
    });
    ui.add_space(12.0);

    if downloads.is_empty() {
        ui.label(RichText::new("Click the download icon on any track or playlist to save it offline.").color(vctx.pal.text_muted));
        return;
    }

    if !active_list.is_empty() {
        ui.horizontal(|ui| {
            paint_app_loader(ui, 14.0, vctx.loader_style, vctx.pal.accent);
            ui.label(
                RichText::new(format!("Active & Queued ({})", active_list.len()))
                    .size(15.0)
                    .strong()
                    .color(vctx.pal.accent),
            );
        });
        ui.add_space(8.0);
        let t = ui.input(|i| i.time) as f32;
        for dl in active_list {
            let is_active = dl.status == "downloading";
            let tex = vctx.tex(&dl.thumbnail, false);
            glass_panel_frame(vctx.pal, 11)
                .stroke(Stroke::new(1.0_f32, if is_active { with_alpha(vctx.pal.accent, 140) } else { vctx.pal.border }))
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        paint_artwork(ui.painter(), ar, tex, false, vctx.pal);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 110.0).max(160.0));
                            ui.label(RichText::new(&dl.title).size(13.5).strong());
                            let pct = dl.progress.clamp(0.0, 100.0);
                            let status_txt = if is_active {
                                let mut s = if pct > 0.1 {
                                    format!("{} • Downloading {:.0}% ({})", dl.artist, pct, dl.format.to_uppercase())
                                } else {
                                    format!("{} • Connecting… ({})", dl.artist, dl.format.to_uppercase())
                                };
                                if !dl.speed.is_empty() {
                                    s.push_str(&format!(" • {}", dl.speed));
                                }
                                if !dl.eta.is_empty() {
                                    s.push_str(&format!(" • ETA {}", dl.eta));
                                }
                                s
                            } else {
                                format!("{} • Queued (waiting for slot)", dl.artist)
                            };
                            ui.label(RichText::new(status_txt).size(11.5).color(if is_active { vctx.pal.accent } else { vctx.pal.text_muted }));
                            ui.add_space(6.0);
                            // Real 0%-100% per-song download progress bar!
                            let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(420.0), 7.0), Sense::hover());
                            ui.painter().rect_filled(bar_r, CornerRadius::same(4), vctx.pal.border_strong);
                            if is_active && pct > 0.1 {
                                let fw = bar_r.width() * (pct / 100.0);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(bar_r.min, Vec2::new(fw.max(6.0), 7.0)),
                                    CornerRadius::same(4),
                                    vctx.pal.accent,
                                );
                            } else if is_active {
                                let phase = (t * 0.75).fract();
                                let seg_w = bar_r.width() * 0.34;
                                let sx = bar_r.left() + (bar_r.width() + seg_w) * phase - seg_w;
                                let fill_r = Rect::from_min_max(
                                    Pos2::new(sx.max(bar_r.left()), bar_r.top()),
                                    Pos2::new((sx + seg_w).min(bar_r.right()), bar_r.bottom()),
                                );
                                if fill_r.width() > 1.0 {
                                    ui.painter().rect_filled(fill_r, CornerRadius::same(4), vctx.pal.accent);
                                }
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                            } else {
                                let qw = bar_r.width() * 0.10;
                                ui.painter().rect_filled(Rect::from_min_size(bar_r.min, Vec2::new(qw, 7.0)), CornerRadius::same(4), with_alpha(vctx.pal.text_muted, 110));
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if pill_button(ui, Some(Icon::Close), "Cancel", false, vctx.pal).clicked() {
                                vctx.actions.push(ViewAction::CancelDownload(dl.id.clone()));
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
        ui.add_space(12.0);
    }

    if !history_list.is_empty() {
        ui.label(RichText::new(format!("Completed & History ({})", history_list.len())).size(15.0).strong());
        ui.add_space(8.0);
        let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        for dl in history_list {
            let tex = vctx.tex(&dl.thumbnail, false);
            glass_panel_frame(vctx.pal, 10).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    paint_artwork(ui.painter(), ar, tex, false, vctx.pal);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&dl.title).size(13.5).strong());
                        let sub = if dl.status == "failed" {
                            format!("{} • Failed: {}", dl.artist, dl.error.as_deref().unwrap_or("Error"))
                        } else {
                            format!("{} • {} ({})", dl.artist, dl.status, dl.format.to_uppercase())
                        };
                        let col = if dl.status == "failed" { Color32::from_rgb(248, 113, 113) } else { vctx.pal.text_muted };
                        ui.label(RichText::new(sub).size(11.5).color(col));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 26.0, false, vctx.pal.accent, vctx.pal.text_muted, hov_bg, "Remove from list").clicked() {
                            vctx.actions.push(ViewAction::RemoveDownloadEntry(dl.id.clone()));
                        }
                        if dl.status == "completed" {
                            if pill_button(ui, Some(Icon::Play), "Play", true, vctx.pal).clicked() {
                                let tr = Track {
                                    video_id: dl.video_id.clone(),
                                    title: dl.title.clone(),
                                    artist: dl.artist.clone(),
                                    artist_id: None,
                                    album: dl.album.clone(),
                                    album_id: None,
                                    duration_secs: dl.duration_secs,
                                    thumbnail: dl.thumbnail.clone(),
                                    is_explicit: false,
                                    like_status: None,
                                    loudness_db: None,
                                    local_path: dl.file_path.clone(),
                                    is_downloaded: true,
                                    codec: Some(dl.format.clone()),
                                    bitrate_kbps: None,
                                    set_video_id: None,
                                };
                                vctx.actions.push(ViewAction::PlayTrack(tr, None));
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    }
}
