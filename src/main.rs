#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

pub mod audio;
pub mod auth;
pub mod backend;
pub mod binaries;
pub mod data;
pub mod db;
pub mod icons;
pub mod innertube;
pub mod integrations;
pub mod local_library;
pub mod logger;
pub mod models;
pub mod overlays;
pub mod scrobbler;
pub mod settings_view;
pub mod theme;
pub mod views;
pub mod widgets;
pub mod ytdlp;

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2,
    ViewportCommand,
};

use crate::backend::{
    acquire_single_instance, apply_win32_window_icon, cleanup_single_instance, find_own_main_hwnd,
    wake_native_hwnd, ArtworkCache, NativeBackend, SingleInstanceGuard, UiEvent,
};
use crate::data::TASTE_VIBES;
use crate::icons::{icon_button, paint_icon, Icon};
use crate::models::{
    AccountInfo, AppSettings, AppUpdateInfo, ArtistDetail, AudioDeviceInfo, BinaryStatus,
    CacheStats, DownloadItem, ExploreResponse, HomeResponse, ListeningStats, LocalPlaylistSummary,
    LyricsData, PinnedItem, PlaybackSnapshot, PlaylistDetail, RadioStation, SavedQueueSnapshot,
    SavedSessionState, SearchResponse, ShelfItem, SponsorSegment, Track, TrackBookmark,
};
use crate::overlays::{
    show_dynamic_island_viewport, show_kinetic_stage, show_lounge_overlay,
    show_lyrics_overlay_viewport, show_mini_player_viewport, show_now_playing_overlay,
    show_player_bar, KineticStyle, NowPlayingTab, PlayerPopover, SleepChoice, SoundTab,
};
use crate::settings_view::show_settings_view;
use crate::theme::{
    apply_egui_style, glass_panel_frame, install_native_fonts, paint_ambient_mesh,
    paint_app_loader, paint_brand_logo, paint_specular_top, palette_from_settings, with_alpha,
};
use crate::views::{
    show_artist_view, show_downloads_view, show_explore_view, show_galaxy_view, show_home_view,
    show_library_view, show_playlist_view, show_radio_view, show_search_view, show_stats_view,
    Route, ViewAction, ViewCtx,
};
use crate::widgets::{paint_artwork, pill_button, truncate_chars};

enum SleepTimer {
    Off,
    EndOfTrack,
    UntilMs(i64),
}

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
    update_info: Option<AppUpdateInfo>,

    history: Vec<Route>,
    hist_idx: usize,
    search_input: String,
    search_suggestions: Vec<String>,
    show_suggestions: bool,
    last_sug_query: String,
    cmd_palette_open: bool,
    cmd_query: String,

    queue: Vec<Track>,
    queue_idx: isize,
    shuffle: bool,
    repeat_mode: String,
    lyrics: Option<LyricsData>,
    translated_lyrics: Vec<String>,
    lyrics_loading: bool,
    lyrics_browse_id: Option<String>,
    bookmarks: Vec<TrackBookmark>,
    saved_queues: Vec<SavedQueueSnapshot>,
    save_q_name: String,
    sponsor_segs: Vec<SponsorSegment>,
    skipped_segs: HashSet<usize>,
    ab_loop: (Option<u64>, Option<u64>),
    sleep_timer: SleepTimer,
    scrobbled_vid: Option<String>,
    preloaded_vids: HashSet<String>,
    waveform_peaks: Option<(String, Vec<f32>)>,
    smart_sync_done: bool,
    last_session_save: f64,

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
    playlist_filter: String,
    playlist_sort: usize,
    artist_data: Option<ArtistDetail>,
    artist_loading: bool,
    stats_data: Option<ListeningStats>,
    stats_loading: bool,

    local_playlists: Vec<LocalPlaylistSummary>,
    remote_playlists: Vec<ShelfItem>,
    liked_tracks: Vec<Track>,
    downloaded_tracks: Vec<Track>,
    downloaded_vids: HashSet<String>,
    local_tracks: Vec<Track>,
    recent_history: Vec<Track>,
    downloads: Vec<DownloadItem>,
    pinned: Vec<PinnedItem>,
    custom_radio: Vec<RadioStation>,

    now_playing_open: bool,
    np_tab: NowPlayingTab,
    player_popover: PlayerPopover,
    sound_tab: SoundTab,
    island_open: bool,
    island_expanded: bool,
    main_hidden_for_island: bool,
    mini_player_open: bool,
    lyrics_overlay_open: bool,
    lounge_open: bool,
    kinetic_open: bool,
    kinetic_style: KineticStyle,
    galaxy_enabled: bool,
    is_fullscreen: bool,
    is_maximized: bool,
    force_quit: bool,

    taste_idx: isize,
    taste_busy: bool,
    vibe_open: bool,
    vibe_id: String,
    discovery_pct: u32,

    create_pl_open: bool,
    new_pl_title: String,
    new_pl_desc: String,
    add_track_modal: Option<Track>,
    radio_name: String,
    radio_genre: String,
    radio_url: String,
    cookie_input: String,
    autoeq_query: String,
    preset_code_input: String,
    blocked_artist_input: String,
    blocked_kw_input: String,
    toasts: Vec<(String, f64)>,
}

impl LiquidYtmApp {
    fn new(cc: &eframe::CreationContext<'_>, backend: Arc<NativeBackend>) -> Self {
        install_native_fonts(&cc.egui_ctx);
        backend.bind_egui_ctx(cc.egui_ctx.clone());
        let rx = backend.rx.lock().unwrap().take().expect("rx taken once");
        let settings = backend.settings.read().unwrap().clone();
        let account = backend.auth.account_info();
        let devices = backend.list_audio_devices();
        let pinned = backend.load_pinned();
        let custom_radio = backend.load_custom_radio();
        let saved_queues = backend.list_saved_queues();
        let recent_history = backend.db.get_recent_history(24).unwrap_or_default();
        let liked_tracks = backend.db.get_liked_tracks_local().unwrap_or_default();
        let downloaded_tracks = backend.db.get_downloaded_tracks().unwrap_or_default();
        let downloaded_vids: HashSet<String> = downloaded_tracks
            .iter()
            .filter(|t| t.local_path.as_deref().map(|p| std::path::Path::new(p).is_file()).unwrap_or(false))
            .map(|t| t.video_id.clone())
            .collect();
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

        let pal = palette_from_settings(&settings.glass, None);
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
            update_info: None,
            history: vec![Route::Home],
            hist_idx: 0,
            search_input: String::new(),
            search_suggestions: Vec::new(),
            show_suggestions: false,
            last_sug_query: String::new(),
            cmd_palette_open: false,
            cmd_query: String::new(),
            queue,
            queue_idx,
            shuffle,
            repeat_mode,
            lyrics: None,
            translated_lyrics: Vec::new(),
            lyrics_loading: false,
            lyrics_browse_id: None,
            bookmarks: Vec::new(),
            saved_queues,
            save_q_name: String::new(),
            sponsor_segs: Vec::new(),
            skipped_segs: HashSet::new(),
            ab_loop: (None, None),
            sleep_timer: SleepTimer::Off,
            scrobbled_vid: None,
            preloaded_vids: HashSet::new(),
            waveform_peaks: None,
            smart_sync_done: false,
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
            playlist_filter: String::new(),
            playlist_sort: 0,
            artist_data: None,
            artist_loading: false,
            stats_data: None,
            stats_loading: false,
            local_playlists,
            remote_playlists: Vec::new(),
            liked_tracks,
            downloaded_tracks,
            downloaded_vids,
            local_tracks,
            recent_history,
            downloads,
            pinned,
            custom_radio,
            now_playing_open: false,
            np_tab: NowPlayingTab::UpNext,
            player_popover: PlayerPopover::None,
            sound_tab: SoundTab::Speed,
            island_open: false,
            island_expanded: false,
            main_hidden_for_island: false,
            mini_player_open: false,
            lyrics_overlay_open: false,
            lounge_open: false,
            kinetic_open: false,
            kinetic_style: KineticStyle::Silk,
            galaxy_enabled: false,
            is_fullscreen: false,
            is_maximized: false,
            force_quit: false,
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
            autoeq_query: String::new(),
            preset_code_input: String::new(),
            blocked_artist_input: String::new(),
            blocked_kw_input: String::new(),
            toasts: Vec::new(),
        }
    }

    fn route(&self) -> &Route {
        &self.history[self.hist_idx]
    }

    fn quit_app(&mut self, ctx: &egui::Context) {
        self.force_quit = true;
        self.island_open = false;
        self.mini_player_open = false;
        self.lyrics_overlay_open = false;
        self.main_hidden_for_island = false;
        if self.settings.restore_session && !self.queue.is_empty() {
            self.backend.save_session(&SavedSessionState {
                queue: self.queue.iter().take(120).cloned().collect(),
                queue_index: self.queue_idx as i32,
                position_ms: self.snap.position_ms,
                shuffle: self.shuffle,
                repeat_mode: self.repeat_mode.clone(),
            });
        }
        self.backend.cancel_all_downloads();
        self.backend.main_hwnd.store(0, std::sync::atomic::Ordering::Relaxed);
        self.backend.shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
        self.backend.audio.stop();
        cleanup_single_instance();
        ctx.send_viewport_cmd(ViewportCommand::Close);
        ctx.request_repaint();
    }

    fn toast(&mut self, msg: impl Into<String>, now: f64) {
        self.toasts.push((msg.into(), now + 3.6));
        if self.toasts.len() > 4 { self.toasts.remove(0); }
    }

    fn navigate(&mut self, next: Route) {
        self.now_playing_open = false;
        self.playlist_reorder = false;
        self.playlist_filter.clear();
        self.playlist_sort = 0;
        self.show_suggestions = false;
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

    fn should_skip(&self, t: &Track) -> bool {
        if self.settings.skip_disliked && t.like_status.as_deref() == Some("DISLIKE") {
            return true;
        }
        let al = t.artist.to_lowercase();
        if self.settings.blocked_artists.iter().any(|b| !b.trim().is_empty() && al.contains(&b.trim().to_lowercase())) {
            return true;
        }
        let tl = t.title.to_lowercase();
        self.settings.blocked_keywords.iter().any(|k| !k.trim().is_empty() && tl.contains(&k.trim().to_lowercase()))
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
        self.translated_lyrics.clear();
        self.sponsor_segs.clear();
        self.skipped_segs.clear();
        self.scrobbled_vid = None;
        self.preloaded_vids.clear();
        self.waveform_peaks = None;
        self.lyrics_loading = true;
        self.bookmarks = self.backend.db.list_bookmarks(&track.video_id).unwrap_or_default();
        self.backend.play_track(track.clone(), 0, false);
        if !track.video_id.starts_with("live_") {
            self.backend.fetch_waveform(track.clone());
        }
        if !track.video_id.starts_with("localfile_") && !track.video_id.starts_with("live_") {
            self.backend.fetch_watch_playlist(track.video_id.clone(), false);
            self.backend.fetch_lyrics(track, None);
        } else {
            self.lyrics_loading = false;
        }
        self.recent_history = self.backend.db.get_recent_history(24).unwrap_or_default();
    }

    fn advance_next(&mut self, auto_ended: bool, now: f64) {
        if auto_ended && matches!(self.sleep_timer, SleepTimer::EndOfTrack) {
            self.sleep_timer = SleepTimer::Off;
            self.toast("Sleep timer finished at end of track", now);
            return;
        }
        if self.queue.is_empty() { return; }
        if auto_ended && self.repeat_mode == "one" && self.queue_idx >= 0 {
            if let Some(tr) = self.queue.get(self.queue_idx as usize).cloned() {
                self.backend.play_track(tr, 0, false);
                return;
            }
        }
        let mut candidate = self.queue_idx;
        for _ in 0..self.queue.len() {
            if self.shuffle && self.queue.len() > 1 {
                let seed = chrono::Utc::now().timestamp_millis().unsigned_abs() as usize;
                let mut r = seed % self.queue.len();
                if r as isize == candidate { r = (r + 1) % self.queue.len(); }
                candidate = r as isize;
            } else {
                candidate += 1;
                if candidate >= self.queue.len() as isize {
                    if self.repeat_mode == "all" { candidate = 0; } else { return; }
                }
            }
            if let Some(tr) = self.queue.get(candidate as usize) {
                if !self.should_skip(tr) {
                    let tr_c = tr.clone();
                    self.queue_idx = candidate;
                    self.ab_loop = (None, None);
                    self.lyrics = None;
                    self.translated_lyrics.clear();
                    self.sponsor_segs.clear();
                    self.skipped_segs.clear();
                    self.scrobbled_vid = None;
                    self.preloaded_vids.clear();
                    self.waveform_peaks = None;
                    self.lyrics_loading = true;
                    self.bookmarks = self.backend.db.list_bookmarks(&tr_c.video_id).unwrap_or_default();
                    self.backend.play_track(tr_c.clone(), 0, self.settings.audio.crossfade_secs > 0.0 && auto_ended);
                    if !tr_c.video_id.starts_with("live_") {
                        self.backend.fetch_waveform(tr_c.clone());
                    }
                    self.backend.fetch_lyrics(tr_c, self.lyrics_browse_id.clone());
                    return;
                }
            }
        }
    }

    fn play_prev(&mut self) {
        if self.snap.position_ms > 4000 {
            self.backend.audio.seek(0);
            return;
        }
        if self.queue.is_empty() { return; }
        let prev = if self.queue_idx > 0 { self.queue_idx - 1 } else { 0 };
        if let Some(tr) = self.queue.get(prev as usize).cloned() {
            self.queue_idx = prev;
            self.preloaded_vids.clear();
            self.waveform_peaks = None;
            self.backend.play_track(tr.clone(), 0, false);
            if !tr.video_id.starts_with("live_") {
                self.backend.fetch_waveform(tr.clone());
            }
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
                UiEvent::SearchLoaded(res) => {
                    self.search_loading = false;
                    if let Ok(d) = res { self.search_data = Some(d); }
                }
                UiEvent::SuggestionsLoaded(list) => {
                    self.search_suggestions = list;
                    self.show_suggestions = !self.search_suggestions.is_empty() && !self.search_input.trim().is_empty();
                }
                UiEvent::PlaylistLoaded(res) => {
                    self.playlist_loading = false;
                    if let Ok(d) = res {
                        if self.settings.downloads.smart_downloads
                            && self.settings.downloads.smart_playlist_ids.iter().any(|x| x == &d.id)
                            && !d.tracks.is_empty()
                        {
                            self.backend.enqueue_playlist_downloads(d.title.clone(), d.tracks.clone());
                        }
                        self.playlist_data = Some(d);
                    }
                }
                UiEvent::ArtistLoaded(res) => {
                    self.artist_loading = false;
                    if let Ok(d) = res { self.artist_data = Some(d); }
                }
                UiEvent::LibrariesLoaded { local, remote } => {
                    self.local_playlists = local;
                    self.remote_playlists = remote;
                    if !self.smart_sync_done && self.settings.downloads.smart_downloads {
                        self.smart_sync_done = true;
                        self.backend.sync_smart_playlists();
                    }
                }
                UiEvent::DownloadsLoaded(v) => {
                    for d in &v {
                        if d.status == "completed"
                            && d.file_path.as_deref().map(|p| std::path::Path::new(p).is_file()).unwrap_or(false)
                        {
                            self.downloaded_vids.insert(d.video_id.clone());
                        }
                    }
                    self.downloads = v;
                    self.downloaded_tracks = self.backend.db.get_downloaded_tracks().unwrap_or_default();
                }
                UiEvent::DownloadProgress { id, progress, speed, eta } => {
                    if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                        item.status = "downloading".to_string();
                        item.progress = progress;
                        item.speed = speed;
                        item.eta = eta;
                    }
                }
                UiEvent::LocalTracksLoaded(v) => self.local_tracks = v,
                UiEvent::StatsLoaded(res) => {
                    self.stats_loading = false;
                    if let Ok(s) = res { self.stats_data = Some(s); }
                }
                UiEvent::WaveformLoaded { video_id, peaks } => {
                    if self.snap.current_track.as_ref().map(|t| t.video_id.as_str()) == Some(video_id.as_str()) {
                        self.waveform_peaks = Some((video_id, peaks));
                    }
                }
                UiEvent::LyricsLoaded { video_id, result } => {
                    if self.snap.current_track.as_ref().map(|t| t.video_id.as_str()) == Some(video_id.as_str()) {
                        self.lyrics_loading = false;
                        self.lyrics = result.ok();
                    }
                }
                UiEvent::TranslatedLyrics(lines) => {
                    self.translated_lyrics = lines;
                    self.toast("Lyrics translated", now);
                }
                UiEvent::SponsorSegmentsLoaded { video_id, segments } => {
                    if self.snap.current_track.as_ref().map(|t| t.video_id.as_str()) == Some(video_id.as_str()) {
                        self.sponsor_segs = segments;
                        self.skipped_segs.clear();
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
                UiEvent::UpdateChecked(res) => match res {
                    Ok(info) => self.update_info = Some(info),
                    Err(e) => self.toast(format!("Update check failed: {e}"), now),
                },
                UiEvent::ArtworkLoaded { url, rounded, circle, palette } => {
                    self.art.insert(ctx, url, rounded, circle, palette);
                }
                UiEvent::ArtworkFailed(url) => {
                    self.art.mark_failed(url);
                }
                UiEvent::WallpaperLoaded(ci) => {
                    self.art.wallpaper_tex = Some(ctx.load_texture("custom_wallpaper", ci, egui::TextureOptions::LINEAR));
                }
                UiEvent::TrackEnded => self.advance_next(true, now),
                UiEvent::WakeMainWindow => {
                    self.main_hidden_for_island = false;
                    self.island_open = false;
                    wake_native_hwnd(self.backend.main_hwnd.load(std::sync::atomic::Ordering::Relaxed));
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }
    }

    fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<ViewAction>, now: f64) {
        for act in actions {
            match act {
                ViewAction::Navigate(r) => self.navigate(r),
                ViewAction::Toast(m) => self.toast(m, now),
                ViewAction::PlayTrack(tr, list) => self.play_track(tr, list),
                ViewAction::PlayNext(tr) => {
                    let pos = (self.queue_idx.max(0) as usize + 1).min(self.queue.len());
                    self.queue.insert(pos, tr.clone());
                    self.toast(format!("Playing next: {}", tr.title), now);
                }
                ViewAction::AddToQueue(tr) => {
                    self.queue.push(tr.clone());
                    self.toast(format!("Added to queue: {}", tr.title), now);
                }
                ViewAction::StartRadio(tr) => {
                    self.toast(format!("Starting radio for \"{}\"...", tr.title), now);
                    self.backend.fetch_watch_playlist(tr.video_id, true);
                }
                ViewAction::LikeTrack(tr) => {
                    let next = if tr.like_status.as_deref() == Some("LIKE") { "INDIFFERENT" } else { "LIKE" };
                    self.backend.rate_track(tr, next.to_string());
                }
                ViewAction::DownloadTrack(tr) => self.backend.enqueue_download(tr),
                ViewAction::DownloadPlaylist(title, tracks) => {
                    self.backend.enqueue_playlist_downloads(title, tracks);
                }
                ViewAction::ToggleAutoDownloadPlaylist(id, title, tracks) => {
                    if let Some(pos) = self.settings.downloads.smart_playlist_ids.iter().position(|x| x == &id) {
                        self.settings.downloads.smart_playlist_ids.remove(pos);
                        self.backend.save_settings(self.settings.clone());
                        self.toast(format!("Auto-Download OFF for \"{title}\""), now);
                    } else {
                        self.settings.downloads.smart_playlist_ids.push(id);
                        self.settings.downloads.smart_downloads = true;
                        self.backend.save_settings(self.settings.clone());
                        self.toast(format!("Auto-Download ON for \"{title}\" — downloading songs..."), now);
                        self.backend.enqueue_playlist_downloads(title, tracks);
                    }
                }
                ViewAction::SyncSmartDownloads => {
                    self.smart_sync_done = true;
                    self.backend.sync_smart_playlists();
                    self.toast("Syncing auto-download playlists...", now);
                }
                ViewAction::CancelDownload(id) => self.backend.cancel_download(id),
                ViewAction::CancelAllDownloads => self.backend.cancel_all_downloads(),
                ViewAction::RemoveDownloadEntry(id) => self.backend.remove_download_entry(id),
                ViewAction::OpenAddToPlaylist(tr) => self.add_track_modal = Some(tr),
                ViewAction::CopyTrackLink(tr) => {
                    ctx.copy_text(format!("https://music.youtube.com/watch?v={}", tr.video_id));
                    self.toast("Copied YouTube Music link", now);
                }
                ViewAction::RefreshHome(mood) => {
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
                ViewAction::SubscribeArtist(cid, sub) => self.backend.subscribe_artist(cid, sub),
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
                        if pl.id == id { pl.tracks = tracks; }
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
                ViewAction::ExportPlaylist(pl) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&format!("{}.m3u8", pl.title))
                        .add_filter("M3U8 Playlist", &["m3u8"])
                        .add_filter("JSON Playlist", &["json"])
                        .save_file()
                    {
                        let fmt = if path.extension().and_then(|e| e.to_str()) == Some("json") { "json" } else { "m3u8" };
                        match local_library::export_playlist_to_file(&pl, fmt, &path) {
                            Ok(saved) => self.toast(format!("Exported to {saved}"), now),
                            Err(e) => self.toast(format!("Export failed: {e}"), now),
                        }
                    }
                }
                ViewAction::ImportPlaylistFile => {
                    if let Some(path) = rfd::FileDialog::new().add_filter("Playlists", &["m3u8", "m3u", "json"]).pick_file() {
                        match local_library::import_playlist_from_file(&self.backend.db, &path) {
                            Ok((id, cnt)) => {
                                self.backend.fetch_libraries();
                                self.toast(format!("Imported {cnt} tracks"), now);
                                self.navigate(Route::Playlist { id, is_local: true, smart_kind: None });
                            }
                            Err(e) => self.toast(format!("Import failed: {e}"), now),
                        }
                    }
                }
                ViewAction::OpenCreatePlaylist => self.create_pl_open = true,
                ViewAction::SettingsChanged => self.backend.save_settings(self.settings.clone()),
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
                ViewAction::ScanLocalFolders => self.backend.scan_local_folders(self.settings.downloads.local_music_folders.clone()),
                ViewAction::UpdateYtDlp => self.backend.update_ytdlp(),
                ViewAction::CheckUpdates => self.backend.check_updates(),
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
        if self.backend.main_hwnd.load(std::sync::atomic::Ordering::Relaxed) == 0 {
            let h = find_own_main_hwnd();
            if h != 0 {
                self.backend.main_hwnd.store(h, std::sync::atomic::Ordering::Relaxed);
                apply_win32_window_icon(h);
            }
        }
        let now = ctx.input(|i| i.time);
        self.process_events(ctx, now);

        self.snap = self.backend.snapshot();
        let win_focused = ctx.input(|i| i.focused);
        let win_minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        let active_dl_count = self
            .downloads
            .iter()
            .filter(|d| d.status == "downloading" || d.status == "queued")
            .count();
        let active_dl_title = self
            .downloads
            .iter()
            .find(|d| d.status == "downloading")
            .or_else(|| self.downloads.iter().find(|d| d.status == "queued"))
            .map(|d| d.title.clone());

        if self.snap.is_loading || (active_dl_count > 0 && win_focused && !win_minimized) {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        } else if self.snap.is_playing {
            let interval_ms = if win_minimized && !self.island_open && !self.mini_player_open && !self.lyrics_overlay_open {
                500
            } else if win_focused || self.island_open || self.mini_player_open || self.lyrics_overlay_open {
                250
            } else {
                500
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(interval_ms));
        }

        // Instant-Start Next-2 Queue Pre-Warm after 3 seconds of playback
        if self.settings.audio.gapless && self.snap.is_playing && self.snap.position_ms > 3000 {
            let base = self.queue_idx.max(0) as usize;
            let mut upcoming = Vec::new();
            for offset in 1..=2 {
                if let Some(next_tr) = self.queue.get(base + offset) {
                    if !self.preloaded_vids.contains(&next_tr.video_id) {
                        self.preloaded_vids.insert(next_tr.video_id.clone());
                        upcoming.push(next_tr.video_id.clone());
                    }
                }
            }
            if !upcoming.is_empty() {
                self.backend.preload_upcoming(upcoming);
            }
        }

        // SponsorBlock auto-skip
        if self.settings.audio.sponsorblock_enabled && self.snap.is_playing && !self.sponsor_segs.is_empty() {
            let pos_s = self.snap.position_ms as f64 / 1000.0;
            for (i, seg) in self.sponsor_segs.iter().enumerate() {
                if !self.skipped_segs.contains(&i) && pos_s >= seg.start_secs && pos_s < seg.end_secs - 0.5 {
                    self.skipped_segs.insert(i);
                    self.backend.audio.seek((seg.end_secs * 1000.0) as u64);
                    self.toast(format!("SponsorBlock skipped {}", seg.category), now);
                    break;
                }
            }
        }

        // Scrobble at 50% or 4 minutes
        if self.settings.scrobble_enabled && self.snap.is_playing {
            if let Some(tr) = self.snap.current_track.clone() {
                if self.scrobbled_vid.as_deref() != Some(tr.video_id.as_str()) {
                    let dur = self.snap.duration_ms.max(tr.duration_secs * 1000);
                    let thresh = (dur / 2).clamp(30_000, 240_000);
                    if dur > 20_000 && self.snap.position_ms >= thresh {
                        self.scrobbled_vid = Some(tr.video_id.clone());
                        let b = Arc::clone(&self.backend);
                        let cfg = self.settings.clone();
                        self.backend.rt.spawn(async move {
                            b.scrobbler.submit_scrobble(&cfg, &tr).await;
                        });
                    }
                }
            }
        }

        // If quit was requested (e.g. closing Dynamic Island or Ctrl+Q), exit cleanly without getting stuck minimized!
        if self.force_quit {
            std::process::exit(0);
        }

        // Close button -> minimize cleanly to Taskbar + open Dynamic Island; closing Dynamic Island quits the app!
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.settings.mini_player_on_close && !self.force_quit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.island_open = true;
                self.main_hidden_for_island = true;
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            } else {
                self.quit_app(ctx);
                return;
            }
        }
        // If user clicks the Taskbar icon directly while tucked in Dynamic Island, restore smoothly!
        if self.main_hidden_for_island && ctx.input(|i| i.viewport().minimized == Some(false) && i.viewport().focused == Some(true)) {
            self.main_hidden_for_island = false;
            self.island_open = false;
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
        if let SleepTimer::UntilMs(ends) = self.sleep_timer {
            if chrono::Utc::now().timestamp_millis() >= ends {
                self.backend.audio.pause();
                self.sleep_timer = SleepTimer::Off;
                self.toast("Sleep timer finished — playback paused", now);
            }
        }

        // Periodic session persistence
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

        // Keyboard Shortcuts (Ctrl+Q Quit, Ctrl+K Command Palette, F11 True Fullscreen, Space, Left/Right, M, Esc)
        let typing = ctx.wants_keyboard_input();
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Q)) {
            self.quit_app(ctx);
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            self.cmd_palette_open = !self.cmd_palette_open;
            self.cmd_query.clear();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.is_fullscreen = !self.is_fullscreen;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.cmd_palette_open { self.cmd_palette_open = false; }
            else if self.kinetic_open { self.kinetic_open = false; }
            else if self.lounge_open { self.lounge_open = false; }
            else if self.now_playing_open { self.now_playing_open = false; }
            else if self.player_popover != PlayerPopover::None { self.player_popover = PlayerPopover::None; }
            else if self.show_suggestions { self.show_suggestions = false; }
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

        // Custom wallpaper + adaptive artwork palette
        self.art.ensure_wallpaper(&self.settings.glass.wallpaper_path, self.backend.rt.handle(), &self.backend.tx, ctx);
        let cur_art_url = self.snap.current_track.as_ref().map(|t| t.thumbnail.clone()).unwrap_or_default();
        let cur_art_round = self.art.get_or_request(&cur_art_url, false, self.backend.rt.handle(), &self.backend.tx, ctx);
        let cur_art_circle = self.art.get_or_request(&cur_art_url, true, self.backend.rt.handle(), &self.backend.tx, ctx);
        let adaptive_pal = self.art.palette_for(&cur_art_url);

        let pal = palette_from_settings(&self.settings.glass, adaptive_pal);
        apply_egui_style(ctx, pal, self.settings.glass.ui_scale);

        // Paint Full-Window Ambient Liquid Glass Mesh & Custom Wallpaper behind all floating panels!
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.screen_rect();
        paint_ambient_mesh(
            &bg_painter,
            screen,
            pal,
            now as f32,
            self.settings.glass.mesh_speed,
            self.settings.glass.liquid_glass_enabled,
            self.settings.glass.eco_mode,
        );
        if let Some(wp) = &self.art.wallpaper_tex {
            bg_painter.image(wp.id(), screen, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            bg_painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(6, 7, 12, (self.settings.glass.wallpaper_dim.clamp(0.1, 0.92) * 255.0) as u8));
        }

        // 3 Native OS Floating Viewports (Dynamic Island, Mini-Player, Floating Lyrics)
        if self.island_open {
            let io = show_dynamic_island_viewport(
                ctx,
                &self.snap,
                cur_art_circle,
                cur_art_round,
                self.shuffle,
                &self.repeat_mode,
                &self.settings.glass.loader_style,
                self.settings.glass.mini_window_opacity,
                self.main_hidden_for_island,
                &mut self.island_expanded,
                pal,
            );
            if io.toggle_play { self.backend.audio.toggle_play_pause(); }
            if io.prev { self.play_prev(); }
            if io.next { self.advance_next(false, now); }
            if let Some(ms) = io.seek_ms { self.backend.audio.seek(ms); }
            if let Some(v) = io.volume { self.backend.audio.set_volume(v); }
            if io.toggle_mute { self.backend.audio.set_muted(!self.snap.muted); }
            if io.toggle_shuffle { self.shuffle = !self.shuffle; }
            if io.cycle_repeat {
                self.repeat_mode = match self.repeat_mode.as_str() {
                    "off" => "all".to_string(),
                    "all" => "one".to_string(),
                    _ => "off".to_string(),
                };
            }
            if io.play_taste {
                self.taste_idx = (self.taste_idx + 1) % TASTE_VIBES.len() as isize;
                let (id, lbl, q) = TASTE_VIBES[self.taste_idx as usize];
                self.taste_busy = true;
                self.backend.build_taste_queue(id.to_string(), lbl.to_string(), q.to_string(), self.discovery_pct);
            }
            if io.restore_main {
                self.island_open = false;
                self.main_hidden_for_island = false;
                wake_native_hwnd(self.backend.main_hwnd.load(std::sync::atomic::Ordering::Relaxed));
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            if io.close_self {
                if self.main_hidden_for_island {
                    // User closed Main -> Dynamic Island -> closed Dynamic Island: QUIT APP CLEANLY!
                    self.quit_app(ctx);
                    return;
                } else {
                    self.island_open = false;
                }
            }
        }
        if self.mini_player_open {
            let mo = show_mini_player_viewport(
                ctx,
                &self.snap,
                cur_art_round,
                self.shuffle,
                &self.repeat_mode,
                &self.settings.glass.mini_player_skin,
                self.settings.glass.mini_window_opacity,
                &self.settings.glass.progress_bar_style,
                &self.settings.glass.progress_thumb_shape,
                self.settings.glass.progress_thumb_always,
                self.settings.glass.eco_mode,
                pal,
            );
            if mo.toggle_play { self.backend.audio.toggle_play_pause(); }
            if mo.prev { self.play_prev(); }
            if mo.next { self.advance_next(false, now); }
            if let Some(ms) = mo.seek_ms { self.backend.audio.seek(ms); }
            if let Some(v) = mo.volume { self.backend.audio.set_volume(v); }
            if mo.toggle_mute { self.backend.audio.set_muted(!self.snap.muted); }
            if mo.toggle_shuffle { self.shuffle = !self.shuffle; }
            if mo.cycle_repeat {
                self.repeat_mode = match self.repeat_mode.as_str() {
                    "off" => "all".to_string(),
                    "all" => "one".to_string(),
                    _ => "off".to_string(),
                };
            }
            if mo.like_current {
                if let Some(tr) = self.snap.current_track.clone() {
                    let next = if tr.like_status.as_deref() == Some("LIKE") { "INDIFFERENT" } else { "LIKE" };
                    self.backend.rate_track(tr, next.to_string());
                }
            }
            if mo.restore_main {
                self.mini_player_open = false;
                self.main_hidden_for_island = false;
                wake_native_hwnd(self.backend.main_hwnd.load(std::sync::atomic::Ordering::Relaxed));
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            if mo.close_self {
                // Closing Mini-Player NEVER exits the main app!
                self.mini_player_open = false;
            }
        }
        if self.lyrics_overlay_open {
            if show_lyrics_overlay_viewport(ctx, &self.snap, self.lyrics.as_ref(), pal) {
                self.lyrics_overlay_open = false;
            }
        }

        // Skip rendering the main UI while minimized/hidden (keeps background CPU near 0%!)
        if self.main_hidden_for_island || win_minimized {
            if self.island_open || self.mini_player_open || self.lyrics_overlay_open {
                let dt_ms = if self.island_expanded { 40 } else { 250 };
                ctx.request_repaint_after(std::time::Duration::from_millis(dt_ms));
            }
            return;
        }

        // Smooth 8-direction edge & corner resize handles for our frameless window!
        if !self.is_maximized && !self.is_fullscreen {
            handle_frameless_resize(ctx);
        }

        // Custom Frameless Liquid Glass Title Bar
        let hov_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
        let mut search_bar_rect = Rect::NOTHING;
        egui::TopBottomPanel::top("titlebar")
            .exact_height(50.0)
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(egui::Margin::symmetric(14, 8)))
            .show(ctx, |ui| {
                let tb_rect = ui.max_rect();
                let drag = ui.interact(tb_rect, Id::new("tb_drag"), Sense::drag());
                if drag.dragged() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                if drag.double_clicked() {
                    self.is_maximized = !self.is_maximized;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                }

                ui.horizontal_centered(|ui| {
                    let (logo_r, logo_resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    paint_brand_logo(ui.painter(), logo_r, pal.accent);
                    if logo_resp.clicked() { self.navigate(Route::Home); }
                    if logo_resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    ui.label(RichText::new("LiquidYTM").size(15.0).strong());
                    ui.add_space(10.0);

                    if icon_button(ui, Icon::ArrowLeft, 28.0, false, pal.accent, pal.text_muted, hov_bg, "Back").clicked() && self.hist_idx > 0 {
                        self.hist_idx -= 1;
                    }
                    if icon_button(ui, Icon::ArrowRight, 28.0, false, pal.accent, pal.text_muted, hov_bg, "Forward").clicked() && self.hist_idx + 1 < self.history.len() {
                        self.hist_idx += 1;
                    }
                    if icon_button(ui, Icon::SidebarToggle, 28.0, self.settings.glass.zen_mode, pal.accent, pal.text_muted, hov_bg, "Zen Mode (hide sidebar)").clicked() {
                        self.settings.glass.zen_mode = !self.settings.glass.zen_mode;
                        self.backend.save_settings(self.settings.clone());
                    }

                    ui.add_space(18.0);
                    // Sleek Pill Search Box with vector magnifying glass + Ctrl+K badge
                    let right_reserve = if active_dl_count > 0 { 470.0 } else { 290.0 };
                    let sw = (ui.available_width() - right_reserve).clamp(160.0, 400.0);
                    let sr_resp = egui::Frame::NONE
                        .fill(pal.panel_glass)
                        .stroke(Stroke::new(1.0_f32, pal.border_strong))
                        .corner_radius(CornerRadius::same(17))
                        .inner_margin(egui::Margin::symmetric(12, 4))
                        .show(ui, |ui| {
                            ui.set_width(sw);
                            ui.horizontal_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                paint_icon(ui.painter(), ir, Icon::Search, pal.text_muted);
                                let se = ui.add(
                                    egui::TextEdit::singleline(&mut self.search_input)
                                        .frame(false)
                                        .hint_text("Search songs, albums, artists...")
                                        .desired_width((sw - 96.0).max(80.0)),
                                );
                                if se.changed() && self.search_input.trim().len() >= 2 && self.search_input != self.last_sug_query {
                                    self.last_sug_query = self.search_input.clone();
                                    self.backend.fetch_suggestions(self.search_input.trim().to_string());
                                }
                                if se.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.search_input.trim().is_empty() {
                                    let q = self.search_input.trim().to_string();
                                    self.show_suggestions = false;
                                    self.navigate(Route::Search { query: q, filter: "all".to_string() });
                                }
                                if !self.search_input.is_empty() && icon_button(ui, Icon::Close, 20.0, false, pal.accent, pal.text_muted, hov_bg, "Clear").clicked() {
                                    self.search_input.clear();
                                    self.show_suggestions = false;
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(egui::Button::new(RichText::new("Ctrl+K").size(10.5).color(pal.text_muted)).fill(with_alpha(Color32::WHITE, 14)).stroke(Stroke::NONE).corner_radius(CornerRadius::same(5))).clicked() {
                                        self.cmd_palette_open = true;
                                        self.cmd_query.clear();
                                    }
                                });
                            });
                        });
                    search_bar_rect = sr_resp.response.rect;

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if icon_button(ui, Icon::Close, 28.0, false, Color32::from_rgb(244, 63, 94), pal.text_muted, Color32::from_rgba_unmultiplied(225, 29, 72, 180), "Close").clicked() {
                            if self.settings.mini_player_on_close {
                                self.island_open = true;
                                self.main_hidden_for_island = true;
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            } else {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        }
                        if icon_button(ui, if self.is_maximized { Icon::Restore } else { Icon::Maximize }, 28.0, false, pal.accent, pal.text_muted, hov_bg, "Maximize").clicked() {
                            self.is_maximized = !self.is_maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                        }
                        if icon_button(ui, Icon::Minimize, 28.0, false, pal.accent, pal.text_muted, hov_bg, "Minimize").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        ui.add_space(6.0);
                        if icon_button(ui, Icon::MiniPlayer, 28.0, self.mini_player_open, pal.accent, pal.text_muted, hov_bg, "Floating Mini-Player").clicked() {
                            self.mini_player_open = !self.mini_player_open;
                        }
                        let acc_lbl = if self.account.logged_in {
                            self.account.name.clone().unwrap_or_else(|| "Signed in".to_string())
                        } else {
                            "Sign in".to_string()
                        };
                        if pill_button(ui, Some(Icon::User), &truncate_chars(&acc_lbl, 14), false, pal).clicked() {
                            self.navigate(Route::Settings { tab: 4 });
                        }
                        if active_dl_count > 0 {
                            ui.add_space(4.0);
                            let dl_lbl = if active_dl_count == 1 {
                                format!("Downloading {}", truncate_chars(active_dl_title.as_deref().unwrap_or("song"), 14))
                            } else {
                                format!("Downloading ({active_dl_count})")
                            };
                            egui::Frame::NONE
                                .fill(pal.accent_soft)
                                .stroke(Stroke::new(1.0_f32, with_alpha(pal.accent, 150)))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        if icon_button(ui, Icon::Close, 18.0, false, Color32::from_rgb(248, 113, 113), pal.accent, Color32::from_rgba_unmultiplied(244, 63, 94, 70), "Cancel all active downloads").clicked() {
                                            self.backend.cancel_all_downloads();
                                        }
                                        let lbl_resp = ui.add(
                                            egui::Label::new(RichText::new(&dl_lbl).size(11.5).strong().color(pal.accent))
                                                .sense(Sense::click()),
                                        );
                                        if lbl_resp.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if lbl_resp.clicked() {
                                            self.navigate(Route::Downloads);
                                        }
                                        paint_app_loader(ui, 12.0, &self.settings.glass.loader_style, pal.accent);
                                    });
                                });
                        }
                    });
                });
            });

        // Live Search Suggestions Dropdown (with click-outside-to-close)
        if self.show_suggestions && !self.search_suggestions.is_empty() && search_bar_rect != Rect::NOTHING {
            let sug_area = egui::Area::new(Id::new("search_sug_dd"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(search_bar_rect.left(), search_bar_rect.bottom() + 6.0))
                .show(ctx, |ui| {
                    glass_panel_frame(pal, 12)
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0_f32, pal.border_strong))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(search_bar_rect.width());
                            let sugs = self.search_suggestions.clone();
                            for s in sugs.into_iter().take(7) {
                                if ui.add(egui::Button::new(RichText::new(&s).size(13.0)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(search_bar_rect.width() - 12.0, 30.0))).clicked() {
                                    self.search_input = s.clone();
                                    self.show_suggestions = false;
                                    self.navigate(Route::Search { query: s, filter: "all".to_string() });
                                }
                            }
                        });
                });
            if ctx.input(|i| i.pointer.any_pressed()) {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !sug_area.response.rect.contains(pos) && !search_bar_rect.contains(pos) {
                        self.show_suggestions = false;
                    }
                }
            }
        }

        // Bottom Liquid Glass Player Dock
        let active_waveform = self.waveform_peaks.as_ref().and_then(|(vid, peaks)| {
            if self.snap.current_track.as_ref().map(|t| t.video_id.as_str()) == Some(vid.as_str()) {
                Some(peaks.as_slice())
            } else {
                None
            }
        });
        let pb = show_player_bar(
            ctx,
            &self.snap,
            &mut self.settings,
            cur_art_round,
            self.shuffle,
            &self.repeat_mode,
            self.now_playing_open,
            self.island_open,
            self.mini_player_open,
            self.lyrics_overlay_open,
            self.lounge_open,
            self.kinetic_open,
            self.galaxy_enabled,
            &mut self.player_popover,
            &mut self.sound_tab,
            self.ab_loop,
            &self.bookmarks,
            &self.sponsor_segs,
            active_waveform,
            !matches!(self.sleep_timer, SleepTimer::Off),
            pal,
        );
        if pb.toggle_play { self.backend.audio.toggle_play_pause(); }
        if pb.prev { self.play_prev(); }
        if pb.next { self.advance_next(false, now); }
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
            if let Some(tr) = self.snap.current_track.clone() { self.backend.enqueue_download(tr); }
        }
        if pb.add_to_playlist {
            if let Some(tr) = self.snap.current_track.clone() { self.add_track_modal = Some(tr); }
        }
        if let Some(aid) = pb.open_artist { self.navigate(Route::Artist { browse_id: aid }); }
        if pb.toggle_now_playing { self.now_playing_open = !self.now_playing_open; }
        if pb.toggle_island { self.island_open = !self.island_open; }
        if pb.toggle_mini_player { self.mini_player_open = !self.mini_player_open; }
        if pb.toggle_lyrics_overlay { self.lyrics_overlay_open = !self.lyrics_overlay_open; }
        if pb.toggle_lounge { self.lounge_open = !self.lounge_open; }
        if pb.toggle_kinetic { self.kinetic_open = !self.kinetic_open; }
        if pb.toggle_galaxy {
            self.galaxy_enabled = !self.galaxy_enabled;
            if self.galaxy_enabled { self.navigate(Route::Galaxy); }
            else if matches!(self.route(), Route::Galaxy) { self.navigate(Route::Home); }
        }
        if pb.open_eq_settings { self.navigate(Route::Settings { tab: 1 }); }
        if pb.settings_changed {
            self.backend.save_settings(self.settings.clone());
            self.backend.audio.set_playback_speed(self.settings.audio.playback_speed, self.settings.audio.preserve_pitch);
            self.backend.audio.set_pitch_semitones(self.settings.audio.pitch_semitones);
        }
        if let Some(sc) = pb.set_sleep_mode {
            match sc {
                SleepChoice::Off => { self.sleep_timer = SleepTimer::Off; self.toast("Sleep timer cancelled", now); }
                SleepChoice::EndOfTrack => { self.sleep_timer = SleepTimer::EndOfTrack; self.toast("Will pause at end of current song", now); }
                SleepChoice::Minutes(m) => {
                    self.sleep_timer = SleepTimer::UntilMs(chrono::Utc::now().timestamp_millis() + (m as i64) * 60_000);
                    self.toast(format!("Sleep timer set for {m} minutes"), now);
                }
            }
        }
        if pb.cycle_ab_loop {
            match self.ab_loop {
                (None, _) => { self.ab_loop = (Some(self.snap.position_ms), None); self.toast("Loop start A set", now); }
                (Some(a), None) => {
                    let b = self.snap.position_ms.max(a + 1000);
                    self.ab_loop = (Some(a), Some(b));
                    self.toast("A-B Loop active", now);
                }
                (Some(_), Some(_)) => { self.ab_loop = (None, None); self.toast("A-B Loop cleared", now); }
            }
        }
        if pb.export_ab_clip {
            if let (Some(tr), (Some(a), Some(b))) = (self.snap.current_track.clone(), self.ab_loop) {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(&format!("{} - {} (Clip).mp3", tr.artist, tr.title))
                    .add_filter("MP3 Audio", &["mp3"])
                    .add_filter("FLAC Lossless", &["flac"])
                    .add_filter("WAV", &["wav"])
                    .save_file()
                {
                    self.backend.export_ab_clip(tr, a, b, path);
                }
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

        // Left Floating Liquid Glass Sidebar (with artwork playlist thumbnails + Rail / Zen Mode!)
        if !self.settings.glass.zen_mode {
            let rail = self.settings.glass.sidebar_mode == "rail";
            egui::SidePanel::left("sidebar_outer")
                .exact_width(if rail { 74.0 } else { 232.0 })
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(egui::Margin { left: 10, right: 6, top: 2, bottom: 4 }))
                .show(ctx, |ui| {
                    let fr = glass_panel_frame(pal, pal.radius as u8)
                        .inner_margin(egui::Margin::symmetric(10, 12))
                        .show(ui, |ui| {
                            let cur = self.route().clone();
                            let nav_item = |ui: &mut egui::Ui, ic: Icon, label: &str, active: bool| -> bool {
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
                                let hov = ui.ctx().animate_bool_with_time(resp.id.with("nh"), resp.hovered(), 0.35);
                                let bg = if active { pal.accent_soft } else if hov > 0.01 { with_alpha(pal.card_hover, (200.0 * hov) as u8) } else { Color32::TRANSPARENT };
                                if bg.a() > 0 { ui.painter().rect_filled(r, CornerRadius::same(9), bg); }
                                if active {
                                    ui.painter().rect_filled(Rect::from_min_size(Pos2::new(r.left() + 2.0, r.top() + 8.0), Vec2::new(3.0, 20.0)), CornerRadius::same(2), pal.accent);
                                }
                                let ic_col = if active { pal.accent } else if resp.hovered() { pal.text } else { pal.text_muted };
                                let ic_x = if rail { r.center().x } else { r.left() + 20.0 };
                                paint_icon(ui.painter(), Rect::from_center_size(Pos2::new(ic_x, r.center().y), Vec2::splat(17.0)), ic, ic_col);
                                if !rail {
                                    ui.painter().text(
                                        Pos2::new(r.left() + 38.0 + hov * 2.0, r.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        label,
                                        FontId::proportional(13.5),
                                        if active { pal.text } else if resp.hovered() { pal.text } else { pal.text_muted },
                                    );
                                }
                                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                resp.clicked()
                            };

                            let hidden_sb = self.settings.glass.hidden_sidebar_items.clone();
                            if nav_item(ui, Icon::Home, "Home", matches!(cur, Route::Home)) { self.navigate(Route::Home); }
                            if !hidden_sb.iter().any(|x| x == "explore") && nav_item(ui, Icon::Compass, "Explore", matches!(cur, Route::Explore)) { self.navigate(Route::Explore); }
                            if !hidden_sb.iter().any(|x| x == "radio") && nav_item(ui, Icon::Radio, "Live Radio", matches!(cur, Route::Radio)) { self.navigate(Route::Radio); }
                            if self.galaxy_enabled && nav_item(ui, Icon::Sparkles, "Music Galaxy", matches!(cur, Route::Galaxy)) { self.navigate(Route::Galaxy); }
                            if nav_item(ui, Icon::Library, "Library", matches!(cur, Route::Library { .. })) { self.navigate(Route::Library { tab: 0 }); }
                            if !hidden_sb.iter().any(|x| x == "stats") && nav_item(ui, Icon::BarChart, "Stats", matches!(cur, Route::Stats)) { self.navigate(Route::Stats); }
                            let dl_sb_lbl = if active_dl_count > 0 {
                                format!("Downloads ({active_dl_count})")
                            } else {
                                "Downloads".to_string()
                            };
                            if !hidden_sb.iter().any(|x| x == "downloads") && nav_item(ui, Icon::Download, &dl_sb_lbl, matches!(cur, Route::Downloads)) { self.navigate(Route::Downloads); }
                            if !rail && active_dl_count > 0 {
                                if let Some(active_dl) = self
                                    .downloads
                                    .iter()
                                    .find(|d| d.status == "downloading")
                                    .or_else(|| self.downloads.iter().find(|d| d.status == "queued"))
                                    .cloned()
                                {
                                    ui.add_space(4.0);
                                    let is_act = active_dl.status == "downloading";
                                    let pct = active_dl.progress.clamp(0.0, 100.0);
                                    let card_resp = egui::Frame::NONE
                                        .fill(with_alpha(pal.accent, 22))
                                        .stroke(Stroke::new(1.0_f32, with_alpha(pal.accent, 95)))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(egui::Margin::symmetric(8, 6))
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(truncate_chars(&active_dl.title, 18))
                                                            .size(11.0)
                                                            .strong()
                                                            .color(pal.text),
                                                    );
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        if icon_button(ui, Icon::Close, 18.0, false, pal.accent, pal.text_muted, hov_bg, "Cancel download").clicked() {
                                                            self.backend.cancel_download(active_dl.id.clone());
                                                        }
                                                    });
                                                });
                                                let meta = if is_act && pct > 0.1 {
                                                    format!("{:.0}%{}", pct, if active_dl.speed.is_empty() { String::new() } else { format!(" • {}", active_dl.speed) })
                                                } else if is_act {
                                                    "Connecting…".to_string()
                                                } else {
                                                    "Queued…".to_string()
                                                };
                                                ui.label(RichText::new(meta).size(10.0).color(pal.accent));
                                                ui.add_space(3.0);
                                                let (br, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
                                                ui.painter().rect_filled(br, CornerRadius::same(2), pal.border_strong);
                                                if is_act && pct > 0.1 {
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_size(br.min, Vec2::new((br.width() * pct / 100.0).max(4.0), 4.0)),
                                                        CornerRadius::same(2),
                                                        pal.accent,
                                                    );
                                                } else if is_act {
                                                    let ph = (ui.input(|i| i.time) as f32 * 0.75).fract();
                                                    let sw = br.width() * 0.35;
                                                    let sx = br.left() + (br.width() + sw) * ph - sw;
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_max(Pos2::new(sx.max(br.left()), br.top()), Pos2::new((sx + sw).min(br.right()), br.bottom())),
                                                        CornerRadius::same(2),
                                                        pal.accent,
                                                    );
                                                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                                                }
                                            });
                                        });
                                    if card_resp.response.interact(Sense::click()).clicked() {
                                        self.navigate(Route::Downloads);
                                    }
                                    ui.add_space(4.0);
                                }
                            }
                            if nav_item(ui, Icon::Settings, "Settings", matches!(cur, Route::Settings { .. })) { self.navigate(Route::Settings { tab: 0 }); }

                            ui.add_space(6.0);
                            ui.painter().hline((ui.min_rect().left() + 6.0)..=(ui.min_rect().right() - 6.0), ui.cursor().top(), Stroke::new(1.0_f32, pal.border));
                            ui.add_space(8.0);
                            if nav_item(ui, Icon::HeartFilled, "Liked Music", matches!(&cur, Route::Playlist { id, .. } if id == "LM")) {
                                self.navigate(Route::Playlist { id: "LM".to_string(), is_local: false, smart_kind: None });
                            }

                            if !rail {
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("PLAYLISTS").size(10.5).color(pal.text_muted));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if icon_button(ui, Icon::Plus, 22.0, false, pal.accent, pal.text_muted, hov_bg, "New Playlist").clicked() {
                                            self.create_pl_open = true;
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                egui::ScrollArea::vertical().id_salt("sb_playlists").show(ui, |ui| {
                                    let locals = self.local_playlists.clone();
                                    for pl in locals {
                                        let tex = pl.thumbnail.as_deref().and_then(|u| self.art.get_or_request(u, false, self.backend.rt.handle(), &self.backend.tx, ctx));
                                        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                                        if resp.hovered() {
                                            ui.painter().rect_filled(r, CornerRadius::same(8), pal.card_hover);
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        paint_artwork(ui.painter(), Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 5.0), Vec2::splat(30.0)), tex, false, pal);
                                        ui.painter().text(Pos2::new(r.left() + 42.0, r.top() + 14.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.title, 18), FontId::proportional(12.5), pal.text);
                                        ui.painter().text(Pos2::new(r.left() + 42.0, r.top() + 29.0), egui::Align2::LEFT_CENTER, format!("Local • {} songs", pl.track_count), FontId::proportional(10.5), pal.text_muted);
                                        if resp.clicked() { self.navigate(Route::Playlist { id: pl.id, is_local: true, smart_kind: None }); }
                                    }
                                    let remotes = self.remote_playlists.clone();
                                    for pl in remotes {
                                        let tex = self.art.get_or_request(&pl.thumbnail, false, self.backend.rt.handle(), &self.backend.tx, ctx);
                                        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                                        if resp.hovered() {
                                            ui.painter().rect_filled(r, CornerRadius::same(8), pal.card_hover);
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        paint_artwork(ui.painter(), Rect::from_min_size(Pos2::new(r.left() + 4.0, r.top() + 5.0), Vec2::splat(30.0)), tex, false, pal);
                                        ui.painter().text(Pos2::new(r.left() + 42.0, r.top() + 14.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.title, 18), FontId::proportional(12.5), pal.text);
                                        ui.painter().text(Pos2::new(r.left() + 42.0, r.top() + 29.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.subtitle, 20), FontId::proportional(10.5), pal.text_muted);
                                        if resp.clicked() { self.navigate(Route::Playlist { id: pl.id, is_local: false, smart_kind: None }); }
                                    }
                                });
                            }
                        });
                    paint_specular_top(ui.painter(), fr.response.rect, pal);
                });
        }

        // Main Floating Liquid Glass Content Viewport
        let mut collected_actions = Vec::new();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(egui::Margin {
                left: if self.settings.glass.zen_mode { 10 } else { 4 },
                right: 10,
                top: 2,
                bottom: 4,
            }))
            .show(ctx, |ui| {
                let fr = glass_panel_frame(pal, pal.radius as u8)
                    .inner_margin(egui::Margin::symmetric(22, 18))
                    .show(ui, |ui| {
                        if self.now_playing_open {
                            let spectrum = if self.settings.audio.visualizer_enabled { self.backend.audio.spectrum_bars() } else { Vec::new() };
                            let mut sel_q = None;
                            let mut rem_q = None;
                            let mut mov_q = None;
                            let mut seek_ms = None;
                            let mut shuf_next = false;
                            let mut dedupe = false;
                            let mut clear_q = false;
                            let mut save_q = None;
                            let mut save_q_as_pl = false;
                            let mut rest_q = None;
                            let mut del_q = None;
                            let mut tr_ly = false;
                            let mut close_np = false;
                            let mut layout_mode = self.settings.glass.now_playing_layout.clone();
                            show_now_playing_overlay(
                                ui,
                                &self.snap,
                                cur_art_round,
                                &spectrum,
                                self.settings.audio.visualizer_enabled,
                                &self.queue,
                                self.queue_idx,
                                self.lyrics.as_ref(),
                                &self.translated_lyrics,
                                self.lyrics_loading,
                                &self.bookmarks,
                                &self.saved_queues,
                                &mut self.save_q_name,
                                &mut self.np_tab,
                                &mut layout_mode,
                                &self.settings.glass.loader_style,
                                pal,
                                &mut sel_q,
                                &mut rem_q,
                                &mut mov_q,
                                &mut seek_ms,
                                &mut shuf_next,
                                &mut dedupe,
                                &mut clear_q,
                                &mut save_q,
                                &mut save_q_as_pl,
                                &mut rest_q,
                                &mut del_q,
                                &mut tr_ly,
                                &mut close_np,
                            );
                            if layout_mode != self.settings.glass.now_playing_layout {
                                self.settings.glass.now_playing_layout = layout_mode;
                                self.backend.save_settings(self.settings.clone());
                            }
                            if let Some(i) = sel_q {
                                if let Some(tr) = self.queue.get(i).cloned() {
                                    self.queue_idx = i as isize;
                                    self.preloaded_vids.clear();
                                    self.waveform_peaks = None;
                                    self.backend.play_track(tr.clone(), 0, false);
                                    if !tr.video_id.starts_with("live_") {
                                        self.backend.fetch_waveform(tr.clone());
                                    }
                                    self.backend.fetch_lyrics(tr, None);
                                }
                            }
                            if let Some(i) = rem_q {
                                if i < self.queue.len() {
                                    self.queue.remove(i);
                                    if (i as isize) < self.queue_idx { self.queue_idx -= 1; }
                                }
                            }
                            if let Some((from, to)) = mov_q {
                                if from < self.queue.len() && to < self.queue.len() && from != to {
                                    let item = self.queue.remove(from);
                                    self.queue.insert(to, item);
                                    let q = self.queue_idx;
                                    if q == from as isize {
                                        self.queue_idx = to as isize;
                                    } else if from < to && q > from as isize && q <= to as isize {
                                        self.queue_idx -= 1;
                                    } else if to < from && q >= to as isize && q < from as isize {
                                        self.queue_idx += 1;
                                    }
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
                            if clear_q { self.queue.clear(); self.queue_idx = -1; }
                            if let Some(name) = save_q {
                                if let Ok(sq) = self.backend.db.save_queue_snapshot(&name, &self.queue, self.queue_idx.max(0) as i32, self.snap.position_ms) {
                                    self.saved_queues.insert(0, sq);
                                    self.toast(format!("Saved queue \"{name}\""), now);
                                }
                            }
                            if save_q_as_pl && !self.queue.is_empty() {
                                let id = format!("local_{}", uuid::Uuid::new_v4().simple());
                                let title = format!("Queue Mix • {}", chrono::Local::now().format("%b %d %H:%M"));
                                match self.backend.db.create_local_playlist(&id, &title, Some("Saved from Up Next queue")) {
                                    Ok(_) => {
                                        for tr in &self.queue {
                                            let _ = self.backend.db.add_track_to_local_playlist(&id, tr);
                                        }
                                        let count = self.queue.len();
                                        self.backend.fetch_libraries();
                                        self.toast(format!("Saved {count} tracks to playlist \"{title}\""), now);
                                    }
                                    Err(e) => self.toast(format!("Failed to save playlist: {e}"), now),
                                }
                            }
                            if let Some(sq) = rest_q {
                                if !sq.queue.is_empty() {
                                    let idx = (sq.queue_index.max(0) as usize).min(sq.queue.len() - 1);
                                    let tr = sq.queue[idx].clone();
                                    self.queue = sq.queue;
                                    self.queue_idx = idx as isize;
                                    self.preloaded_vids.clear();
                                    self.waveform_peaks = None;
                                    self.backend.play_track(tr.clone(), sq.position_ms, false);
                                    if !tr.video_id.starts_with("live_") {
                                        self.backend.fetch_waveform(tr);
                                    }
                                    self.toast(format!("Restored queue \"{}\"", sq.name), now);
                                }
                            }
                            if let Some(id) = del_q {
                                let _ = self.backend.db.delete_saved_queue(&id);
                                self.saved_queues.retain(|s| s.id != id);
                            }
                            if tr_ly {
                                if let Some(ly) = self.lyrics.as_ref() {
                                    let key = self.snap.current_track.as_ref().map(|t| t.video_id.clone()).unwrap_or_else(|| "lyrics".to_string());
                                    let lines: Vec<String> = ly.synced.iter().map(|s| s.text.clone()).collect();
                                    self.backend.translate_lyrics(key, lines, "en".to_string());
                                }
                            }
                            if close_np { self.now_playing_open = false; }
                            return;
                        }

                        let active_route = self.route().clone();
                        let cur_id = self.snap.current_track.as_ref().map(|t| t.video_id.clone());
                        let loader_style = self.settings.glass.loader_style.clone();
                        let auto_scroll = self.settings.glass.auto_scroll_carousels;
                        let eco_mode = self.settings.glass.eco_mode;
                        let vinyl_sleeve = self.settings.glass.art_shape == "vinyl";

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
                                vinyl_sleeve,
                                active_downloads: &self.downloads,
                                downloaded_vids: &self.downloaded_vids,
                                actions: Vec::new(),
                            };

                            match active_route {
                                Route::Home => show_home_view(
                                    ui, &mut vctx, self.home_data.as_ref(), self.home_loading, self.home_error.as_deref(),
                                    &mut self.home_mood, &self.pinned, &self.recent_history, self.taste_idx, self.taste_busy,
                                    &mut self.vibe_open, &mut self.vibe_id, &mut self.discovery_pct,
                                ),
                                Route::Explore => show_explore_view(ui, &mut vctx, self.explore_data.as_ref(), self.explore_loading),
                                Route::Search { query, filter } => show_search_view(ui, &mut vctx, &query, &filter, self.search_data.as_ref(), self.search_loading),
                                Route::Library { mut tab } => {
                                    show_library_view(ui, &mut vctx, &mut tab, &self.local_playlists, &self.remote_playlists, &self.liked_tracks, &self.downloaded_tracks, &self.local_tracks, &self.recent_history);
                                    if let Route::Library { tab: ref mut cur_tab } = self.history[self.hist_idx] { *cur_tab = tab; }
                                }
                                Route::Playlist { id, .. } => {
                                    let is_pinned = self.pinned.iter().any(|p| p.id == id);
                                    let is_auto_dl = self.settings.downloads.smart_downloads
                                        && self.settings.downloads.smart_playlist_ids.iter().any(|x| x == &id);
                                    show_playlist_view(ui, &mut vctx, self.playlist_data.as_ref(), self.playlist_loading, &mut self.playlist_reorder, &mut self.playlist_filter, &mut self.playlist_sort, is_pinned, is_auto_dl);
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
                                        ui, &mut vctx, &mut tab, &mut self.settings, &self.account, &self.devices,
                                        self.binaries.as_ref(), self.cache_stats.as_ref(), self.update_info.as_ref(),
                                        &self.local_playlists, &self.remote_playlists,
                                        &mut self.cookie_input, &mut self.autoeq_query, &mut self.preset_code_input,
                                        &mut self.blocked_artist_input, &mut self.blocked_kw_input,
                                    );
                                    if let Route::Settings { tab: ref mut cur_tab } = self.history[self.hist_idx] { *cur_tab = tab; }
                                }
                            }
                            collected_actions = vctx.actions;
                        });
                    });
                paint_specular_top(ui.painter(), fr.response.rect, pal);
            });

        self.handle_actions(ctx, collected_actions, now);

        // Ambient Lounge Mode Overlay
        if self.lounge_open {
            let (mut tp, mut pr, mut nx, mut cl) = (false, false, false, false);
            show_lounge_overlay(ctx, &self.snap, cur_art_round, self.lyrics.as_ref(), pal, &mut tp, &mut pr, &mut nx, &mut cl);
            if tp { self.backend.audio.toggle_play_pause(); }
            if pr { self.play_prev(); }
            if nx { self.advance_next(false, now); }
            if cl { self.lounge_open = false; }
        }

        // Kinetic Video Stage Overlay
        if self.kinetic_open {
            let spectrum = if self.settings.audio.visualizer_enabled { self.backend.audio.spectrum_bars() } else { Vec::new() };
            let (mut tp, mut pr, mut nx, mut cl) = (false, false, false, false);
            show_kinetic_stage(ctx, &self.snap, self.lyrics.as_ref(), &spectrum, &mut self.kinetic_style, pal, &mut tp, &mut pr, &mut nx, &mut cl);
            if tp { self.backend.audio.toggle_play_pause(); }
            if pr { self.play_prev(); }
            if nx { self.advance_next(false, now); }
            if cl { self.kinetic_open = false; }
        }

        // Command Palette Modal (Ctrl+K)
        if self.cmd_palette_open {
            let mut open = true;
            egui::Window::new("Command Palette")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_width(420.0);
                    ui.add(egui::TextEdit::singleline(&mut self.cmd_query).hint_text("Type a command or page...").desired_width(400.0));
                    ui.add_space(6.0);
                    let q = self.cmd_query.to_lowercase();
                    let cmds = [
                        ("Go to Home", "home"),
                        ("Go to Explore", "explore"),
                        ("Go to Library", "library"),
                        ("Go to Listening Stats", "stats"),
                        ("Go to Live Radio", "radio"),
                        ("Go to Downloads", "downloads"),
                        ("Go to Settings", "settings"),
                        ("Toggle Dynamic Island", "island"),
                        ("Toggle Floating Mini-Player", "mini"),
                        ("Toggle Ambient Lounge Mode", "lounge"),
                        ("Toggle Kinetic Music Stage", "kinetic"),
                        ("Toggle Music Galaxy", "galaxy"),
                        ("Toggle 10-Band Equalizer", "eq"),
                        ("Toggle Zen Mode", "zen"),
                        ("Quit LiquidYTM (Ctrl+Q)", "quit"),
                    ];
                    for (lbl, key) in cmds {
                        if !q.is_empty() && !lbl.to_lowercase().contains(&q) { continue; }
                        if ui.add(egui::Button::new(lbl).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(400.0, 30.0))).clicked() {
                            self.cmd_palette_open = false;
                            match key {
                                "home" => self.navigate(Route::Home),
                                "explore" => self.navigate(Route::Explore),
                                "library" => self.navigate(Route::Library { tab: 0 }),
                                "stats" => self.navigate(Route::Stats),
                                "radio" => self.navigate(Route::Radio),
                                "downloads" => self.navigate(Route::Downloads),
                                "settings" => self.navigate(Route::Settings { tab: 0 }),
                                "island" => self.island_open = !self.island_open,
                                "mini" => self.mini_player_open = !self.mini_player_open,
                                "lounge" => self.lounge_open = !self.lounge_open,
                                "kinetic" => self.kinetic_open = !self.kinetic_open,
                                "galaxy" => { self.galaxy_enabled = !self.galaxy_enabled; if self.galaxy_enabled { self.navigate(Route::Galaxy); } }
                                "eq" => { self.settings.audio.eq.enabled = !self.settings.audio.eq.enabled; self.backend.save_settings(self.settings.clone()); }
                                "zen" => { self.settings.glass.zen_mode = !self.settings.glass.zen_mode; self.backend.save_settings(self.settings.clone()); }
                                "quit" => { self.quit_app(ctx); return; }
                                _ => {}
                            }
                        }
                    }
                });
            if !open { self.cmd_palette_open = false; }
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
                    if pill_button(ui, Some(Icon::Plus), "Create", true, pal).clicked() && !self.new_pl_title.trim().is_empty() {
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

        // Add Track to Playlist Modal (Shows BOTH synced YouTube Music playlists AND Local playlists!)
        if let Some(track) = self.add_track_modal.clone() {
            let mut open = true;
            egui::Window::new(format!("Add \"{}\" to Playlist", truncate_chars(&track.title, 26)))
                .collapsible(false)
                .resizable(false)
                .default_width(340.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(320.0);
                    let remotes: Vec<_> = self
                        .remote_playlists
                        .iter()
                        .filter(|p| p.id != "LM" && p.id != "VLLM")
                        .cloned()
                        .collect();
                    let locals = self.local_playlists.clone();

                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        if !remotes.is_empty() {
                            ui.label(RichText::new("YOUTUBE MUSIC PLAYLISTS").size(10.5).color(pal.text_muted));
                            ui.add_space(4.0);
                            for pl in remotes {
                                let tex = self.art.get_or_request(&pl.thumbnail, false, self.backend.rt.handle(), &self.backend.tx, ctx);
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, CornerRadius::same(8), pal.card_hover);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                paint_artwork(ui.painter(), Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 16.0), Vec2::splat(32.0)), tex, false, pal);
                                ui.painter().text(Pos2::new(r.left() + 46.0, r.top() + 15.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.title, 30), FontId::proportional(13.0), pal.text);
                                ui.painter().text(Pos2::new(r.left() + 46.0, r.top() + 31.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.subtitle, 34), FontId::proportional(11.0), pal.text_muted);
                                if resp.clicked() {
                                    let pid = pl.id.clone();
                                    self.backend.add_to_remote_playlist(pl.id, pl.title, track.video_id.clone());
                                    if self.settings.downloads.smart_downloads
                                        && self.settings.downloads.smart_playlist_ids.iter().any(|x| x == &pid)
                                    {
                                        self.backend.enqueue_download(track.clone());
                                    }
                                    self.add_track_modal = None;
                                }
                            }
                            ui.add_space(10.0);
                        }

                        if !locals.is_empty() {
                            ui.label(RichText::new("LOCAL PLAYLISTS").size(10.5).color(pal.text_muted));
                            ui.add_space(4.0);
                            for pl in locals {
                                let tex = pl.thumbnail.as_deref().and_then(|u| self.art.get_or_request(u, false, self.backend.rt.handle(), &self.backend.tx, ctx));
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, CornerRadius::same(8), pal.card_hover);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                paint_artwork(ui.painter(), Rect::from_min_size(Pos2::new(r.left() + 6.0, r.center().y - 16.0), Vec2::splat(32.0)), tex, false, pal);
                                ui.painter().text(Pos2::new(r.left() + 46.0, r.top() + 15.0), egui::Align2::LEFT_CENTER, truncate_chars(&pl.title, 30), FontId::proportional(13.0), pal.text);
                                ui.painter().text(Pos2::new(r.left() + 46.0, r.top() + 31.0), egui::Align2::LEFT_CENTER, format!("Local • {} songs", pl.track_count), FontId::proportional(11.0), pal.text_muted);
                                if resp.clicked() {
                                    let _ = self.backend.db.add_track_to_local_playlist(&pl.id, &track);
                                    if self.settings.downloads.smart_downloads
                                        && self.settings.downloads.smart_playlist_ids.iter().any(|x| x == &pl.id)
                                    {
                                        self.backend.enqueue_download(track.clone());
                                    }
                                    self.backend.fetch_libraries();
                                    self.toast(format!("Added to {}", pl.title), now);
                                    self.add_track_modal = None;
                                }
                            }
                            ui.add_space(8.0);
                        }

                        if self.remote_playlists.is_empty() && self.local_playlists.is_empty() {
                            ui.label(RichText::new("No playlists found yet. Sync your library or create a new playlist:").size(12.5).color(pal.text_muted));
                            ui.add_space(8.0);
                        }
                    });

                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if pill_button(ui, Some(Icon::Plus), "New Local Playlist", true, pal).clicked() {
                            self.add_track_modal = None;
                            self.create_pl_open = true;
                        }
                        if pill_button(ui, Some(Icon::Refresh), "Refresh Playlists", false, pal).clicked() {
                            self.backend.fetch_libraries();
                        }
                    });
                });
            if !open { self.add_track_modal = None; }
        }

        // Toasts
        self.toasts.retain(|(_, exp)| *exp > now);
        if !self.toasts.is_empty() {
            egui::Area::new(Id::new("toast_stack"))
                .order(egui::Order::Tooltip)
                .fixed_pos(Pos2::new((screen.center().x - 165.0).max(12.0), (screen.bottom() - 140.0).max(56.0)))
                .show(ctx, |ui| {
                    for (txt, _) in &self.toasts {
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(15, 17, 24, 240))
                            .stroke(Stroke::new(1.0_f32, pal.border_strong))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(txt).size(12.5).color(Color32::WHITE));
                            });
                    }
                });
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.backend.cancel_all_downloads();
        self.backend.main_hwnd.store(0, std::sync::atomic::Ordering::Relaxed);
        self.backend.shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
        self.backend.audio.stop();
        cleanup_single_instance();
    }
}

fn handle_frameless_resize(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let edge = 6.0;
    let left = pos.x <= rect.left() + edge;
    let right = pos.x >= rect.right() - edge;
    let top = pos.y <= rect.top() + edge;
    let bottom = pos.y >= rect.bottom() - edge;

    let dir = match (left, right, top, bottom) {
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

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../icons/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width: w, height: h })
}

fn main() -> eframe::Result<()> {
    let listener = match acquire_single_instance() {
        SingleInstanceGuard::Primary(l) => Some(l),
        SingleInstanceGuard::HandedOff => return Ok(()),
        SingleInstanceGuard::Unavailable => None,
    };

    let backend = NativeBackend::init(listener).expect("Failed to initialize LiquidYTM Rust backend");

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LiquidYTM")
        .with_inner_size([1340.0, 860.0])
        .with_min_inner_size([760.0, 520.0])
        .with_resizable(true)
        .with_decorations(false);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    let res = eframe::run_native(
        "LiquidYTM",
        options,
        Box::new(move |cc| Ok(Box::new(LiquidYtmApp::new(cc, backend)))),
    );
    cleanup_single_instance();
    std::process::exit(if res.is_ok() { 0 } else { 1 });
}
