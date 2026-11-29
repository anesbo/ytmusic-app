#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

// Reuse 100% of our existing pure-Rust audiophile backend modules directly (ZERO Tauri, ZERO WebView2!)
#[path = "../../src-tauri/src/audio/mod.rs"]
pub mod audio;
#[path = "../../src-tauri/src/auth.rs"]
pub mod auth;
#[path = "../../src-tauri/src/binaries.rs"]
pub mod binaries;
#[path = "../../src-tauri/src/db.rs"]
pub mod db;
#[path = "../../src-tauri/src/innertube.rs"]
pub mod innertube;
#[path = "../../src-tauri/src/integrations.rs"]
pub mod integrations;
#[path = "../../src-tauri/src/local_library.rs"]
pub mod local_library;
#[path = "../../src-tauri/src/logger.rs"]
pub mod logger;
#[path = "../../src-tauri/src/models.rs"]
pub mod models;
#[path = "../../src-tauri/src/scrobbler.rs"]
pub mod scrobbler;
#[path = "../../src-tauri/src/ytdlp.rs"]
pub mod ytdlp;

mod backend;
mod overlays;
mod theme;
mod views;
mod widgets;

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, Id, Layout, Pos2, RichText, Sense, Stroke, Vec2,
    ViewportCommand,
};

use crate::backend::{acquire_single_instance, ArtworkCache, NativeBackend, SingleInstanceGuard, UiEvent};
use crate::models::{
    AccountInfo, AppSettings, ArtistDetail, AudioDeviceInfo, BinaryStatus, CacheStats,
    DownloadItem, ExploreResponse, HomeResponse, ListeningStats, LocalPlaylistSummary, LyricsData,
    PinnedItem, PlaybackSnapshot, PlaylistDetail, RadioStation, SavedSessionState, SearchResponse,
    ShelfItem, Track, TrackBookmark,
};
use crate::overlays::{
    show_dynamic_island_viewport, show_kinetic_stage, show_now_playing_overlay, show_player_bar,
    KineticStyle, NowPlayingTab, PlayerPopover,
};
use crate::theme::{apply_egui_style, paint_brand_logo, palette_from_settings};
use crate::views::{
    show_artist_view, show_downloads_view, show_explore_view, show_galaxy_view, show_home_view,
    show_library_view, show_playlist_view, show_radio_view, show_search_view, show_settings_view,
    show_stats_view, Route, ViewAction, ViewCtx, TASTE_VIBES,
};
use crate::widgets::{pill_button, small_icon_btn, truncate_chars};

struct LiquidYtmApp {
    backend: Arc<NativeBackend>,
    rx: Receiver<UiEvent>,
    art: ArtworkCache,
    settings: AppSettings,
    account: AccountInfo,
    snap: PlaybackSnapshot,
    devices: Vec<AudioDeviceInfo>,
    binaries: Option<BinaryStatus>,
    cache_stats: Option<CacheStats>,

    // Navigation history
    history: Vec<Route>,
    hist_idx: usize,
    search_input: String,

    // Playback queue & state
    queue: Vec<Track>,
    queue_idx: isize,
    shuffle: bool,
    repeat_mode: String,
    lyrics: Option<LyricsData>,
    lyrics_loading: bool,
    lyrics_browse_id: Option<String>,
    bookmarks: Vec<TrackBookmark>,
    ab_loop: (Option<u64>, Option<u64>),
    sleep_ends_at_ms: Option<i64>,
    last_track_id: Option<String>,
    last_session_save: f64,

    // View caches
    home_data: Option<HomeResponse>,
    home_loading: bool,
    home_error: Option<String>,
    home_mood: String,
    explore_data: Option<ExploreResponse>,
    explore_loading: bool,
    search_data: Option<SearchResponse>,
    search_loading: bool,
    playlist_data: Option<PlaylistDetail>,
    playlist_loading: bool,
    playlist_reorder: bool,
    artist_data: Option<ArtistDetail>,
    artist_loading: bool,
    stats_data: Option<ListeningStats>,
    stats_loading: bool,

    // Library
    local_playlists: Vec<LocalPlaylistSummary>,
    remote_playlists: Vec<ShelfItem>,
    liked_tracks: Vec<Track>,
    downloaded_tracks: Vec<Track>,
    local_tracks: Vec<Track>,
    recent_history: Vec<Track>,
    downloads: Vec<DownloadItem>,
    pinned: Vec<PinnedItem>,
    custom_radio: Vec<RadioStation>,

    // Interactive overlays & floating windows
    now_playing_open: bool,
    np_tab: NowPlayingTab,
    player_popover: PlayerPopover,
    island_open: bool,
    island_expanded: bool,
    main_hidden_for_island: bool,
    kinetic_open: bool,
    kinetic_style: KineticStyle,
    galaxy_enabled: bool,
    is_fullscreen: bool,
    is_maximized: bool,

    // Home Taste FAB & Vibe Mixer
    taste_idx: isize,
    taste_busy: bool,
    vibe_open: bool,
    vibe_id: String,
    discovery_pct: u32,

    // Modals & Inputs
    create_pl_open: bool,
    new_pl_title: String,
    new_pl_desc: String,
    add_track_modal: Option<Track>,
    radio_name: String,
    radio_genre: String,
    radio_url: String,
    cookie_input: String,
    toasts: Vec<(String, f64)>,
}

impl LiquidYtmApp {
    fn new(cc: &eframe::CreationContext<'_>, backend: Arc<NativeBackend>) -> Self {
        backend.bind_egui_ctx(cc.egui_ctx.clone());
        let rx = backend.rx.lock().unwrap().take().expect("rx taken once");
        let settings = backend.settings.read().unwrap().clone();
        let account = backend.auth.account_info();
        let devices = backend.list_audio_devices();
        let pinned = backend.load_pinned();
        let custom_radio = backend.load_custom_radio();
        let recent_history = backend.db.get_recent_history(24).unwrap_or_default();
        let liked_tracks = backend.db.get_liked_tracks_local().unwrap_or_default();
        let downloaded_tracks = backend.db.get_downloaded_tracks().unwrap_or_default();
        let local_tracks = backend.db.get_local_library_tracks().unwrap_or_default();
        let downloads = backend.db.list_downloads().unwrap_or_default();
        let local_playlists = backend.db.list_local_playlists().unwrap_or_default();

        let (queue, queue_idx, shuffle, repeat_mode) = if settings.restore_session {
            if let Some(s) = backend.load_session() {
                (s.queue, s.queue_index as isize, s.shuffle, s.repeat_mode)
            } else {
                (Vec::new(), -1, false, "off".to_string())
            }
        } else {
            (Vec::new(), -1, false, "off".to_string())
        };

        // Kick off initial async fetches
        backend.fetch_home(None);
        backend.fetch_libraries();
        {
            let b = Arc::clone(&backend);
            backend.rt.spawn(async move {
                let st = b.binaries.status().await;
                b.emit(UiEvent::BinariesLoaded(st));
                let max_mb = b.settings.read().unwrap().downloads.max_cache_mb;
                b.emit(UiEvent::CacheStatsLoaded(b.cache.stats(max_mb)));
            });
        }

        let pal = palette_from_settings(&settings.glass);
        apply_egui_style(&cc.egui_ctx, pal, settings.glass.ui_scale);

        Self {
            backend,
            rx,
            art: ArtworkCache::new(),
            settings,
            account,
            snap: PlaybackSnapshot {
                is_playing: false,
                is_loading: false,
                position_ms: 0,
                duration_ms: 0,
                buffered_ratio: 0.0,
                volume: 0.85,
                muted: false,
                current_track: None,
                telemetry: None,
                error: None,
            },
            devices,
            binaries: None,
            cache_stats: None,
            history: vec![Route::Home],
            hist_idx: 0,
            search_input: String::new(),
            queue,
            queue_idx,
            shuffle,
            repeat_mode,
            lyrics: None,
            lyrics_loading: false,
            lyrics_browse_id: None,
            bookmarks: Vec::new(),
            ab_loop: (None, None),
            sleep_ends_at_ms: None,
            last_track_id: None,
            last_session_save: 0.0,
            home_data: None,
            home_loading: true,
            home_error: None,
            home_mood: String::new(),
            explore_data: None,
            explore_loading: false,
            search_data: None,
            search_loading: false,
            playlist_data: None,
            playlist_loading: false,
            playlist_reorder: false,
            artist_data: None,
            artist_loading: false,
            stats_data: None,
            stats_loading: false,
            local_playlists,
            remote_playlists: Vec::new(),
            liked_tracks,
            downloaded_tracks,
            local_tracks,
            recent_history,
            downloads,
            pinned,
            custom_radio,
            now_playing_open: false,
            np_tab: NowPlayingTab::UpNext,
            player_popover: PlayerPopover::None,
            island_open: false,
            island_expanded: false,
            main_hidden_for_island: false,
            kinetic_open: false,
            kinetic_style: KineticStyle::Silk,
            galaxy_enabled: false,
            is_fullscreen: false,
            is_maximized: false,
            taste_idx: -1,
            taste_busy: false,
            vibe_open: false,
            vibe_id: "your_mix".to_string(),
            discovery_pct: 50,
            create_pl_open: false,
            new_pl_title: String::new(),
            new_pl_desc: String::new(),
            add_track_modal: None,
            radio_name: String::new(),
            radio_genre: String::new(),
            radio_url: String::new(),
            cookie_input: String::new(),
            toasts: Vec::new(),
        }
    }

    fn route(&self) -> &Route {
        &self.history[self.hist_idx]
    }

    fn toast(&mut self, msg: impl Into<String>, now: f64) {
        self.toasts.push((msg.into(), now + 3.6));
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn navigate(&mut self, next: Route) {
        self.now_playing_open = false;
        self.playlist_reorder = false;
        self.history.truncate(self.hist_idx + 1);
        self.history.push(next.clone());
        self.hist_idx = self.history.len() - 1;
        match next {
            Route::Home => {
                if self.home_data.is_none() {
                    self.home_loading = true;
                    self.backend.fetch_home(None);
                }
            }
            Route::Explore => {
                if self.explore_data.is_none() {
                    self.explore_loading = true;
                    self.backend.fetch_explore();
                }
            }
            Route::Search { query, filter } => {
                self.search_loading = true;
                self.backend.fetch_search(query, filter);
            }
            Route::Playlist { id, is_local, smart_kind } => {
                self.playlist_loading = true;
                self.playlist_data = None;
                self.backend.fetch_playlist(id, is_local, smart_kind);
            }
            Route::Artist { browse_id } => {
                self.artist_loading = true;
                self.artist_data = None;
                self.backend.fetch_artist(browse_id);
            }
            Route::Stats => {
                self.stats_loading = true;
                self.backend.fetch_stats();
            }
            Route::Library { .. } => {
                self.liked_tracks = self.backend.db.get_liked_tracks_local().unwrap_or_default();
                self.downloaded_tracks = self.backend.db.get_downloaded_tracks().unwrap_or_default();
                self.local_tracks = self.backend.db.get_local_library_tracks().unwrap_or_default();
                self.recent_history = self.backend.db.get_recent_history(30).unwrap_or_default();
                self.backend.fetch_libraries();
            }
            Route::Downloads => {
                self.downloads = self.backend.db.list_downloads().unwrap_or_default();
            }
            _ => {}
        }
    }

    fn play_track(&mut self, track: Track, list: Option<Vec<Track>>) {
        if let Some(l) = list {
            if !l.is_empty() {
                let idx = l.iter().position(|t| t.video_id == track.video_id).unwrap_or(0) as isize;
                self.queue = l;
                self.queue_idx = idx;
            }
        } else {
            self.queue = vec![track.clone()];
            self.queue_idx = 0;
        }
        self.ab_loop = (None, None);
        self.lyrics = None;
        self.lyrics_loading = true;
        self.bookmarks = self.backend.db.list_bookmarks(&track.video_id).unwrap_or_default();
        self.backend.play_track(track.clone(), 0, false);
        if !track.video_id.starts_with("localfile_") && !track.video_id.starts_with("live_") {
            self.backend.fetch_watch_playlist(track.video_id.clone(), false);
            self.backend.fetch_lyrics(track, None);
        } else {
            self.lyrics_loading = false;
        }
        self.recent_history = self.backend.db.get_recent_history(24).unwrap_or_default();
    }

    fn advance_next(&mut self, auto_ended: bool) {
        if self.queue.is_empty() {
            return;
        }
        if auto_ended && self.repeat_mode == "one" && self.queue_idx >= 0 {
            if let Some(tr) = self.queue.get(self.queue_idx as usize).cloned() {
                self.backend.play_track(tr, 0, false);
                return;
            }
        }
        let next_idx = if self.shuffle && self.queue.len() > 1 {
            let seed = chrono::Utc::now().timestamp_millis().unsigned_abs() as usize;
            let mut r = seed % self.queue.len();
            if r as isize == self.queue_idx {
                r = (r + 1) % self.queue.len();
            }
            r as isize
        } else {
            let n = self.queue_idx + 1;
            if n >= self.queue.len() as isize {
                if self.repeat_mode == "all" { 0 } else { return; }
            } else {
                n
            }
        };
        if let Some(tr) = self.queue.get(next_idx as usize).cloned() {
            self.queue_idx = next_idx;
            self.ab_loop = (None, None);
            self.lyrics = None;
            self.lyrics_loading = true;
            self.bookmarks = self.backend.db.list_bookmarks(&tr.video_id).unwrap_or_default();
            self.backend.play_track(tr.clone(), 0, self.settings.audio.crossfade_secs > 0.0 && auto_ended);
            self.backend.fetch_lyrics(tr, self.lyrics_browse_id.clone());
        }
    }

    fn play_prev(&mut self) {
        if self.snap.position_ms > 4000 {
            self.backend.audio.seek(0);
            return;
        }
        if self.queue.is_empty() {
            return;
        }
        let prev = if self.queue_idx > 0 { self.queue_idx - 1 } else { 0 };
        if let Some(tr) = self.queue.get(prev as usize).cloned() {
            self.queue_idx = prev;
            self.backend.play_track(tr.clone(), 0, false);
            self.backend.fetch_lyrics(tr, None);
        }
    }

    fn process_events(&mut self, ctx: &egui::Context, now: f64) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                UiEvent::Toast(m) => self.toast(m, now),
                UiEvent::HomeLoaded { mood, result } => {
                    if mood == self.home_mood {
                        self.home_loading = false;
                        match result {
                            Ok(d) => { self.home_data = Some(d); self.home_error = None; }
                            Err(e) => self.home_error = Some(e),
                        }
                    }
                }
                UiEvent::ExploreLoaded(res) => {
                    self.explore_loading = false;
                    if let Ok(d) = res { self.explore_data = Some(d); }
                }
                UiEvent::SearchLoaded { result, .. } => {
                    self.search_loading = false;
                    if let Ok(d) = result { self.search_data = Some(d); }
                }
                UiEvent::PlaylistLoaded { result, .. } => {
                    self.playlist_loading = false;
                    if let Ok(d) = result { self.playlist_data = Some(d); }
                }
                UiEvent::ArtistLoaded { result, .. } => {
                    self.artist_loading = false;
                    if let Ok(d) = result { self.artist_data = Some(d); }
                }
                UiEvent::LibrariesLoaded { local, remote } => {
                    self.local_playlists = local;
                    self.remote_playlists = remote;
                }
                UiEvent::LikedLoaded(v) => self.liked_tracks = v,
                UiEvent::HistoryLoaded(v) => self.recent_history = v,
                UiEvent::DownloadsLoaded(v) => self.downloads = v,
                UiEvent::LocalTracksLoaded(v) => self.local_tracks = v,
                UiEvent::StatsLoaded(res) => {
                    self.stats_loading = false;
                    if let Ok(s) = res { self.stats_data = Some(s); }
                }
                UiEvent::LyricsLoaded { video_id, result } => {
                    if self.snap.current_track.as_ref().map(|t| t.video_id.as_str()) == Some(video_id.as_str()) {
                        self.lyrics_loading = false;
                        self.lyrics = result.ok();
                    }
                }
                UiEvent::WatchLoaded { video_id, watch, auto_play } => {
                    self.lyrics_browse_id = watch.lyrics_browse_id;
                    if auto_play && !watch.tracks.is_empty() {
                        self.play_track(watch.tracks[0].clone(), Some(watch.tracks));
                    } else if self.queue.len() <= 1 && watch.tracks.len() > 1 {
                        if let Some(cur) = self.queue.first().cloned() {
                            if cur.video_id == video_id {
                                let mut next = vec![cur];
                                next.extend(watch.tracks.into_iter().filter(|w| w.video_id != video_id));
                                self.queue = next;
                                self.queue_idx = 0;
                            }
                        }
                    }
                }
                UiEvent::TasteQueueReady { label, tracks } => {
                    self.taste_busy = false;
                    if let Some(first) = tracks.first().cloned() {
                        let n = tracks.len();
                        self.play_track(first, Some(tracks));
                        self.toast(format!("Playing {label} ({n} tracks)"), now);
                    } else {
                        self.toast("Play a few songs first so LiquidYTM can learn your taste!", now);
                    }
                }
                UiEvent::AccountUpdated(acc) => self.account = acc,
                UiEvent::BinariesLoaded(b) => self.binaries = Some(b),
                UiEvent::CacheStatsLoaded(cs) => self.cache_stats = Some(cs),
                UiEvent::BookmarksLoaded { items, .. } => self.bookmarks = items,
                UiEvent::ArtworkLoaded { url, image } => self.art.insert(ctx, url, image),
                UiEvent::TrackEnded => self.advance_next(true),
                UiEvent::MediaControl(act) => {
                    if act == "next" { self.advance_next(false); }
                    else if act == "previous" { self.play_prev(); }
                }
                UiEvent::WakeMainWindow => {
                    self.main_hidden_for_island = false;
                    self.island_open = false;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }
    }

    fn handle_actions(&mut self, actions: Vec<ViewAction>, now: f64) {
        for act in actions {
            match act {
                ViewAction::Navigate(r) => self.navigate(r),
                ViewAction::PlayTrack(tr, list) => self.play_track(tr, list),
                ViewAction::StartRadio(tr) => {
                    self.toast(format!("Starting radio for \"{}\"...", tr.title), now);
                    self.backend.fetch_watch_playlist(tr.video_id, true);
                }
                ViewAction::LikeTrack(tr) => {
                    let next = if tr.like_status.as_deref() == Some("LIKE") { "INDIFFERENT" } else { "LIKE" };
                    self.backend.rate_track(tr, next.to_string());
                }
                ViewAction::DownloadTrack(tr) => self.backend.enqueue_download(tr),
                ViewAction::OpenAddToPlaylist(tr) => self.add_track_modal = Some(tr),
                ViewAction::RefreshHome(mood, _force) => {
                    self.home_loading = true;
                    self.backend.fetch_home(mood);
                }
                ViewAction::RefreshExplore => {
                    self.explore_loading = true;
                    self.backend.fetch_explore();
                }
                ViewAction::RefreshStats => {
                    self.stats_loading = true;
                    self.backend.fetch_stats();
                }
                ViewAction::RefreshLibraries => self.backend.fetch_libraries(),
                ViewAction::TogglePin(item) => {
                    if self.pinned.iter().any(|p| p.id == item.id) {
                        self.pinned.retain(|p| p.id != item.id);
                        self.toast(format!("Unpinned \"{}\"", item.title), now);
                    } else {
                        self.pinned.insert(0, item.clone());
                        self.pinned.truncate(6);
                        self.toast(format!("Pinned \"{}\" to Home", item.title), now);
                    }
                    self.backend.save_pinned(&self.pinned);
                }
                ViewAction::Unpin(id) => {
                    self.pinned.retain(|p| p.id != id);
                    self.backend.save_pinned(&self.pinned);
                }
                ViewAction::PlayLiveRadio(st) => {
                    self.toast(format!("Tuning into {}...", st.name), now);
                    self.backend.play_live_radio(st);
                }
                ViewAction::AddCustomRadio(st) => {
                    self.custom_radio.push(st);
                    self.backend.save_custom_radio(&self.custom_radio);
                    self.toast("Added custom radio station", now);
                }
                ViewAction::DeleteCustomRadio(id) => {
                    self.custom_radio.retain(|s| s.id != id);
                    self.backend.save_custom_radio(&self.custom_radio);
                }
                ViewAction::ReorderPlaylist { id, tracks } => {
                    let ids: Vec<String> = tracks.iter().map(|t| t.video_id.clone()).collect();
                    let _ = self.backend.db.save_playlist_order(&id, &ids);
                    if let Some(pl) = self.playlist_data.as_mut() {
                        if pl.id == id {
                            pl.tracks = tracks;
                        }
                    }
                    self.toast("Saved new playlist order", now);
                }
                ViewAction::RemoveFromLocalPlaylist { playlist_id, video_id } => {
                    let _ = self.backend.db.remove_track_from_local_playlist(&playlist_id, &video_id);
                    if let Some(pl) = self.playlist_data.as_mut() {
                        pl.tracks.retain(|t| t.video_id != video_id);
                        pl.track_count = pl.tracks.len();
                    }
                    self.backend.fetch_libraries();
                    self.toast("Removed track from playlist", now);
                }
                ViewAction::OpenCreatePlaylist => self.create_pl_open = true,
                ViewAction::SettingsChanged => {
                    self.backend.save_settings(self.settings.clone());
                }
                ViewAction::ImportCookies(raw) => {
                    let res = if raw.contains('\t') {
                        self.backend.auth.import_netscape_cookies(&raw)
                    } else {
                        self.backend.auth.import_raw_cookie_header(&raw)
                    };
                    match res {
                        Ok(n) => {
                            self.account = self.backend.auth.account_info();
                            self.toast(format!("Imported {n} cookies — signed in!"), now);
                            let b = Arc::clone(&self.backend);
                            self.backend.rt.spawn(async move {
                                let _ = b.innertube.fetch_account_profile().await;
                                b.emit(UiEvent::AccountUpdated(b.auth.account_info()));
                            });
                            self.backend.fetch_home(None);
                            self.backend.fetch_libraries();
                        }
                        Err(e) => self.toast(format!("Cookie import failed: {e}"), now),
                    }
                }
                ViewAction::Logout => {
                    let _ = self.backend.auth.logout();
                    self.account = self.backend.auth.account_info();
                    self.toast("Signed out", now);
                }
                ViewAction::ClearCache => {
                    let _ = self.backend.cache.clear();
                    self.cache_stats = Some(self.backend.cache.stats(self.settings.downloads.max_cache_mb));
                    self.toast("Audio cache cleared", now);
                }
                ViewAction::ScanLocalFolders => {
                    self.backend.scan_local_folders(self.settings.downloads.local_music_folders.clone());
                }
                ViewAction::TriggerTasteCycle => {
                    self.taste_idx = (self.taste_idx + 1) % TASTE_VIBES.len() as isize;
                    let (id, label, q) = TASTE_VIBES[self.taste_idx as usize];
                    self.vibe_id = id.to_string();
                    let ratio = if id == "your_mix" { 35 } else { 55 };
                    self.discovery_pct = ratio;
                    self.taste_busy = true;
                    self.backend.build_taste_queue(id.to_string(), label.to_string(), q.to_string(), ratio);
                }
                ViewAction::BuildTasteVibe(id, label, q, pct) => {
                    self.taste_busy = true;
                    self.backend.build_taste_queue(id, label, q, pct);
                }
            }
        }
    }
}

impl eframe::App for LiquidYtmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        self.process_events(ctx, now);

        // Live playback snapshot directly from lock-free Rust AudioEngine (zero IPC!)
        self.snap = self.backend.snapshot();
        if self.snap.is_playing || self.snap.is_loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }

        // Handle close button -> switch to Dynamic Island if enabled!
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.settings.mini_player_on_close {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.island_open = true;
                self.main_hidden_for_island = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else {
                self.backend.shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
                self.backend.audio.stop();
            }
        }

        // A-B Loop check
        if self.snap.is_playing {
            if let (Some(a), Some(b)) = self.ab_loop {
                if self.snap.position_ms >= b {
                    self.backend.audio.seek(a);
                }
            }
        }

        // Sleep timer check
        if let Some(ends) = self.sleep_ends_at_ms {
            if chrono::Utc::now().timestamp_millis() >= ends {
                self.backend.audio.pause();
                self.sleep_ends_at_ms = None;
                self.toast("Sleep timer finished — playback paused", now);
            }
        }

        // Periodic session save
        if self.settings.restore_session && !self.queue.is_empty() && now - self.last_session_save > 10.0 {
            self.last_session_save = now;
            self.backend.save_session(&SavedSessionState {
                queue: self.queue.iter().take(120).cloned().collect(),
                queue_index: self.queue_idx as i32,
                position_ms: self.snap.position_ms,
                shuffle: self.shuffle,
                repeat_mode: self.repeat_mode.clone(),
            });
        }

        // Global keyboard shortcuts (when not typing)
        let typing = ctx.wants_keyboard_input();
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.is_fullscreen = !self.is_fullscreen;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.kinetic_open { self.kinetic_open = false; }
            else if self.now_playing_open { self.now_playing_open = false; }
            else if self.player_popover != PlayerPopover::None { self.player_popover = PlayerPopover::None; }
            else if self.is_fullscreen {
                self.is_fullscreen = false;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            }
        }
        if !typing {
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.backend.audio.toggle_play_pause();
            } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) && self.snap.duration_ms > 0 {
                self.backend.audio.seek((self.snap.position_ms + 5000).min(self.snap.duration_ms));
            } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) && self.snap.duration_ms > 0 {
                self.backend.audio.seek(self.snap.position_ms.saturating_sub(5000));
            } else if ctx.input(|i| i.key_pressed(egui::Key::M)) {
                self.backend.audio.set_muted(!self.snap.muted);
            }
        }

        let pal = palette_from_settings(&self.settings.glass);
        apply_egui_style(ctx, pal, self.settings.glass.ui_scale);

        let cur_art_tex = self.snap.current_track.as_ref().and_then(|t| {
            self.art.get_or_request(&t.thumbnail, self.backend.rt.handle(), &self.backend.tx, ctx)
        });

        // Native Floating Dynamic Island OS Window!
        if self.island_open {
            let io = show_dynamic_island_viewport(
                ctx,
                &self.snap,
                cur_art_tex,
                &self.settings.glass.loader_style,
                &mut self.island_expanded,
                pal,
            );
            if io.toggle_play { self.backend.audio.toggle_play_pause(); }
            if io.prev { self.play_prev(); }
            if io.next { self.advance_next(false); }
            if let Some(v) = io.volume { self.backend.audio.set_volume(v); }
            if io.restore_main {
                self.island_open = false;
                self.main_hidden_for_island = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            if io.close_island {
                self.island_open = false;
                if self.main_hidden_for_island {
                    self.main_hidden_for_island = false;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }

        // Custom Frameless Title Bar
        egui::TopBottomPanel::top("titlebar")
            .exact_height(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                // Allow dragging the frameless window by empty titlebar space
                let tb_rect = ui.max_rect();
                let drag_resp = ui.interact(tb_rect, Id::new("tb_drag"), Sense::drag());
                if drag_resp.dragged() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    self.is_maximized = !self.is_maximized;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                }

                ui.horizontal_centered(|ui| {
                    // Custom Vector Brand Logo
                    let (logo_r, logo_resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    paint_brand_logo(ui.painter(), logo_r, pal.accent);
                    if logo_resp.clicked() {
                        self.navigate(Route::Home);
                    }
                    ui.label(RichText::new("LiquidYTM").size(14.5).strong());
                    ui.add_space(6.0);

                    if small_icon_btn(ui, "←", false, "Back", pal) && self.hist_idx > 0 {
                        self.hist_idx -= 1;
                    }
                    if small_icon_btn(ui, "→", false, "Forward", pal) && self.hist_idx + 1 < self.history.len() {
                        self.hist_idx += 1;
                    }
                    if small_icon_btn(ui, "◧", self.settings.glass.zen_mode, "Zen Mode (hide sidebar)", pal) {
                        self.settings.glass.zen_mode = !self.settings.glass.zen_mode;
                        self.backend.save_settings(self.settings.clone());
                    }

                    ui.add_space(14.0);
                    let search_w = (ui.available_width() - 280.0).clamp(160.0, 380.0);
                    let se = ui.add(
                        egui::TextEdit::singleline(&mut self.search_input)
                            .hint_text("Search songs, albums, artists...")
                            .desired_width(search_w),
                    );
                    if se.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.search_input.trim().is_empty() {
                        let q = self.search_input.trim().to_string();
                        self.navigate(Route::Search { query: q, filter: "all".to_string() });
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Native Window Controls (Close / Fullscreen / Maximize / Minimize)
                        if small_icon_btn(ui, "✕", false, "Close", pal) {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        if small_icon_btn(ui, if self.is_maximized { "❐" } else { "□" }, false, "Maximize", pal) {
                            self.is_maximized = !self.is_maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                        }
                        if small_icon_btn(ui, "—", false, "Minimize", pal) {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        ui.add_space(6.0);
                        let acc_lbl = if self.account.logged_in {
                            self.account.name.clone().unwrap_or_else(|| "Signed in".to_string())
                        } else {
                            "Sign in".to_string()
                        };
                        if pill_button(ui, &format!("👤 {}", truncate_chars(&acc_lbl, 14)), false, pal).clicked() {
                            self.navigate(Route::Settings { tab: 4 });
                        }
                    });
                });
            });

        // Bottom Player Bar
        let pb = show_player_bar(
            ctx,
            &self.snap,
            &mut self.settings,
            cur_art_tex,
            self.shuffle,
            &self.repeat_mode,
            self.now_playing_open,
            self.island_open,
            self.kinetic_open,
            self.galaxy_enabled,
            &mut self.player_popover,
            self.ab_loop,
            &self.bookmarks,
            self.sleep_ends_at_ms,
            pal,
        );
        if pb.toggle_play { self.backend.audio.toggle_play_pause(); }
        if pb.prev { self.play_prev(); }
        if pb.next { self.advance_next(false); }
        if let Some(ms) = pb.seek_ms { self.backend.audio.seek(ms); }
        if let Some(v) = pb.volume { self.backend.audio.set_volume(v); }
        if pb.toggle_mute { self.backend.audio.set_muted(!self.snap.muted); }
        if pb.toggle_shuffle { self.shuffle = !self.shuffle; }
        if pb.cycle_repeat {
            self.repeat_mode = match self.repeat_mode.as_str() { "off" => "all", "all" => "one", _ => "off" }.to_string();
        }
        if pb.like_current {
            if let Some(tr) = self.snap.current_track.clone() {
                let next = if tr.like_status.as_deref() == Some("LIKE") { "INDIFFERENT" } else { "LIKE" };
                self.backend.rate_track(tr, next.to_string());
            }
        }
        if pb.download_current {
            if let Some(tr) = self.snap.current_track.clone() {
                self.backend.enqueue_download(tr);
            }
        }
        if pb.toggle_now_playing { self.now_playing_open = !self.now_playing_open; }
        if pb.toggle_island { self.island_open = !self.island_open; }
        if pb.toggle_kinetic { self.kinetic_open = !self.kinetic_open; }
        if pb.toggle_galaxy {
            self.galaxy_enabled = !self.galaxy_enabled;
            if self.galaxy_enabled { self.navigate(Route::Galaxy); }
            else if matches!(self.route(), Route::Galaxy) { self.navigate(Route::Home); }
        }
        if pb.settings_changed {
            self.backend.save_settings(self.settings.clone());
            self.backend.audio.set_playback_speed(self.settings.audio.playback_speed, self.settings.audio.preserve_pitch);
            self.backend.audio.set_pitch_semitones(self.settings.audio.pitch_semitones);
        }
        if let Some(mins) = pb.set_sleep_mins {
            if mins == 0 {
                self.sleep_ends_at_ms = None;
                self.toast("Sleep timer cancelled", now);
            } else {
                self.sleep_ends_at_ms = Some(chrono::Utc::now().timestamp_millis() + (mins as i64) * 60_000);
                self.toast(format!("Sleep timer set for {mins} minutes"), now);
            }
        }
        if pb.cycle_ab_loop {
            match self.ab_loop {
                (None, _) => { self.ab_loop = (Some(self.snap.position_ms), None); self.toast("Loop A set", now); }
                (Some(a), None) => {
                    let b = self.snap.position_ms.max(a + 1000);
                    self.ab_loop = (Some(a), Some(b));
                    self.toast("A-B Loop active", now);
                }
                (Some(_), Some(_)) => { self.ab_loop = (None, None); self.toast("A-B Loop cleared", now); }
            }
        }
        if pb.add_bookmark {
            if let Some(tr) = self.snap.current_track.as_ref() {
                let lbl = crate::theme::format_time_ms(self.snap.position_ms);
                if let Ok(bm) = self.backend.db.add_bookmark(&tr.video_id, self.snap.position_ms, &lbl) {
                    self.bookmarks.push(bm);
                    self.toast(format!("Bookmarked {lbl}"), now);
                }
            }
        }

        // Left Sidebar (hidden in Zen Mode)
        if !self.settings.glass.zen_mode {
            egui::SidePanel::left("sidebar")
                .exact_width(214.0)
                .frame(
                    egui::Frame::NONE
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(10, 12)),
                )
                .show(ctx, |ui| {
                    let cur = self.route().clone();
                    let nav_btn = |ui: &mut egui::Ui, label: &str, active: bool| -> bool {
                        ui.add(
                            egui::Button::new(RichText::new(label).size(13.5).color(if active { Color32::WHITE } else { pal.text }))
                                .fill(if active { pal.accent } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(9))
                                .min_size(Vec2::new(ui.available_width(), 34.0)),
                        )
                        .clicked()
                    };

                    if nav_btn(ui, "🏠  Home", matches!(cur, Route::Home)) { self.navigate(Route::Home); }
                    if nav_btn(ui, "🧭  Explore", matches!(cur, Route::Explore)) { self.navigate(Route::Explore); }
                    if nav_btn(ui, "📻  Live Radio", matches!(cur, Route::Radio)) { self.navigate(Route::Radio); }
                    if self.galaxy_enabled && nav_btn(ui, "✨  Music Galaxy", matches!(cur, Route::Galaxy)) {
                        self.navigate(Route::Galaxy);
                    }
                    if nav_btn(ui, "📚  Library", matches!(cur, Route::Library { .. })) { self.navigate(Route::Library { tab: 0 }); }
                    if nav_btn(ui, "📊  Stats", matches!(cur, Route::Stats)) { self.navigate(Route::Stats); }
                    if nav_btn(ui, "⬇  Downloads", matches!(cur, Route::Downloads)) { self.navigate(Route::Downloads); }
                    if nav_btn(ui, "⚙  Settings", matches!(cur, Route::Settings { .. })) { self.navigate(Route::Settings { tab: 0 }); }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if nav_btn(ui, "♥  Liked Music", matches!(&cur, Route::Playlist { id, .. } if id == "LM")) {
                        self.navigate(Route::Playlist { id: "LM".to_string(), is_local: false, smart_kind: None });
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("PLAYLISTS").size(10.5).color(pal.text_muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if small_icon_btn(ui, "+", false, "New Playlist", pal) {
                                self.create_pl_open = true;
                            }
                        });
                    });
                    egui::ScrollArea::vertical().id_salt("sb_playlists").show(ui, |ui| {
                        let locals = self.local_playlists.clone();
                        for pl in locals {
                            if ui.add(egui::Button::new(RichText::new(truncate_chars(&pl.title, 20)).size(12.5)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(ui.available_width(), 28.0))).clicked() {
                                self.navigate(Route::Playlist { id: pl.id, is_local: true, smart_kind: None });
                            }
                        }
                        let remotes = self.remote_playlists.clone();
                        for pl in remotes {
                            if ui.add(egui::Button::new(RichText::new(truncate_chars(&pl.title, 20)).size(12.5).color(pal.text_muted)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(ui.available_width(), 28.0))).clicked() {
                                self.navigate(Route::Playlist { id: pl.id, is_local: false, smart_kind: None });
                            }
                        }
                    });
                });
        }

        // Main Content Area (Now Playing Overlay OR Active Route View)
        let mut collected_actions = Vec::new();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg).inner_margin(egui::Margin::symmetric(22, 16)))
            .show(ctx, |ui| {
                if self.now_playing_open {
                    let spectrum = if self.settings.audio.visualizer_enabled {
                        self.backend.audio.spectrum_bars()
                    } else {
                        Vec::new()
                    };
                    let mut sel_q = None;
                    let mut rem_q = None;
                    let mut seek_ms = None;
                    let mut shuf_next = false;
                    let mut dedupe = false;
                    let mut close_np = false;
                    show_now_playing_overlay(
                        ui,
                        &self.snap,
                        cur_art_tex,
                        &spectrum,
                        self.settings.audio.visualizer_enabled,
                        &self.queue,
                        self.queue_idx,
                        self.lyrics.as_ref(),
                        self.lyrics_loading,
                        &self.bookmarks,
                        &mut self.np_tab,
                        &self.settings.glass.loader_style,
                        pal,
                        &mut sel_q,
                        &mut rem_q,
                        &mut seek_ms,
                        &mut shuf_next,
                        &mut dedupe,
                        &mut close_np,
                    );
                    if let Some(i) = sel_q {
                        if let Some(tr) = self.queue.get(i).cloned() {
                            self.queue_idx = i as isize;
                            self.backend.play_track(tr.clone(), 0, false);
                            self.backend.fetch_lyrics(tr, None);
                        }
                    }
                    if let Some(i) = rem_q {
                        if i < self.queue.len() {
                            self.queue.remove(i);
                            if (i as isize) < self.queue_idx { self.queue_idx -= 1; }
                        }
                    }
                    if let Some(ms) = seek_ms { self.backend.audio.seek(ms); }
                    if shuf_next && self.queue.len() > (self.queue_idx.max(0) as usize + 2) {
                        let start = (self.queue_idx.max(0) as usize) + 1;
                        let tail = &mut self.queue[start..];
                        let seed = chrono::Utc::now().timestamp_millis().unsigned_abs() as usize;
                        for i in (1..tail.len()).rev() {
                            let j = (seed.wrapping_mul(i + 17)) % (i + 1);
                            tail.swap(i, j);
                        }
                        self.toast("Shuffled Up Next queue", now);
                    }
                    if dedupe {
                        let mut seen = HashSet::new();
                        self.queue.retain(|t| seen.insert(t.video_id.clone()));
                        self.toast("Removed duplicates from queue", now);
                    }
                    if close_np { self.now_playing_open = false; }
                    return;
                }

                let active_route = self.route().clone();
                let cur_id = self.snap.current_track.as_ref().map(|t| t.video_id.clone());
                let loader_style = self.settings.glass.loader_style.clone();
                let auto_scroll = self.settings.glass.auto_scroll_carousels;
                let eco_mode = self.settings.glass.eco_mode;

                egui::ScrollArea::vertical().id_salt("main_content_scroll").show(ui, |ui| {
                    let mut vctx = ViewCtx {
                        backend: &self.backend,
                        art: &mut self.art,
                        egui_ctx: ctx,
                        pal,
                        current_track_id: cur_id.as_deref(),
                        is_playing: self.snap.is_playing,
                        loader_style: &loader_style,
                        auto_scroll,
                        eco_mode,
                        actions: Vec::new(),
                    };

                    match active_route {
                        Route::Home => show_home_view(
                            ui,
                            &mut vctx,
                            self.home_data.as_ref(),
                            self.home_loading,
                            self.home_error.as_deref(),
                            &mut self.home_mood,
                            &self.pinned,
                            &self.recent_history,
                            self.taste_idx,
                            self.taste_busy,
                            &mut self.vibe_open,
                            &mut self.vibe_id,
                            &mut self.discovery_pct,
                        ),
                        Route::Explore => show_explore_view(ui, &mut vctx, self.explore_data.as_ref(), self.explore_loading),
                        Route::Search { query, filter } => show_search_view(ui, &mut vctx, &query, &filter, self.search_data.as_ref(), self.search_loading),
                        Route::Library { mut tab } => {
                            show_library_view(ui, &mut vctx, &mut tab, &self.local_playlists, &self.remote_playlists, &self.liked_tracks, &self.downloaded_tracks, &self.local_tracks, &self.recent_history);
                            if let Route::Library { tab: ref mut cur_tab } = self.history[self.hist_idx] {
                                *cur_tab = tab;
                            }
                        }
                        Route::Playlist { id, .. } => {
                            let is_pinned = self.pinned.iter().any(|p| p.id == id);
                            show_playlist_view(ui, &mut vctx, self.playlist_data.as_ref(), self.playlist_loading, &mut self.playlist_reorder, is_pinned);
                        }
                        Route::Artist { .. } => show_artist_view(ui, &mut vctx, self.artist_data.as_ref(), self.artist_loading),
                        Route::Stats => show_stats_view(ui, &mut vctx, self.stats_data.as_ref(), self.stats_loading),
                        Route::Radio => show_radio_view(ui, &mut vctx, &self.custom_radio, &mut self.radio_name, &mut self.radio_genre, &mut self.radio_url),
                        Route::Galaxy => {
                            let mut pool = self.recent_history.clone();
                            pool.extend(self.liked_tracks.iter().cloned());
                            show_galaxy_view(ui, &mut vctx, &pool);
                        }
                        Route::Downloads => show_downloads_view(ui, &mut vctx, &self.downloads),
                        Route::Settings { mut tab } => {
                            show_settings_view(
                                ui,
                                &mut vctx,
                                &mut tab,
                                &mut self.settings,
                                &self.account,
                                &self.devices,
                                self.binaries.as_ref(),
                                self.cache_stats.as_ref(),
                                &mut self.cookie_input,
                            );
                            if let Route::Settings { tab: ref mut cur_tab } = self.history[self.hist_idx] {
                                *cur_tab = tab;
                            }
                        }
                    }
                    collected_actions = vctx.actions;
                });
            });

        self.handle_actions(collected_actions, now);

        // Kinetic Stage Fullscreen Overlay
        if self.kinetic_open {
            let spectrum = if self.settings.audio.visualizer_enabled {
                self.backend.audio.spectrum_bars()
            } else {
                Vec::new()
            };
            let mut tp = false;
            let mut pr = false;
            let mut nx = false;
            let mut cl = false;
            show_kinetic_stage(
                ctx,
                &self.snap,
                self.lyrics.as_ref(),
                &spectrum,
                &mut self.kinetic_style,
                pal,
                &mut tp,
                &mut pr,
                &mut nx,
                &mut cl,
            );
            if tp { self.backend.audio.toggle_play_pause(); }
            if pr { self.play_prev(); }
            if nx { self.advance_next(false); }
            if cl { self.kinetic_open = false; }
        }

        // Create Playlist Modal
        if self.create_pl_open {
            let mut open = true;
            egui::Window::new("Create Local Playlist")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_pl_title).hint_text("Playlist title").desired_width(280.0));
                    ui.add(egui::TextEdit::singleline(&mut self.new_pl_desc).hint_text("Description (optional)").desired_width(280.0));
                    ui.add_space(6.0);
                    if pill_button(ui, "Create", true, pal).clicked() && !self.new_pl_title.trim().is_empty() {
                        let id = format!("local_{}", uuid::Uuid::new_v4().simple());
                        let desc = if self.new_pl_desc.trim().is_empty() { None } else { Some(self.new_pl_desc.trim()) };
                        if self.backend.db.create_local_playlist(&id, self.new_pl_title.trim(), desc).is_ok() {
                            self.toast("Playlist created!", now);
                            self.backend.fetch_libraries();
                            self.new_pl_title.clear();
                            self.new_pl_desc.clear();
                            self.create_pl_open = false;
                        }
                    }
                });
            if !open { self.create_pl_open = false; }
        }

        // Add Track to Playlist Modal
        if let Some(track) = self.add_track_modal.clone() {
            let mut open = true;
            egui::Window::new(format!("Add \"{}\" to Playlist", truncate_chars(&track.title, 22)))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .show(ctx, |ui| {
                    if self.local_playlists.is_empty() {
                        ui.label("No local playlists yet. Create one first!");
                    }
                    let pls = self.local_playlists.clone();
                    for pl in pls {
                        if pill_button(ui, &format!("🎵 {} ({} songs)", pl.title, pl.track_count), false, pal).clicked() {
                            let _ = self.backend.db.add_track_to_local_playlist(&pl.id, &track);
                            self.backend.fetch_libraries();
                            self.toast(format!("Added to {}", pl.title), now);
                            self.add_track_modal = None;
                        }
                    }
                });
            if !open { self.add_track_modal = None; }
        }

        // Toast notifications
        self.toasts.retain(|(_, exp)| *exp > now);
        if !self.toasts.is_empty() {
            let screen = ctx.screen_rect();
            egui::Area::new(Id::new("toast_stack"))
                .order(egui::Order::Tooltip)
                .fixed_pos(Pos2::new((screen.center().x - 160.0).max(12.0), (screen.bottom() - 134.0).max(56.0)))
                .show(ctx, |ui| {
                    for (txt, _) in &self.toasts {
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(15, 17, 24, 238))
                            .stroke(Stroke::new(1.0, pal.border_strong))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(txt).size(12.5).color(Color32::WHITE));
                            });
                    }
                });
        }
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../src-tauri/icons/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    })
}

fn main() -> eframe::Result<()> {
    // Enforce single-instance before creating any GPU window!
    let listener = match acquire_single_instance() {
        SingleInstanceGuard::Primary(l) => Some(l),
        SingleInstanceGuard::HandedOff => return Ok(()),
        SingleInstanceGuard::Unavailable => None,
    };

    let backend = NativeBackend::init(listener).expect("Failed to initialize LiquidYTM Rust backend");

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LiquidYTM")
        .with_inner_size([1320.0, 840.0])
        .with_min_inner_size([880.0, 580.0])
        .with_decorations(false);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "LiquidYTM",
        options,
        Box::new(move |cc| Ok(Box::new(LiquidYtmApp::new(cc, backend)))),
    )
}
