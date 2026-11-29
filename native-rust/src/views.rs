use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

use crate::backend::{ArtworkCache, NativeBackend};
use crate::innertube::shelf_item_to_track;
use crate::logger;
use crate::models::{
    AccountInfo, AppSettings, ArtistDetail, AudioDeviceInfo, BinaryStatus, CacheStats,
    DownloadItem, ExploreResponse, HomeResponse, ListeningStats, LocalPlaylistSummary, PinnedItem,
    PlaylistDetail, RadioStation, SearchResponse, Shelf, ShelfItem, Track,
};
use crate::overlays::eq_bands_ui;
use crate::theme::{
    blend_color, paint_app_loader, with_alpha, EQ_PRESETS, LOADER_STYLES, Palette, THEME_PRESETS,
};
use crate::widgets::{
    collapsible_section, horizontal_carousel, media_card, page_loader_center, paint_artwork,
    pill_button, small_icon_btn, toggle_switch, track_row, truncate_chars, TrackRowAction,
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
];

pub enum ViewAction {
    Navigate(Route),
    PlayTrack(Track, Option<Vec<Track>>),
    StartRadio(Track),
    LikeTrack(Track),
    DownloadTrack(Track),
    OpenAddToPlaylist(Track),
    RefreshHome(Option<String>, bool),
    RefreshExplore,
    RefreshStats,
    RefreshLibraries,
    TogglePin(PinnedItem),
    Unpin(String),
    PlayLiveRadio(RadioStation),
    AddCustomRadio(RadioStation),
    DeleteCustomRadio(String),
    ReorderPlaylist { id: String, tracks: Vec<Track> },
    RemoveFromLocalPlaylist { playlist_id: String, video_id: String },
    OpenCreatePlaylist,
    SettingsChanged,
    ImportCookies(String),
    Logout,
    ClearCache,
    ScanLocalFolders,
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
    pub actions: Vec<ViewAction>,
}

impl<'a> ViewCtx<'a> {
    pub fn tex(&mut self, url: &str) -> Option<egui::TextureId> {
        self.art
            .get_or_request(url, self.backend.rt.handle(), &self.backend.tx, self.egui_ctx)
    }
}

fn render_shelf(ui: &mut Ui, vctx: &mut ViewCtx<'_>, shelf: &Shelf, shelf_idx: usize, auto_scroll: bool) {
    ui.add_space(6.0);
    if let Some(strap) = shelf.strapline.as_deref().filter(|s| !s.is_empty()) {
        ui.label(RichText::new(strap.to_uppercase()).size(10.5).color(vctx.pal.text_muted));
    }
    ui.label(RichText::new(&shelf.title).size(19.0).strong().color(vctx.pal.text));
    ui.add_space(8.0);

    if shelf.kind == "quick_picks" || shelf.kind == "list" {
        let songs: Vec<Track> = shelf
            .items
            .iter()
            .filter(|i| i.kind == "song" || i.kind == "video")
            .map(shelf_item_to_track)
            .collect();
        for (idx, item) in shelf.items.iter().enumerate() {
            let tex = vctx.tex(&item.thumbnail);
            if item.kind == "song" || item.kind == "video" {
                let tr = shelf_item_to_track(item);
                let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
                match track_row(
                    ui,
                    Id::new(("shelf_row", shelf_idx, idx, &tr.video_id)),
                    &tr,
                    tex,
                    is_cur,
                    vctx.is_playing,
                    false,
                    false,
                    false,
                    false,
                    vctx.pal,
                ) {
                    TrackRowAction::Play => vctx.actions.push(ViewAction::PlayTrack(tr, Some(songs.clone()))),
                    TrackRowAction::Like => vctx.actions.push(ViewAction::LikeTrack(tr)),
                    TrackRowAction::Download => vctx.actions.push(ViewAction::DownloadTrack(tr)),
                    TrackRowAction::AddToPlaylist => vctx.actions.push(ViewAction::OpenAddToPlaylist(tr)),
                    TrackRowAction::StartRadio => vctx.actions.push(ViewAction::StartRadio(tr)),
                    _ => {}
                }
            } else {
                let clicked = ui
                    .horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        paint_artwork(ui.painter(), ar, tex, item.kind == "artist", 8.0, vctx.pal);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&item.title).size(13.5).strong());
                            ui.label(RichText::new(&item.subtitle).size(11.5).color(vctx.pal.text_muted));
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .clicked();
                if clicked {
                    open_shelf_item(vctx, item, shelf);
                }
            }
        }
    } else {
        let card_w = 172.0;
        let gap = 14.0;
        let total_w = shelf.items.len() as f32 * (card_w + gap);
        let row_h = card_w - 20.0 + 68.0;
        let pal = vctx.pal;
        let eco = vctx.eco_mode;
        let salt = format!("shelf_car_{}_{}", shelf_idx, shelf.title);
        horizontal_carousel(ui, &salt, auto_scroll, eco, pal, total_w, row_h, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, item) in shelf.items.iter().enumerate() {
                let tex = vctx.tex(&item.thumbnail);
                if media_card(
                    ui,
                    Id::new(("car_card", shelf_idx, idx, &item.id)),
                    &item.title,
                    &item.subtitle,
                    tex,
                    item.kind == "artist",
                    card_w,
                    pal,
                ) {
                    open_shelf_item(vctx, item, shelf);
                }
            }
        });
    }
    ui.add_space(16.0);
}

fn open_shelf_item(vctx: &mut ViewCtx<'_>, item: &ShelfItem, shelf: &Shelf) {
    if item.kind == "song" || item.kind == "video" {
        let list: Vec<Track> = shelf
            .items
            .iter()
            .filter(|i| i.kind == "song" || i.kind == "video")
            .map(shelf_item_to_track)
            .collect();
        vctx.actions.push(ViewAction::PlayTrack(shelf_item_to_track(item), Some(list)));
    } else if item.kind == "artist" {
        vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: item.id.clone() }));
    } else {
        vctx.actions.push(ViewAction::Navigate(Route::Playlist {
            id: item.id.clone(),
            is_local: false,
            smart_kind: None,
        }));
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
    // Mood filter pills + refresh
    ui.horizontal(|ui| {
        if let Some(h) = home {
            egui::ScrollArea::horizontal().id_salt("home_moods").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if pill_button(ui, "All", active_mood.is_empty(), vctx.pal).clicked() {
                        active_mood.clear();
                        vctx.actions.push(ViewAction::RefreshHome(None, false));
                    }
                    for chip in &h.chips {
                        if pill_button(ui, &chip.title, *active_mood == chip.params, vctx.pal).clicked() {
                            if *active_mood == chip.params {
                                active_mood.clear();
                                vctx.actions.push(ViewAction::RefreshHome(None, false));
                            } else {
                                *active_mood = chip.params.clone();
                                vctx.actions.push(ViewAction::RefreshHome(Some(chip.params.clone()), false));
                            }
                        }
                    }
                });
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if small_icon_btn(ui, "↻", false, "Refresh Home", vctx.pal) {
                let m = if active_mood.is_empty() { None } else { Some(active_mood.clone()) };
                vctx.actions.push(ViewAction::RefreshHome(m, true));
            }
        });
    });
    ui.add_space(12.0);

    // Pinned Quick Launch Grid
    if !pinned.is_empty() {
        ui.label(RichText::new("PINNED").size(10.5).color(vctx.pal.text_muted));
        ui.label(RichText::new("Quick Launch").size(18.0).strong());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for item in pinned.iter().take(6) {
                let tex = vctx.tex(&item.thumbnail);
                egui::Frame::NONE
                    .fill(vctx.pal.card)
                    .stroke(Stroke::new(1.0, vctx.pal.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(210.0);
                        ui.horizontal(|ui| {
                            let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                            paint_artwork(ui.painter(), ar, tex, item.kind == "artist", 7.0, vctx.pal);
                            let resp = ui
                                .vertical(|ui| {
                                    ui.label(RichText::new(truncate_chars(&item.title, 18)).size(13.0).strong());
                                    ui.label(RichText::new(truncate_chars(&item.subtitle, 20)).size(11.0).color(vctx.pal.text_muted));
                                })
                                .response
                                .interact(Sense::click());
                            if resp.clicked() {
                                if item.kind == "artist" {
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
                                if small_icon_btn(ui, "✕", false, "Unpin", vctx.pal) {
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
        ui.label(RichText::new("Listen Again & Recent").size(19.0).strong());
        ui.add_space(8.0);
        let card_w = 168.0;
        let gap = 14.0;
        let total_w = recent.len() as f32 * (card_w + gap);
        let row_h = card_w - 20.0 + 68.0;
        let pal = vctx.pal;
        let auto = vctx.auto_scroll;
        let eco = vctx.eco_mode;
        horizontal_carousel(ui, "home_recent_car", auto, eco, pal, total_w, row_h, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, tr) in recent.iter().enumerate() {
                let tex = vctx.tex(&tr.thumbnail);
                if media_card(
                    ui,
                    Id::new(("recent_card", idx, &tr.video_id)),
                    &tr.title,
                    &tr.artist,
                    tex,
                    false,
                    card_w,
                    pal,
                ) {
                    vctx.actions.push(ViewAction::PlayTrack(tr.clone(), Some(recent.to_vec())));
                }
            }
        });
        ui.add_space(18.0);
    }

    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading YouTube Music Home, New Releases & Charts...", vctx.pal);
    } else if let Some(err) = error {
        egui::Frame::NONE
            .fill(vctx.pal.surface)
            .stroke(Stroke::new(1.0, vctx.pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.label(RichText::new("Could not reach YouTube Music").size(15.0).strong());
                ui.label(RichText::new(err).size(12.5).color(vctx.pal.text_muted));
                ui.add_space(8.0);
                if pill_button(ui, "↻ Retry", true, vctx.pal).clicked() {
                    vctx.actions.push(ViewAction::RefreshHome(None, true));
                }
            });
    } else if let Some(h) = home {
        for (i, shelf) in h.shelves.iter().enumerate() {
            let lower = shelf.title.to_lowercase();
            let auto = vctx.auto_scroll
                && (i == 0
                    || lower.contains("listen again")
                    || lower.contains("forgotten")
                    || lower.contains("mixed")
                    || lower.contains("new release"));
            render_shelf(ui, vctx, shelf, i, auto);
        }
    }

    ui.add_space(76.0);

    // Fixed Bottom-Right "Play My Taste" FAB + Vibe Mixer (Order::Middle -> strictly BELOW PlayerBar popovers!)
    let screen = vctx.egui_ctx.screen_rect();
    let fab_pos = Pos2::new((screen.right() - 230.0).max(20.0), (screen.bottom() - 140.0).max(80.0));
    egui::Area::new(Id::new("home_taste_fab"))
        .order(egui::Order::Middle)
        .fixed_pos(fab_pos)
        .show(vctx.egui_ctx, |ui| {
            ui.horizontal(|ui| {
                if pill_button(ui, "⚙", *vibe_open, vctx.pal).on_hover_text("Vibe Mixer").clicked() {
                    *vibe_open = !*vibe_open;
                }
                let lbl = if taste_idx < 0 {
                    "🎲 Play My Taste".to_string()
                } else {
                    format!("🎲 {} ↻", TASTE_VIBES[taste_idx as usize % TASTE_VIBES.len()].1)
                };
                if taste_busy {
                    egui::Frame::NONE
                        .fill(vctx.pal.accent)
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                paint_app_loader(ui, 15.0, vctx.loader_style, Color32::WHITE);
                                ui.label(RichText::new("Mixing...").size(12.5).strong().color(Color32::WHITE));
                            });
                        });
                } else if pill_button(ui, &lbl, true, vctx.pal).clicked() {
                    vctx.actions.push(ViewAction::TriggerTasteCycle);
                }
            });
        });

    if *vibe_open {
        let mix_pos = Pos2::new((screen.right() - 330.0).max(20.0), (screen.bottom() - 360.0).max(80.0));
        egui::Area::new(Id::new("home_vibe_mixer"))
            .order(egui::Order::Middle)
            .fixed_pos(mix_pos)
            .show(vctx.egui_ctx, |ui| {
                egui::Frame::NONE
                    .fill(vctx.pal.surface)
                    .stroke(Stroke::new(1.0, vctx.pal.border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(290.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("✨ Vibe Mixer").size(14.0).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if small_icon_btn(ui, "✕", false, "Close", vctx.pal) {
                                    *vibe_open = false;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (id, label, _) in TASTE_VIBES {
                                if pill_button(ui, label, *vibe_id == *id, vctx.pal).clicked() {
                                    *vibe_id = (*id).to_string();
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Favorites {}%  ↔  Discovery {}%", 100 - *discovery_pct, *discovery_pct)).size(11.5).color(vctx.pal.text_muted));
                        ui.add(egui::Slider::new(discovery_pct, 0..=100).show_value(false));
                        ui.add_space(8.0);
                        if pill_button(ui, "▶ Build & Play Vibe Queue", true, vctx.pal).clicked() {
                            if let Some((id, label, q)) = TASTE_VIBES.iter().find(|v| v.0 == vibe_id.as_str()).or(TASTE_VIBES.first()) {
                                *vibe_open = false;
                                vctx.actions.push(ViewAction::BuildTasteVibe((*id).to_string(), (*label).to_string(), (*q).to_string(), *discovery_pct));
                            }
                        }
                    });
            });
    }
}

pub fn show_explore_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, explore: Option<&ExploreResponse>, loading: bool) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading Charts, New Releases & Moods...", vctx.pal);
        return;
    }
    if let Some(ex) = explore {
        if !ex.moods.is_empty() {
            ui.label(RichText::new("Moods & Genres").size(19.0).strong());
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for m in &ex.moods {
                    if pill_button(ui, &m.title, false, vctx.pal).clicked() {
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
    } else if pill_button(ui, "↻ Load Explore", true, vctx.pal).clicked() {
        vctx.actions.push(ViewAction::RefreshExplore);
    }
}

pub fn show_search_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    query: &str,
    filter: &str,
    result: Option<&SearchResponse>,
    loading: bool,
) {
    ui.horizontal(|ui| {
        for f in ["all", "songs", "videos", "albums", "artists", "playlists"] {
            let label = match f {
                "all" => "All",
                "songs" => "Songs",
                "videos" => "Videos",
                "albums" => "Albums",
                "artists" => "Artists",
                _ => "Playlists",
            };
            if pill_button(ui, label, filter == f, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::Navigate(Route::Search {
                    query: query.to_string(),
                    filter: f.to_string(),
                }));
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
            ui.label(RichText::new("Top Result").size(18.0).strong());
            ui.add_space(6.0);
            let tex = vctx.tex(&top.thumbnail);
            egui::Frame::NONE
                .fill(vctx.pal.card)
                .stroke(Stroke::new(1.0, vctx.pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                        paint_artwork(ui.painter(), ar, tex, top.kind == "artist", 10.0, vctx.pal);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&top.title).size(18.0).strong());
                            ui.label(RichText::new(&top.subtitle).size(13.0).color(vctx.pal.text_muted));
                            ui.add_space(6.0);
                            if pill_button(ui, "▶ Open / Play", true, vctx.pal).clicked() {
                                let dummy_shelf = Shelf { title: String::new(), strapline: None, kind: String::new(), items: vec![top.clone()] };
                                open_shelf_item(vctx, top, &dummy_shelf);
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
    ui.horizontal(|ui| {
        for (i, lbl) in ["Playlists", "Liked Songs", "Downloads", "Local Files", "History"].iter().enumerate() {
            if pill_button(ui, lbl, *tab == i, vctx.pal).clicked() {
                *tab = i;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, "+ New Playlist", true, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::OpenCreatePlaylist);
            }
            if small_icon_btn(ui, "↻", false, "Sync library", vctx.pal) {
                vctx.actions.push(ViewAction::RefreshLibraries);
            }
        });
    });
    ui.add_space(14.0);

    match *tab {
        0 => {
            // Smart Playlists strip
            ui.label(RichText::new("Smart Mixes").size(16.0).strong());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (sk, lbl) in [
                    ("most_played", "🔥 Most Played"),
                    ("recently_downloaded", "⬇ Recently Downloaded"),
                    ("forgotten_favorites", "✨ Forgotten Favorites"),
                ] {
                    if pill_button(ui, lbl, false, vctx.pal).clicked() {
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
            ui.horizontal_wrapped(|ui| {
                for pl in local_playlists {
                    let tex = pl.thumbnail.as_deref().and_then(|u| vctx.tex(u));
                    if media_card(ui, Id::new(("lib_loc", &pl.id)), &pl.title, &format!("Local • {} songs", pl.track_count), tex, false, 166.0, vctx.pal) {
                        vctx.actions.push(ViewAction::Navigate(Route::Playlist {
                            id: pl.id.clone(),
                            is_local: true,
                            smart_kind: None,
                        }));
                    }
                }
                for pl in remote_playlists {
                    let tex = vctx.tex(&pl.thumbnail);
                    if media_card(ui, Id::new(("lib_rem", &pl.id)), &pl.title, &pl.subtitle, tex, false, 166.0, vctx.pal) {
                        vctx.actions.push(ViewAction::Navigate(Route::Playlist {
                            id: pl.id.clone(),
                            is_local: false,
                            smart_kind: None,
                        }));
                    }
                }
            });
        }
        1 => render_track_list(ui, vctx, liked, "lib_liked"),
        2 => render_track_list(ui, vctx, downloads, "lib_dl"),
        3 => {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} local audio files", local_tracks.len())).color(vctx.pal.text_muted));
                if pill_button(ui, "↻ Rescan Folders", false, vctx.pal).clicked() {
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
        let tex = vctx.tex(&tr.thumbnail);
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        match track_row(ui, Id::new((salt, i, &tr.video_id)), tr, tex, is_cur, vctx.is_playing, false, false, false, false, vctx.pal) {
            TrackRowAction::Play => vctx.actions.push(ViewAction::PlayTrack(tr.clone(), Some(tracks.to_vec()))),
            TrackRowAction::Like => vctx.actions.push(ViewAction::LikeTrack(tr.clone())),
            TrackRowAction::Download => vctx.actions.push(ViewAction::DownloadTrack(tr.clone())),
            TrackRowAction::AddToPlaylist => vctx.actions.push(ViewAction::OpenAddToPlaylist(tr.clone())),
            TrackRowAction::StartRadio => vctx.actions.push(ViewAction::StartRadio(tr.clone())),
            _ => {}
        }
    }
}

pub fn show_playlist_view(
    ui: &mut Ui,
    vctx: &mut ViewCtx<'_>,
    detail: Option<&PlaylistDetail>,
    loading: bool,
    reorder_mode: &mut bool,
    is_pinned: bool,
) {
    if loading {
        page_loader_center(ui, vctx.loader_style, "Loading playlist...", vctx.pal);
        return;
    }
    let Some(pl) = detail else {
        ui.label(RichText::new("Playlist not found.").color(vctx.pal.text_muted));
        return;
    };

    let hero_tex = vctx.tex(&pl.thumbnail);
    egui::Frame::NONE
        .fill(vctx.pal.surface)
        .stroke(Stroke::new(1.0, vctx.pal.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (ar, _) = ui.allocate_exact_size(Vec2::splat(132.0), Sense::hover());
                paint_artwork(ui.painter(), ar, hero_tex, false, 12.0, vctx.pal);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(if pl.is_album { "ALBUM" } else if pl.is_local { "LOCAL PLAYLIST" } else { "PLAYLIST" }).size(11.0).color(vctx.pal.accent).strong());
                    ui.label(RichText::new(&pl.title).size(24.0).strong());
                    ui.label(RichText::new(&pl.subtitle).size(13.0).color(vctx.pal.text_muted));
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        if pill_button(ui, "▶ Play All", true, vctx.pal).clicked() {
                            if let Some(first) = pl.tracks.first() {
                                vctx.actions.push(ViewAction::PlayTrack(first.clone(), Some(pl.tracks.clone())));
                            }
                        }
                        if pill_button(ui, "🔀 Shuffle", false, vctx.pal).clicked() && !pl.tracks.is_empty() {
                            let mut shuf = pl.tracks.clone();
                            let seed = chrono::Utc::now().timestamp_millis().unsigned_abs() as usize;
                            for i in (1..shuf.len()).rev() {
                                let j = (seed.wrapping_mul(i + 31)) % (i + 1);
                                shuf.swap(i, j);
                            }
                            vctx.actions.push(ViewAction::PlayTrack(shuf[0].clone(), Some(shuf)));
                        }
                        if pill_button(ui, if *reorder_mode { "✓ Done Reordering" } else { "↕ Reorder / Top #1" }, *reorder_mode, vctx.pal).clicked() {
                            *reorder_mode = !*reorder_mode;
                        }
                        if pill_button(ui, if is_pinned { "📌 Pinned" } else { "📌 Pin to Home" }, is_pinned, vctx.pal).clicked() {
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
                    });
                });
            });
        });

    ui.add_space(14.0);
    let len = pl.tracks.len();
    for (idx, tr) in pl.tracks.iter().enumerate() {
        let tex = vctx.tex(&tr.thumbnail);
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        match track_row(
            ui,
            Id::new(("pl_row", &pl.id, idx, &tr.video_id)),
            tr,
            tex,
            is_cur,
            vctx.is_playing,
            *reorder_mode,
            idx > 0,
            idx + 1 < len,
            pl.is_local && !pl.id.starts_with("smart_"),
            vctx.pal,
        ) {
            TrackRowAction::Play => vctx.actions.push(ViewAction::PlayTrack(tr.clone(), Some(pl.tracks.clone()))),
            TrackRowAction::Like => vctx.actions.push(ViewAction::LikeTrack(tr.clone())),
            TrackRowAction::Download => vctx.actions.push(ViewAction::DownloadTrack(tr.clone())),
            TrackRowAction::AddToPlaylist => vctx.actions.push(ViewAction::OpenAddToPlaylist(tr.clone())),
            TrackRowAction::StartRadio => vctx.actions.push(ViewAction::StartRadio(tr.clone())),
            TrackRowAction::MoveTop if idx > 0 => {
                let mut next = pl.tracks.clone();
                let item = next.remove(idx);
                next.insert(0, item);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::MoveUp if idx > 0 => {
                let mut next = pl.tracks.clone();
                next.swap(idx, idx - 1);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::MoveDown if idx + 1 < len => {
                let mut next = pl.tracks.clone();
                next.swap(idx, idx + 1);
                vctx.actions.push(ViewAction::ReorderPlaylist { id: pl.id.clone(), tracks: next });
            }
            TrackRowAction::Remove => {
                vctx.actions.push(ViewAction::RemoveFromLocalPlaylist {
                    playlist_id: pl.id.clone(),
                    video_id: tr.video_id.clone(),
                });
            }
            _ => {}
        }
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
    let tex = vctx.tex(&ar.thumbnail);
    egui::Frame::NONE
        .fill(vctx.pal.surface)
        .stroke(Stroke::new(1.0, vctx.pal.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::hover());
                paint_artwork(ui.painter(), r, tex, true, 56.0, vctx.pal);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("ARTIST").size(11.0).color(vctx.pal.accent).strong());
                    ui.label(RichText::new(&ar.name).size(26.0).strong());
                    if let Some(subs) = &ar.subscribers {
                        ui.label(RichText::new(subs).size(13.0).color(vctx.pal.text_muted));
                    }
                    ui.add_space(8.0);
                    if pill_button(ui, "▶ Play Top Songs", true, vctx.pal).clicked() {
                        if let Some(first) = ar.top_songs.first() {
                            vctx.actions.push(ViewAction::PlayTrack(first.clone(), Some(ar.top_songs.clone())));
                        }
                    }
                });
            });
        });
    ui.add_space(14.0);
    if !ar.top_songs.is_empty() {
        ui.label(RichText::new("Top Songs").size(18.0).strong());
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
        ui.label(RichText::new("Play songs to build your private local Listening Wrapped!").color(vctx.pal.text_muted));
        return;
    };

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("LOCAL WRAPPED & ANALYTICS").size(10.5).color(vctx.pal.text_muted));
            ui.label(RichText::new("Listening Stats").size(26.0).strong());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, "↻ Refresh", false, vctx.pal).clicked() {
                vctx.actions.push(ViewAction::RefreshStats);
            }
            ui.label(RichText::new(format!("✨ {}", st.listening_persona)).size(13.0).strong().color(vctx.pal.accent));
        });
    });
    ui.add_space(12.0);

    // Persona Banner
    egui::Frame::NONE
        .fill(blend_color(vctx.pal.surface, vctx.pal.accent, 0.14))
        .stroke(Stroke::new(1.0, with_alpha(vctx.pal.accent, 90)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("{} • Peak at {:02}:00", st.listening_persona, st.peak_hour)).size(17.0).strong());
                    ui.label(
                        RichText::new(format!(
                            "Averaging {:.1} plays / active day • {}% discovery rate • {} liked • {} offline • Best streak: {}d",
                            st.avg_plays_per_day, st.discovery_rate_pct, st.liked_count, st.downloaded_count, st.longest_streak_days
                        ))
                        .size(12.5)
                        .color(vctx.pal.text_muted),
                    );
                });
            });
        });
    ui.add_space(14.0);

    // 6 KPI Cards
    let hours = st.total_minutes / 60;
    let mins = st.total_minutes % 60;
    let kpis = [
        ("Total Plays", format!("{}", st.total_plays), format!("{} unique tracks", st.unique_tracks)),
        ("Listening Time", if hours > 0 { format!("{hours}h {mins}m") } else { format!("{mins}m") }, format!("{} minutes", st.total_minutes)),
        ("Artists", format!("{}", st.unique_artists), st.top_artists.first().map(|a| format!("Top: {}", a.artist)).unwrap_or_default()),
        ("Active Streak", format!("{}d", st.streak_days), format!("Record: {}d", st.longest_streak_days)),
        ("Discovery Rate", format!("{}%", st.discovery_rate_pct), if st.discovery_rate_pct >= 65 { "Explorer".to_string() } else { "Loyalist".to_string() }),
        ("Daily Pace", format!("{:.1}", st.avg_plays_per_day), "plays / active day".to_string()),
    ];
    ui.horizontal_wrapped(|ui| {
        for (lbl, val, sub) in kpis {
            egui::Frame::NONE
                .fill(vctx.pal.surface)
                .stroke(Stroke::new(1.0, vctx.pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(152.0);
                    ui.label(RichText::new(lbl).size(11.5).color(vctx.pal.text_muted));
                    ui.label(RichText::new(val).size(22.0).strong().color(vctx.pal.text));
                    ui.label(RichText::new(truncate_chars(&sub, 20)).size(11.0).color(vctx.pal.text_muted));
                });
        }
    });
    ui.add_space(14.0);

    // 35-Day Heatmap Calendar
    if !st.heatmap_days.is_empty() {
        let max_heat = st.heatmap_days.iter().map(|d| d.plays).max().unwrap_or(1).max(1);
        egui::Frame::NONE
            .fill(vctx.pal.surface)
            .stroke(Stroke::new(1.0, vctx.pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.label(RichText::new("35-Day Listening Heatmap").size(15.0).strong());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                    for day in &st.heatmap_days {
                        let ratio = if day.plays == 0 { 0.0 } else { (day.plays as f32 / max_heat as f32).max(0.2) };
                        let col = if day.plays == 0 {
                            with_alpha(vctx.pal.text_muted, 24)
                        } else {
                            blend_color(vctx.pal.card, vctx.pal.accent, ratio)
                        };
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(34.0, 26.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(5), col);
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            day.date.get(8..).unwrap_or(""),
                            FontId::proportional(10.0),
                            if day.plays > 0 { Color32::WHITE } else { vctx.pal.text_muted },
                        );
                        resp.on_hover_text(format!("{} ({}): {} plays • {}m", day.label, day.date, day.plays, day.minutes));
                    }
                });
            });
        ui.add_space(14.0);
    }

    // GPU Bar Charts: Last 7 Days + Day of Week + 24h Clock
    ui.columns(3, |cols| {
        draw_bar_chart_card(&mut cols[0], "Last 7 Days", &st.daily_plays.iter().map(|d| (d.day_label.as_str(), d.plays)).collect::<Vec<_>>(), vctx.pal.accent, vctx.pal);
        draw_bar_chart_card(&mut cols[1], "Day of Week", &st.weekday_plays.iter().map(|d| (d.day_label.as_str(), d.plays)).collect::<Vec<_>>(), Color32::from_rgb(56, 189, 248), vctx.pal);
        let hr_pairs: Vec<(String, u64)> = st.hourly_plays.iter().enumerate().map(|(h, &c)| (if h % 6 == 0 { format!("{h}h") } else { String::new() }, c)).collect();
        let hr_refs: Vec<(&str, u64)> = hr_pairs.iter().map(|(l, c)| (l.as_str(), *c)).collect();
        draw_bar_chart_card(&mut cols[2], "24-Hour Clock", &hr_refs, vctx.pal.accent, vctx.pal);
    });
    ui.add_space(14.0);

    // Top Tracks & Top Artists
    ui.columns(2, |cols| {
        egui::Frame::NONE
            .fill(vctx.pal.surface)
            .stroke(Stroke::new(1.0, vctx.pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(&mut cols[0], |ui| {
                ui.label(RichText::new("Top Tracks").size(15.0).strong());
                ui.add_space(6.0);
                for (i, item) in st.top_tracks.iter().enumerate() {
                    if ui.button(format!("#{} {} — {} ({} plays)", i + 1, truncate_chars(&item.track.title, 22), truncate_chars(&item.track.artist, 14), item.play_count)).clicked() {
                        let list: Vec<Track> = st.top_tracks.iter().map(|x| x.track.clone()).collect();
                        vctx.actions.push(ViewAction::PlayTrack(item.track.clone(), Some(list)));
                    }
                }
            });

        egui::Frame::NONE
            .fill(vctx.pal.surface)
            .stroke(Stroke::new(1.0, vctx.pal.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(&mut cols[1], |ui| {
                ui.label(RichText::new("Top Artists").size(15.0).strong());
                ui.add_space(6.0);
                for (i, a) in st.top_artists.iter().enumerate() {
                    if ui.button(format!("#{} {} ({} plays • {}m)", i + 1, truncate_chars(&a.artist, 22), a.play_count, a.total_secs / 60)).clicked() {
                        if let Some(aid) = &a.artist_id {
                            vctx.actions.push(ViewAction::Navigate(Route::Artist { browse_id: aid.clone() }));
                        } else {
                            vctx.actions.push(ViewAction::Navigate(Route::Search { query: a.artist.clone(), filter: "all".to_string() }));
                        }
                    }
                }
            });
    });

    if !st.top_albums.is_empty() {
        ui.add_space(14.0);
        ui.label(RichText::new("Top Albums").size(16.0).strong());
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (i, al) in st.top_albums.iter().enumerate() {
                let tex = vctx.tex(&al.thumbnail);
                if media_card(ui, Id::new(("top_alb", i, &al.album)), &al.album, &format!("{} • {} plays", al.artist, al.play_count), tex, false, 158.0, vctx.pal) {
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

fn draw_bar_chart_card(ui: &mut Ui, title: &str, data: &[(&str, u64)], bar_col: Color32, pal: Palette) {
    egui::Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(14.5).strong());
            ui.add_space(8.0);
            let max_v = data.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 110.0), Sense::hover());
            let n = data.len().max(1);
            let slot_w = rect.width() / n as f32;
            for (i, (lbl, v)) in data.iter().enumerate() {
                let h = if *v == 0 { 3.0 } else { (rect.height() - 22.0) * (*v as f32 / max_v as f32).max(0.08) };
                let x = rect.left() + i as f32 * slot_w + slot_w * 0.18;
                let w = (slot_w * 0.64).max(3.0);
                let br = Rect::from_min_max(Pos2::new(x, rect.bottom() - 18.0 - h), Pos2::new(x + w, rect.bottom() - 18.0));
                ui.painter().rect_filled(br, CornerRadius::same(3), if *v > 0 { bar_col } else { with_alpha(pal.text_muted, 35) });
                if !lbl.is_empty() {
                    ui.painter().text(Pos2::new(x + w * 0.5, rect.bottom() - 7.0), egui::Align2::CENTER_CENTER, lbl, FontId::proportional(10.0), pal.text_muted);
                }
            }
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

    ui.horizontal_wrapped(|ui| {
        for (id, name, genre, url) in BUILTIN_RADIO {
            let st = RadioStation {
                id: (*id).to_string(),
                name: (*name).to_string(),
                genre: (*genre).to_string(),
                url: (*url).to_string(),
                thumbnail: String::new(),
                is_custom: false,
            };
            if media_card(ui, Id::new(("radio_bi", *id)), name, genre, None, false, 180.0, vctx.pal) {
                vctx.actions.push(ViewAction::PlayLiveRadio(st));
            }
        }
        for st in custom_stations {
            if media_card(ui, Id::new(("radio_cu", &st.id)), &st.name, &st.genre, None, false, 180.0, vctx.pal) {
                vctx.actions.push(ViewAction::PlayLiveRadio(st.clone()));
            }
        }
    });

    ui.add_space(18.0);
    egui::Frame::NONE
        .fill(vctx.pal.surface)
        .stroke(Stroke::new(1.0, vctx.pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.label(RichText::new("Add Custom Radio Stream (MP3 / AAC / YouTube Live URL)").size(14.0).strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(new_name).hint_text("Station name").desired_width(150.0));
                ui.add(egui::TextEdit::singleline(new_genre).hint_text("Genre").desired_width(110.0));
                ui.add(egui::TextEdit::singleline(new_url).hint_text("Stream URL").desired_width(240.0));
                if pill_button(ui, "+ Add", true, vctx.pal).clicked() && !new_name.trim().is_empty() && !new_url.trim().is_empty() {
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
                        if pill_button(ui, &format!("✕ {}", st.name), false, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::DeleteCustomRadio(st.id.clone()));
                        }
                    }
                });
            }
        });
}

/// Interactive GPU-Rendered 2D Music Galaxy Starfield Constellation!
pub fn show_galaxy_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, tracks: &[Track]) {
    ui.label(RichText::new("INTERACTIVE CONSTELLATION").size(10.5).color(vctx.pal.text_muted));
    ui.label(RichText::new("Music Galaxy").size(24.0).strong());
    ui.add_space(8.0);
    if tracks.is_empty() {
        ui.label(RichText::new("Play or like a few songs to populate your Music Galaxy!").color(vctx.pal.text_muted));
        return;
    }

    let size = Vec2::new(ui.available_width(), (ui.available_height() - 24.0).max(380.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(7, 9, 15));

    let t = ui.input(|i| i.time) as f32;
    let center = rect.center();
    let mut positions = Vec::with_capacity(tracks.len());
    for (i, tr) in tracks.iter().take(70).enumerate() {
        let angle = i as f32 * 2.39996 + t * 0.025;
        let rad = 32.0 + (i as f32).sqrt() * (rect.width().min(rect.height()) * 0.052);
        let pos = Pos2::new(center.x + angle.cos() * rad * 1.25, center.y + angle.sin() * rad * 0.85);
        positions.push((pos, tr));
    }

    // Subtle constellation lines connecting nearby stars
    for i in 0..positions.len() {
        for j in (i + 1)..positions.len().min(i + 5) {
            if positions[i].0.distance(positions[j].0) < 110.0 {
                p.line_segment([positions[i].0, positions[j].0], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18)));
            }
        }
    }

    let hover = resp.hover_pos();
    for (pos, tr) in &positions {
        let is_cur = vctx.current_track_id == Some(tr.video_id.as_str());
        let near = hover.map(|h| h.distance(*pos) < 15.0).unwrap_or(false);
        let r = if is_cur { 8.5 } else if near { 7.5 } else { 4.8 };
        let col = if is_cur || near { vctx.pal.accent } else { Color32::from_rgb(196, 206, 238) };
        p.circle_filled(*pos, r * 1.9, with_alpha(col, 40));
        p.circle_filled(*pos, r, col);
        if near || is_cur {
            p.text(
                Pos2::new(pos.x, pos.y - 16.0),
                egui::Align2::CENTER_CENTER,
                format!("{} — {}", tr.title, tr.artist),
                FontId::proportional(12.0),
                Color32::WHITE,
            );
            if resp.clicked() {
                vctx.actions.push(ViewAction::PlayTrack((*tr).clone(), Some(tracks.to_vec())));
            }
        }
    }
    if !vctx.eco_mode {
        ui.ctx().request_repaint();
    }
}

pub fn show_downloads_view(ui: &mut Ui, vctx: &mut ViewCtx<'_>, downloads: &[DownloadItem]) {
    ui.label(RichText::new("OFFLINE DOWNLOADS").size(10.5).color(vctx.pal.text_muted));
    ui.label(RichText::new("Downloads").size(24.0).strong());
    ui.add_space(10.0);
    if downloads.is_empty() {
        ui.label(RichText::new("Click ⬇ on any song to download it for offline playback.").color(vctx.pal.text_muted));
        return;
    }
    for dl in downloads {
        egui::Frame::NONE
            .fill(vctx.pal.surface)
            .stroke(Stroke::new(1.0, vctx.pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&dl.title).size(13.5).strong());
                        ui.label(RichText::new(format!("{} • {} ({:.0}%)", dl.artist, dl.status, dl.progress)).size(11.5).color(vctx.pal.text_muted));
                    });
                    if dl.status == "completed" {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if pill_button(ui, "▶ Play", true, vctx.pal).clicked() {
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
                        });
                    }
                });
            });
        ui.add_space(6.0);
    }
}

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
    cookie_input: &mut String,
) {
    ui.horizontal(|ui| {
        for (i, lbl) in ["Appearance", "Audio & EQ", "Desktop", "Downloads", "Account", "Logs"].iter().enumerate() {
            if pill_button(ui, lbl, *tab == i, vctx.pal).clicked() {
                *tab = i;
            }
        }
    });
    ui.add_space(14.0);

    match *tab {
        0 => {
            collapsible_section(ui, "set_themes", "Themes & Color Palette", &format!("{} presets", THEME_PRESETS.len()), vctx.pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for p in THEME_PRESETS {
                        let active = settings.glass.bg_color.eq_ignore_ascii_case(p.bg) && settings.glass.accent_color.eq_ignore_ascii_case(p.accent);
                        if pill_button(ui, p.name, active, vctx.pal).clicked() {
                            settings.glass.theme_mode = p.mode.to_string();
                            settings.glass.custom_colors_enabled = true;
                            settings.glass.bg_color = p.bg.to_string();
                            settings.glass.surface_color = p.surface.to_string();
                            settings.glass.accent_color = p.accent.to_string();
                            settings.glass.text_color = p.text.to_string();
                            settings.glass.muted_text_color = p.muted.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("UI Scale (%)");
                    if ui.add(egui::Slider::new(&mut settings.glass.ui_scale, 90..=115).suffix("%")).changed() {
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Corner Radius");
                    if ui.add(egui::Slider::new(&mut settings.glass.border_radius, 6..=22).suffix("px")).changed() {
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
            });
            ui.add_space(8.0);
            let loader_sum = settings.glass.loader_style.clone();
            collapsible_section(ui, "set_motion", "Motion, Loading Animation & Eco Mode", &loader_sum, vctx.pal, |ui| {
                ui.label(RichText::new("Loading Indicator Style (live preview)").size(13.0).strong());
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (id, label, desc) in LOADER_STYLES {
                        let active = settings.glass.loader_style == *id;
                        egui::Frame::NONE
                            .fill(if active { vctx.pal.accent_soft } else { vctx.pal.card })
                            .stroke(Stroke::new(1.0, if active { vctx.pal.accent } else { vctx.pal.border }))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(178.0);
                                let resp = ui
                                    .horizontal(|ui| {
                                        paint_app_loader(ui, 22.0, id, if active { vctx.pal.accent } else { vctx.pal.text });
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(*label).size(12.5).strong());
                                            ui.label(RichText::new(*desc).size(10.5).color(vctx.pal.text_muted));
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                if resp.clicked() {
                                    settings.glass.loader_style = (*id).to_string();
                                    vctx.actions.push(ViewAction::SettingsChanged);
                                }
                            });
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Auto-scroll Home carousels (Listen Again)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.auto_scroll_carousels, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Eco Power Mode (pauses background visual motion)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.eco_mode, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Zen Mode (hide sidebar)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.glass.zen_mode, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
            });
        }
        1 => {
            let qual_sum = settings.audio.streaming_quality.clone();
            collapsible_section(ui, "set_audio_out", "Output Device & Quality", &qual_sum, vctx.pal, |ui| {
                ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    ui.label("Streaming Quality:");
                    for q in ["maximum", "high", "normal", "saver"] {
                        if pill_button(ui, q, settings.audio.streaming_quality == q, vctx.pal).clicked() {
                            settings.audio.streaming_quality = q.to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Loudness Normalization (-14 LUFS)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.audio.normalize_loudness, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Auto-pause on headphones disconnect");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.audio.auto_pause_on_device_change, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Crossfade (seconds)");
                    if ui.add(egui::Slider::new(&mut settings.audio.crossfade_secs, 0.0..=6.0).suffix("s")).changed() {
                        vctx.actions.push(ViewAction::SettingsChanged);
                    }
                });
            });
            ui.add_space(8.0);
            let eq_sum = settings.audio.eq.preset.clone();
            collapsible_section(ui, "set_eq", "10-Band Audiophile Equalizer", &eq_sum, vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Enable 10-Band EQ");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.audio.eq.enabled, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, bands) in EQ_PRESETS {
                        if pill_button(ui, name, settings.audio.eq.preset == *name, vctx.pal).clicked() {
                            settings.audio.eq.enabled = true;
                            settings.audio.eq.preset = (*name).to_string();
                            settings.audio.eq.bands = *bands;
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.add_space(6.0);
                if eq_bands_ui(ui, &mut settings.audio.eq.bands, vctx.pal) {
                    settings.audio.eq.preset = "Custom".to_string();
                    vctx.actions.push(ViewAction::SettingsChanged);
                }
            });
        }
        2 => {
            collapsible_section(ui, "set_desktop", "Windows Desktop & Dynamic Island", if settings.mini_player_on_close { "Dynamic Island on close" } else { "Standard" }, vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Always-on-top Dynamic Island when closing app");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.mini_player_on_close, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Windows Media Keys (SMTC)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.media_keys_enabled, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Discord Rich Presence");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.discord_rpc_enabled, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Restore queue & session on startup");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if toggle_switch(ui, &mut settings.restore_session, vctx.pal) {
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    });
                });
            });
        }
        3 => {
            let dl_sum = settings.downloads.format.clone();
            collapsible_section(ui, "set_dl", "Downloads, Local Folders & Cache", &dl_sum, vctx.pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Download Folder: {}", if settings.downloads.directory.is_empty() { "Default Music/LiquidYTM" } else { &settings.downloads.directory }));
                    if pill_button(ui, "Choose Folder", false, vctx.pal).clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            settings.downloads.directory = folder.to_string_lossy().to_string();
                            vctx.actions.push(ViewAction::SettingsChanged);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Local Music Folders:");
                    if pill_button(ui, "+ Add Folder", false, vctx.pal).clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            let s = folder.to_string_lossy().to_string();
                            if !settings.downloads.local_music_folders.contains(&s) {
                                settings.downloads.local_music_folders.push(s);
                                vctx.actions.push(ViewAction::SettingsChanged);
                                vctx.actions.push(ViewAction::ScanLocalFolders);
                            }
                        }
                    }
                    if pill_button(ui, "↻ Rescan", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::ScanLocalFolders);
                    }
                });
                if let Some(cs) = cache_stats {
                    ui.horizontal(|ui| {
                        ui.label(format!("Audio Cache: {:.1} MB ({} files)", cs.used_bytes as f64 / 1_048_576.0, cs.file_count));
                        if pill_button(ui, "Clear Cache", false, vctx.pal).clicked() {
                            vctx.actions.push(ViewAction::ClearCache);
                        }
                    });
                }
            });
        }
        4 => {
            collapsible_section(ui, "set_acc", "YouTube Music Account & Engine", if account.logged_in { "Signed in" } else { "Guest" }, vctx.pal, |ui| {
                ui.label(format!(
                    "Status: {} ({})",
                    if account.logged_in { account.name.as_deref().unwrap_or("Signed in") } else { "Guest Mode" },
                    account.auth_source
                ));
                if account.logged_in {
                    if pill_button(ui, "Sign Out", false, vctx.pal).clicked() {
                        vctx.actions.push(ViewAction::Logout);
                    }
                } else {
                    ui.label(RichText::new("Paste Netscape cookies.txt or Cookie header from music.youtube.com:").size(12.0).color(vctx.pal.text_muted));
                    ui.add(egui::TextEdit::multiline(cookie_input).desired_rows(3).desired_width(f32::INFINITY));
                    if pill_button(ui, "Import Cookies & Sign In", true, vctx.pal).clicked() && !cookie_input.trim().is_empty() {
                        vctx.actions.push(ViewAction::ImportCookies(cookie_input.clone()));
                        cookie_input.clear();
                    }
                }
                if let Some(bin) = binaries {
                    ui.add_space(6.0);
                    ui.label(format!("yt-dlp: {} • ffmpeg: {}", if bin.ytdlp_installed { "Installed" } else { "Missing" }, if bin.ffmpeg_installed { "Installed" } else { "Missing" }));
                }
            });
        }
        _ => {
            let entries = logger::get_entries();
            ui.label(RichText::new(format!("Diagnostic Logs ({} entries) — 100% Pure Rust Native Runtime (Zero WebView2)", entries.len())).size(13.0).color(vctx.pal.text_muted));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("logs_scroll").max_height(420.0).show(ui, |ui| {
                for e in entries.iter().rev().take(120) {
                    ui.label(RichText::new(format!("[{}] [{}] {}: {}", e.timestamp, e.level, e.scope, e.message)).size(11.5).monospace());
                }
            });
        }
    }
}
