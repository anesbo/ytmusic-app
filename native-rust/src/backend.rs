//! 100% Pure-Rust Backend Bridge (Zero Tauri, Zero WebView2).
//! Directly reuses all battle-tested modules from `src-tauri/src/` so settings, SQLite DB,
//! auth cookies, audio engine, DSP, InnerTube API, and downloads share the exact same data!

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use egui::ColorImage;

use crate::audio::source::AudioCache;
use crate::audio::{AudioEngine, PlayRequest};
use crate::auth::AuthManager;
use crate::binaries::BinaryManager;
use crate::db::Database;
use crate::innertube::InnerTubeClient;
use crate::integrations::{DiscordRpc, SmtcController};
use crate::local_library;
use crate::logger;
use crate::models::{
    AccountInfo, AppSettings, ArtistDetail, AudioDeviceInfo, BinaryStatus, CacheStats,
    DownloadItem, ExploreResponse, HomeResponse, ListeningStats, LocalPlaylistSummary, LyricsData,
    PinnedItem, PlaybackSnapshot, PlaylistDetail, RadioStation, SavedSessionState, SearchResponse,
    ShelfItem, Track, TrackBookmark, WatchPlaylistResponse,
};
use crate::scrobbler::ScrobblerAndTranslate;
use crate::ytdlp::YtDlpResolver;

/// Events sent from background Tokio tasks back to the egui UI thread.
pub enum UiEvent {
    Toast(String),
    HomeLoaded { mood: String, result: Result<HomeResponse, String> },
    ExploreLoaded(Result<ExploreResponse, String>),
    SearchLoaded { query: String, filter: String, result: Result<SearchResponse, String> },
    PlaylistLoaded { id: String, result: Result<PlaylistDetail, String> },
    ArtistLoaded { browse_id: String, result: Result<ArtistDetail, String> },
    LibrariesLoaded { local: Vec<LocalPlaylistSummary>, remote: Vec<ShelfItem> },
    LikedLoaded(Vec<Track>),
    HistoryLoaded(Vec<Track>),
    DownloadsLoaded(Vec<DownloadItem>),
    LocalTracksLoaded(Vec<Track>),
    StatsLoaded(Result<ListeningStats, String>),
    LyricsLoaded { video_id: String, result: Result<LyricsData, String> },
    WatchLoaded { video_id: String, watch: WatchPlaylistResponse, auto_play: bool },
    TasteQueueReady { label: String, tracks: Vec<Track> },
    AccountUpdated(AccountInfo),
    BinariesLoaded(BinaryStatus),
    CacheStatsLoaded(CacheStats),
    BookmarksLoaded { video_id: String, items: Vec<TrackBookmark> },
    ArtworkLoaded { url: String, image: ColorImage },
    TrackEnded,
    MediaControl(String),
    WakeMainWindow,
}

pub enum SingleInstanceGuard {
    Primary(std::net::TcpListener),
    HandedOff,
    Unavailable,
}

/// Zero-dependency single-instance guard using a loopback socket + `%LOCALAPPDATA%\LiquidYTM\instance.addr`.
pub fn acquire_single_instance() -> SingleInstanceGuard {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};

    let addr_file = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LiquidYTM")
        .join("instance.addr");

    if let Ok(raw) = std::fs::read_to_string(&addr_file) {
        if let Ok(sock_addr) = raw.trim().parse::<SocketAddr>() {
            if let Ok(mut stream) = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(250)) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                if stream.write_all(b"LIQUIDYTM_SHOW\n").is_ok() {
                    let mut reply = [0u8; 8];
                    if let Ok(n) = stream.read(&mut reply) {
                        if reply[..n].starts_with(b"OK") {
                            return SingleInstanceGuard::HandedOff;
                        }
                    }
                }
            }
        }
    }

    if let Some(parent) = addr_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(listener) = TcpListener::bind("127.0.0.1:0") {
        if let Ok(local_addr) = listener.local_addr() {
            let _ = std::fs::write(&addr_file, local_addr.to_string());
        }
        return SingleInstanceGuard::Primary(listener);
    }
    SingleInstanceGuard::Unavailable
}

/// Async LRU Texture Cache for YouTube Music artwork (pure Rust HTTP + image decode -> egui::TextureHandle).
pub struct ArtworkCache {
    textures: HashMap<String, egui::TextureHandle>,
    order: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    max_entries: usize,
    http: reqwest::Client,
}

impl ArtworkCache {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            order: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            max_entries: 160,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(12))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    pub fn get_or_request(
        &mut self,
        url: &str,
        rt: &tokio::runtime::Handle,
        tx: &Sender<UiEvent>,
        egui_ctx: &egui::Context,
    ) -> Option<egui::TextureId> {
        let clean = url.trim();
        if clean.is_empty() || self.failed.contains(clean) {
            return None;
        }
        if let Some(tex) = self.textures.get(clean) {
            return Some(tex.id());
        }
        if !self.in_flight.contains(clean) {
            self.in_flight.insert(clean.to_string());
            let http = self.http.clone();
            let u = clean.to_string();
            let tx = tx.clone();
            let ctx = egui_ctx.clone();
            rt.spawn(async move {
                if let Ok(resp) = http.get(&u).send().await {
                    if let Ok(bytes) = resp.bytes().await {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            // Downscale large thumbnails to 256px max to keep GPU RAM ultra-low!
                            let resized = if dyn_img.width() > 256 || dyn_img.height() > 256 {
                                dyn_img.thumbnail(256, 256)
                            } else {
                                dyn_img
                            };
                            let rgba = resized.to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                            let _ = tx.send(UiEvent::ArtworkLoaded { url: u, image: color_img });
                            ctx.request_repaint();
                            return;
                        }
                    }
                }
            });
        }
        None
    }

    pub fn insert(&mut self, ctx: &egui::Context, url: String, image: ColorImage) {
        self.in_flight.remove(&url);
        let handle = ctx.load_texture(url.clone(), image, egui::TextureOptions::LINEAR);
        self.textures.insert(url.clone(), handle);
        self.order.push_back(url);
        while self.order.len() > self.max_entries {
            if let Some(old) = self.order.pop_front() {
                self.textures.remove(&old);
            }
        }
    }
}

/// Core Pure-Rust Backend shared by all native UI views.
pub struct NativeBackend {
    pub rt: tokio::runtime::Runtime,
    pub db: Arc<Database>,
    pub binaries: Arc<BinaryManager>,
    pub auth: Arc<AuthManager>,
    pub innertube: Arc<InnerTubeClient>,
    pub ytdlp: Arc<YtDlpResolver>,
    pub cache: Arc<AudioCache>,
    pub audio: Arc<AudioEngine>,
    pub smtc: Arc<SmtcController>,
    pub discord: Arc<DiscordRpc>,
    pub scrobbler: Arc<ScrobblerAndTranslate>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub play_generation: Arc<AtomicU64>,
    pub active_play_cancel: Arc<Mutex<Option<tokio::sync::watch::Sender<bool>>>>,
    pub tx: Sender<UiEvent>,
    pub rx: Mutex<Option<Receiver<UiEvent>>>,
    pub repaint_ctx: Arc<RwLock<Option<egui::Context>>>,
    pub shutdown: Arc<AtomicBool>,
}

impl NativeBackend {
    pub fn init(listener: Option<std::net::TcpListener>) -> anyhow::Result<Arc<Self>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()?;

        let app_data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("LiquidYTM");
        std::fs::create_dir_all(&app_data_dir)?;
        logger::init(&app_data_dir);

        let default_music_dir = dirs::audio_dir()
            .unwrap_or_else(|| app_data_dir.join("Music"))
            .join("LiquidYTM");
        let _ = std::fs::create_dir_all(&default_music_dir);

        let db = Arc::new(Database::open(&app_data_dir.join("liquidytm.db"))?);
        let initial_settings = db.load_settings(&default_music_dir.to_string_lossy())?;
        let binaries = Arc::new(BinaryManager::new(&app_data_dir)?);
        let auth = Arc::new(AuthManager::new(&app_data_dir)?);
        let innertube = Arc::new(InnerTubeClient::new(auth.clone())?);
        let ytdlp = Arc::new(YtDlpResolver::new(binaries.clone(), auth.clone()));
        let cache = Arc::new(AudioCache::new(&app_data_dir)?);
        let audio = Arc::new(AudioEngine::new(initial_settings.audio.clone()));
        let smtc = Arc::new(SmtcController::new_inactive(initial_settings.media_keys_enabled));
        let discord = Arc::new(DiscordRpc::new(initial_settings.discord_rpc_enabled));
        let scrobbler = Arc::new(ScrobblerAndTranslate::new()?);

        let (tx, rx) = mpsc::channel::<UiEvent>();
        let repaint_ctx: Arc<RwLock<Option<egui::Context>>> = Arc::new(RwLock::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));

        let tx_end = tx.clone();
        let ctx_end = repaint_ctx.clone();
        audio.set_on_track_ended(move || {
            let _ = tx_end.send(UiEvent::TrackEnded);
            if let Some(c) = ctx_end.read().unwrap().as_ref() {
                c.request_repaint();
            }
        });

        // Single-instance listener thread: wakes & restores existing native window on second exe click
        if let Some(l) = listener {
            let tx_si = tx.clone();
            let ctx_si = repaint_ctx.clone();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                for stream in l.incoming().flatten() {
                    let mut s = stream;
                    let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
                    let mut buf = [0u8; 32];
                    if let Ok(n) = s.read(&mut buf) {
                        if buf[..n].starts_with(b"LIQUIDYTM_SHOW") {
                            let _ = s.write_all(b"OK");
                            let _ = s.flush();
                            let _ = tx_si.send(UiEvent::WakeMainWindow);
                            if let Some(c) = ctx_si.read().unwrap().as_ref() {
                                c.request_repaint();
                            }
                        }
                    }
                }
            });
        }

        // Background SMTC + Discord RPC sync (zero UI overhead)
        let audio_sync = audio.clone();
        let smtc_sync = smtc.clone();
        let discord_sync = discord.clone();
        let shut_sync = shutdown.clone();
        rt.spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(800));
            let mut was_playing = false;
            loop {
                interval.tick().await;
                if shut_sync.load(Ordering::Relaxed) {
                    break;
                }
                let snap = audio_sync.snapshot();
                if snap.is_playing || was_playing {
                    smtc_sync.sync(&snap);
                    discord_sync.sync(&snap);
                }
                was_playing = snap.is_playing;
            }
        });

        // Pure-Rust Windows WASAPI headphones disconnect + auto-ducking watcher
        spawn_native_audio_watcher(audio.clone(), tx.clone(), repaint_ctx.clone(), shutdown.clone());

        Ok(Arc::new(Self {
            rt,
            db,
            binaries,
            auth,
            innertube,
            ytdlp,
            cache,
            audio,
            smtc,
            discord,
            scrobbler,
            settings: Arc::new(RwLock::new(initial_settings)),
            play_generation: Arc::new(AtomicU64::new(0)),
            active_play_cancel: Arc::new(Mutex::new(None)),
            tx,
            rx: Mutex::new(Some(rx)),
            repaint_ctx,
            shutdown,
        }))
    }

    pub fn bind_egui_ctx(&self, ctx: egui::Context) {
        *self.repaint_ctx.write().unwrap() = Some(ctx);
    }

    pub fn emit(&self, ev: UiEvent) {
        let _ = self.tx.send(ev);
        if let Some(c) = self.repaint_ctx.read().unwrap().as_ref() {
            c.request_repaint();
        }
    }

    pub fn save_settings(&self, next: AppSettings) {
        let _ = self.db.save_settings(&next);
        self.audio.update_audio_settings(next.audio.clone());
        self.smtc.set_enabled(next.media_keys_enabled);
        self.discord.set_enabled(next.discord_rpc_enabled);
        *self.settings.write().unwrap() = next;
    }

    pub fn list_audio_devices(&self) -> Vec<AudioDeviceInfo> {
        AudioEngine::list_output_devices()
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.audio.snapshot()
    }

    pub fn play_track(self: &Arc<Self>, track: Track, initial_seek_ms: u64, use_crossfade: bool) {
        let gen = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        if let Some(prev) = self.active_play_cancel.lock().unwrap().replace(cancel_tx) {
            let _ = prev.send(true);
        }

        if use_crossfade {
            self.audio.stop_for_crossfade();
        } else {
            self.audio.stop();
        }
        self.audio.set_loading(true, Some(track.clone()));

        let backend = Arc::clone(self);
        self.rt.spawn(async move {
            let _ = backend.db.upsert_track(&track);
            let _ = backend.db.record_play(&track);

            let settings = backend.settings.read().unwrap().clone();
            let ffmpeg_path = backend.binaries.resolve_ffmpeg();

            // 1. Check downloaded / local file
            if let Some(local) = track.local_path.as_ref().map(PathBuf::from).filter(|p| p.is_file()) {
                if backend.play_generation.load(Ordering::SeqCst) != gen {
                    return;
                }
                let ext = local.extension().and_then(|e| e.to_str()).map(|s| s.to_string());
                let req = PlayRequest {
                    track: track.clone(),
                    file_path: local,
                    live_url: None,
                    ext_hint: ext,
                    codec_label: track.codec.clone().unwrap_or_else(|| "LOCAL".to_string()),
                    bitrate_kbps: track.bitrate_kbps.unwrap_or(0),
                    format_id: None,
                    is_local_file: true,
                    progress: None,
                    ffmpeg_path,
                    initial_seek_ms,
                };
                if let Err(e) = backend.audio.play(req) {
                    backend.audio.set_error(e.to_string());
                    backend.emit(UiEvent::Toast(format!("Playback error: {e}")));
                }
                return;
            }

            // 2. Check local audio cache
            if let Some(cached) = backend.cache.cached_file_for(&track.video_id) {
                if backend.play_generation.load(Ordering::SeqCst) != gen {
                    return;
                }
                let ext = cached.extension().and_then(|e| e.to_str()).map(|s| s.to_string());
                let req = PlayRequest {
                    track: track.clone(),
                    file_path: cached,
                    live_url: None,
                    ext_hint: ext,
                    codec_label: track.codec.clone().unwrap_or_else(|| "CACHED".to_string()),
                    bitrate_kbps: track.bitrate_kbps.unwrap_or(160),
                    format_id: None,
                    is_local_file: false,
                    progress: None,
                    ffmpeg_path,
                    initial_seek_ms,
                };
                if let Err(e) = backend.audio.play(req) {
                    backend.audio.set_error(e.to_string());
                    backend.emit(UiEvent::Toast(format!("Playback error: {e}")));
                }
                return;
            }

            // 3. Resolve stream via yt-dlp & progressive stream
            let mut crx = cancel_rx.clone();
            match backend
                .ytdlp
                .resolve_audio_stream_cancellable(&track.video_id, &settings.audio.streaming_quality, &mut crx)
                .await
            {
                Ok(resolved) => {
                    if backend.play_generation.load(Ordering::SeqCst) != gen || *cancel_rx.borrow() {
                        return;
                    }
                    let mut tr = track.clone();
                    if let Some(ldb) = resolved.loudness_db {
                        tr.loudness_db = Some(ldb);
                    } else if let Some(ldb) = backend.innertube.fetch_track_loudness_db(&tr.video_id).await {
                        tr.loudness_db = Some(ldb);
                    }
                    let cookie_hdr = backend.auth.cookie_header();
                    match backend
                        .cache
                        .start_progressive_stream(
                            &tr.video_id,
                            &resolved.ext,
                            &resolved.url,
                            &resolved.http_headers,
                            cookie_hdr,
                            settings.downloads.max_cache_mb,
                        )
                        .await
                    {
                        Ok((file_path, progress)) => {
                            if backend.play_generation.load(Ordering::SeqCst) != gen {
                                return;
                            }
                            let req = PlayRequest {
                                track: tr,
                                file_path,
                                live_url: None,
                                ext_hint: Some(resolved.ext),
                                codec_label: resolved.codec,
                                bitrate_kbps: resolved.bitrate_kbps,
                                format_id: Some(resolved.format_id),
                                is_local_file: false,
                                progress: Some(progress),
                                ffmpeg_path,
                                initial_seek_ms,
                            };
                            if let Err(e) = backend.audio.play(req) {
                                backend.audio.set_error(e.to_string());
                                backend.emit(UiEvent::Toast(format!("Playback error: {e}")));
                            }
                            let _ = backend.cache.enforce_limit(settings.downloads.max_cache_mb);
                        }
                        Err(e) => {
                            backend.audio.set_error(e.to_string());
                            backend.emit(UiEvent::Toast(format!("Stream error: {e}")));
                        }
                    }
                }
                Err(e) => {
                    if backend.play_generation.load(Ordering::SeqCst) == gen && !*cancel_rx.borrow() {
                        backend.audio.set_error(e.to_string());
                        backend.emit(UiEvent::Toast(format!("Could not play track: {e}")));
                    }
                }
            }
        });
    }

    pub fn play_live_radio(self: &Arc<Self>, station: RadioStation) {
        let gen = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.audio.stop();
        let tr = Track {
            video_id: format!("live_{}", station.id),
            title: station.name.clone(),
            artist: format!("Live Radio • {}", station.genre),
            artist_id: None,
            album: Some("24/7 Live Stream".to_string()),
            album_id: None,
            duration_secs: 0,
            thumbnail: station.thumbnail.clone(),
            is_explicit: false,
            like_status: None,
            loudness_db: None,
            local_path: None,
            is_downloaded: false,
            codec: Some("LIVE".to_string()),
            bitrate_kbps: None,
            set_video_id: None,
        };
        self.audio.set_loading(true, Some(tr.clone()));
        let backend = Arc::clone(self);
        self.rt.spawn(async move {
            let resolved_url = if station.url.contains("youtube.com") || station.url.contains("youtu.be") {
                let (_ltx, mut lrx) = tokio::sync::watch::channel(false);
                match backend.ytdlp.resolve_live_stream_url(&station.url, &mut lrx).await {
                    Ok((u, _codec)) => u,
                    Err(e) => {
                        backend.audio.set_error(e.to_string());
                        backend.emit(UiEvent::Toast(format!("Radio resolve error: {e}")));
                        return;
                    }
                }
            } else {
                station.url.clone()
            };
            if backend.play_generation.load(Ordering::SeqCst) != gen {
                return;
            }
            let req = PlayRequest {
                track: tr,
                file_path: PathBuf::new(),
                live_url: Some(resolved_url),
                ext_hint: None,
                codec_label: "LIVE".to_string(),
                bitrate_kbps: 128,
                format_id: None,
                is_local_file: false,
                progress: None,
                ffmpeg_path: backend.binaries.resolve_ffmpeg(),
                initial_seek_ms: 0,
            };
            if let Err(e) = backend.audio.play(req) {
                backend.audio.set_error(e.to_string());
                backend.emit(UiEvent::Toast(format!("Live stream error: {e}")));
            }
        });
    }

    pub fn fetch_home(self: &Arc<Self>, mood: Option<String>) {
        let b = Arc::clone(self);
        let key = mood.clone().unwrap_or_default();
        self.rt.spawn(async move {
            let res = b.innertube.get_home(mood.as_deref()).await.map_err(|e| e.to_string());
            b.emit(UiEvent::HomeLoaded { mood: key, result: res });
        });
    }

    pub fn fetch_explore(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b.innertube.get_explore().await.map_err(|e| e.to_string());
            b.emit(UiEvent::ExploreLoaded(res));
        });
    }

    pub fn fetch_search(self: &Arc<Self>, query: String, filter: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b.innertube.search(&query, &filter).await.map_err(|e| e.to_string());
            b.emit(UiEvent::SearchLoaded { query, filter, result: res });
        });
    }

    pub fn fetch_playlist(self: &Arc<Self>, id: String, is_local: bool, smart_kind: Option<String>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = if let Some(sk) = smart_kind {
                let tracks = b.db.get_smart_playlist_tracks(&sk).unwrap_or_default();
                let title = match sk.as_str() {
                    "most_played" => "Most Played",
                    "recently_downloaded" => "Recently Downloaded",
                    "forgotten_favorites" => "Forgotten Favorites",
                    _ => "Smart Mix",
                };
                Ok(PlaylistDetail {
                    id: format!("smart_{sk}"),
                    title: title.to_string(),
                    subtitle: format!("Smart Playlist • {} songs", tracks.len()),
                    description: None,
                    thumbnail: tracks.first().map(|t| t.thumbnail.clone()).unwrap_or_default(),
                    track_count: tracks.len(),
                    total_duration_text: None,
                    is_album: false,
                    is_local: true,
                    tracks,
                })
            } else if is_local {
                match b.db.get_local_playlist_tracks(&id) {
                    Ok((title, desc, tracks)) => Ok(PlaylistDetail {
                        id: id.clone(),
                        title,
                        subtitle: format!("Local Playlist • {} songs", tracks.len()),
                        description: desc,
                        thumbnail: tracks.first().map(|t| t.thumbnail.clone()).unwrap_or_default(),
                        track_count: tracks.len(),
                        total_duration_text: None,
                        is_album: false,
                        is_local: true,
                        tracks,
                    }),
                    Err(e) => Err(e.to_string()),
                }
            } else if id == "LM" {
                match b.innertube.get_liked_songs().await {
                    Ok(mut d) => {
                        if let Ok(Some(order)) = b.db.get_playlist_order(&id) {
                            apply_custom_order(&mut d.tracks, &order);
                        }
                        Ok(d)
                    }
                    Err(_) => {
                        let tracks = b.db.get_liked_tracks_local().unwrap_or_default();
                        Ok(PlaylistDetail {
                            id: "LM".to_string(),
                            title: "Liked Music".to_string(),
                            subtitle: format!("{} songs", tracks.len()),
                            description: None,
                            thumbnail: tracks.first().map(|t| t.thumbnail.clone()).unwrap_or_default(),
                            track_count: tracks.len(),
                            total_duration_text: None,
                            is_album: false,
                            is_local: false,
                            tracks,
                        })
                    }
                }
            } else {
                match b.innertube.get_playlist(&id).await {
                    Ok(mut d) => {
                        if let Ok(Some(order)) = b.db.get_playlist_order(&id) {
                            apply_custom_order(&mut d.tracks, &order);
                        }
                        Ok(d)
                    }
                    Err(e) => Err(e.to_string()),
                }
            };
            b.emit(UiEvent::PlaylistLoaded { id, result: res });
        });
    }

    pub fn fetch_artist(self: &Arc<Self>, browse_id: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b.innertube.get_artist(&browse_id).await.map_err(|e| e.to_string());
            b.emit(UiEvent::ArtistLoaded { browse_id, result: res });
        });
    }

    pub fn fetch_libraries(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let local = b.db.list_local_playlists().unwrap_or_default();
            let remote = b.innertube.get_library_playlists().await.unwrap_or_default();
            b.emit(UiEvent::LibrariesLoaded { local, remote });
        });
    }

    pub fn fetch_stats(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b.db.get_listening_stats().map_err(|e| e.to_string());
            b.emit(UiEvent::StatsLoaded(res));
        });
    }

    pub fn fetch_lyrics(self: &Arc<Self>, track: Track, lyrics_browse_id: Option<String>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b
                .innertube
                .get_lyrics(&track.video_id, &track.title, &track.artist, track.duration_secs, lyrics_browse_id.as_deref())
                .await
                .map_err(|e| e.to_string());
            b.emit(UiEvent::LyricsLoaded { video_id: track.video_id, result: res });
        });
    }

    pub fn fetch_watch_playlist(self: &Arc<Self>, video_id: String, auto_play: bool) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            if let Ok(watch) = b.innertube.get_watch_playlist(&video_id, None).await {
                b.emit(UiEvent::WatchLoaded { video_id, watch, auto_play });
            }
        });
    }

    pub fn rate_track(self: &Arc<Self>, track: Track, rating: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let _ = b.db.upsert_track(&track);
            let _ = b.db.set_track_like_status(&track.video_id, &rating);
            let _ = b.innertube.rate_song(&track.video_id, &rating).await;
            let msg = if rating == "LIKE" { "Added to Liked Music" } else { "Removed from Liked Music" };
            b.emit(UiEvent::Toast(msg.to_string()));
        });
    }

    pub fn build_taste_queue(self: &Arc<Self>, vibe_id: String, vibe_label: String, vibe_query: String, discovery_pct: u32) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let mut favs = b.db.get_smart_playlist_tracks("most_played").unwrap_or_default();
            let recent = b.db.get_recent_history(25).unwrap_or_default();
            let liked = b.db.get_liked_tracks_local().unwrap_or_default();
            let mut seen = HashSet::new();
            let mut pool = Vec::new();
            for t in favs.drain(..).chain(liked).chain(recent) {
                if seen.insert(t.video_id.clone()) {
                    pool.push(t);
                }
            }

            let mut discovery = Vec::new();
            if vibe_id == "your_mix" && !pool.is_empty() {
                let idx = (chrono::Utc::now().timestamp_millis().unsigned_abs() as usize) % pool.len().min(8);
                if let Ok(watch) = b.innertube.get_watch_playlist(&pool[idx].video_id, None).await {
                    discovery = watch.tracks;
                }
            } else {
                let seed_artist = pool.first().map(|t| t.artist.clone()).unwrap_or_default();
                let q = if !seed_artist.is_empty() && !vibe_query.is_empty() {
                    format!("{seed_artist} {vibe_query}")
                } else {
                    format!("{vibe_query} music")
                };
                if let Ok(res) = b.innertube.search(q.trim(), "songs").await {
                    for sh in res.shelves {
                        for it in sh.items {
                            if it.kind == "song" || it.kind == "video" {
                                discovery.push(crate::innertube::shelf_item_to_track(&it));
                            }
                        }
                    }
                }
            }

            let target = 24usize;
            let want_disc = ((discovery_pct as f32 / 100.0) * target as f32).round() as usize;
            let want_fav = target.saturating_sub(want_disc);
            let mut out = Vec::new();
            let mut used = HashSet::new();
            let max_i = want_fav.max(want_disc).max(pool.len()).max(discovery.len());
            for i in 0..max_i {
                if out.len() >= target {
                    break;
                }
                if discovery_pct >= 50 {
                    if let Some(t) = discovery.get(i) {
                        if used.insert(t.video_id.clone()) { out.push(t.clone()); }
                    }
                    if let Some(t) = pool.get(i) {
                        if used.insert(t.video_id.clone()) { out.push(t.clone()); }
                    }
                } else {
                    if let Some(t) = pool.get(i) {
                        if used.insert(t.video_id.clone()) { out.push(t.clone()); }
                    }
                    if let Some(t) = discovery.get(i) {
                        if used.insert(t.video_id.clone()) { out.push(t.clone()); }
                    }
                }
            }

            b.emit(UiEvent::TasteQueueReady { label: vibe_label, tracks: out });
        });
    }

    pub fn scan_local_folders(self: &Arc<Self>, folders: Vec<String>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            match local_library::scan_local_folders(&b.db, &folders) {
                Ok(n) => {
                    b.emit(UiEvent::Toast(format!("Scanned {n} local audio files")));
                    let tracks = b.db.get_local_library_tracks().unwrap_or_default();
                    b.emit(UiEvent::LocalTracksLoaded(tracks));
                }
                Err(e) => b.emit(UiEvent::Toast(format!("Scan failed: {e}"))),
            }
        });
    }

    pub fn enqueue_download(self: &Arc<Self>, track: Track) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let settings = b.settings.read().unwrap().clone();
            let _ = b.db.upsert_track(&track);
            let id = format!("dl_{}", uuid::Uuid::new_v4().simple());
            let mut item = DownloadItem {
                id: id.clone(),
                video_id: track.video_id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                thumbnail: track.thumbnail.clone(),
                duration_secs: track.duration_secs,
                status: "downloading".to_string(),
                progress: 10.0,
                speed: String::new(),
                eta: String::new(),
                format: settings.downloads.format.clone(),
                file_path: None,
                error: None,
                created_at: chrono::Utc::now().timestamp(),
            };
            let _ = b.db.upsert_download(&item);
            b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
            b.emit(UiEvent::Toast(format!("Downloading \"{}\"...", track.title)));

            let dir = if settings.downloads.directory.trim().is_empty() {
                dirs::audio_dir().unwrap_or_else(|| PathBuf::from(".")).join("LiquidYTM")
            } else {
                PathBuf::from(&settings.downloads.directory)
            };
            let _ = std::fs::create_dir_all(&dir);
            match b.ytdlp.download_to_cache(&track.video_id, &settings.audio.streaming_quality, &dir).await {
                Ok(path) => {
                    item.status = "completed".to_string();
                    item.progress = 100.0;
                    item.file_path = Some(path.to_string_lossy().to_string());
                    let _ = b.db.upsert_download(&item);
                    let _ = b.db.mark_track_downloaded(&track.video_id, &path.to_string_lossy(), None, None);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                    b.emit(UiEvent::Toast(format!("Downloaded \"{}\"", track.title)));
                }
                Err(e) => {
                    item.status = "failed".to_string();
                    item.error = Some(e.to_string());
                    let _ = b.db.upsert_download(&item);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                    b.emit(UiEvent::Toast(format!("Download failed: {e}")));
                }
            }
        });
    }

    pub fn load_pinned(&self) -> Vec<PinnedItem> {
        self.db
            .load_kv("pinned_items")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_pinned(&self, items: &[PinnedItem]) {
        if let Ok(json) = serde_json::to_string(items) {
            let _ = self.db.save_kv("pinned_items", &json);
        }
    }

    pub fn load_session(&self) -> Option<SavedSessionState> {
        self.db
            .load_kv("session_state")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn save_session(&self, sess: &SavedSessionState) {
        if let Ok(json) = serde_json::to_string(sess) {
            let _ = self.db.save_kv("session_state", &json);
        }
    }

    pub fn load_custom_radio(&self) -> Vec<RadioStation> {
        self.db
            .load_kv("custom_radio_stations")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_custom_radio(&self, stations: &[RadioStation]) {
        if let Ok(json) = serde_json::to_string(stations) {
            let _ = self.db.save_kv("custom_radio_stations", &json);
        }
    }
}

fn apply_custom_order(tracks: &mut Vec<Track>, order: &[String]) {
    let pos: HashMap<&str, usize> = order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    tracks.sort_by_key(|t| pos.get(t.video_id.as_str()).copied().unwrap_or(usize::MAX));
}

/// Pure-Rust background watcher for Windows headphones disconnect & auto-ducking (zero Tauri!).
fn spawn_native_audio_watcher(
    audio: Arc<AudioEngine>,
    tx: Sender<UiEvent>,
    repaint_ctx: Arc<RwLock<Option<egui::Context>>>,
    shutdown: Arc<AtomicBool>,
) {
    #[cfg(target_os = "windows")]
    std::thread::spawn(move || {
        use std::ffi::c_void;
        use std::ptr;

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Guid { data1: u32, data2: u16, data3: u16, data4: [u8; 8] }
        const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid { data1: 0xBCDE0395, data2: 0xE52F, data3: 0x467C, data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E] };
        const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid { data1: 0xA95664D2, data2: 0x9614, data3: 0x4F35, data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6] };

        #[link(name = "ole32")]
        extern "system" {
            fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
            fn CoTaskMemFree(pv: *mut c_void);
            fn CoCreateInstance(rclsid: *const Guid, p_unk_outer: *mut c_void, dw_cls_context: u32, riid: *const Guid, ppv: *mut *mut c_void) -> i32;
        }

        unsafe { let _ = CoInitializeEx(ptr::null_mut(), 0); }

        let get_default_id = || -> Option<String> {
            unsafe {
                let mut enumerator: *mut c_void = ptr::null_mut();
                if CoCreateInstance(&CLSID_MM_DEVICE_ENUMERATOR, ptr::null_mut(), 23, &IID_IMM_DEVICE_ENUMERATOR, &mut enumerator) < 0 || enumerator.is_null() {
                    return None;
                }
                let vtbl_e = *(enumerator as *const *const *const c_void);
                let get_def: extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 = std::mem::transmute(*vtbl_e.add(4));
                let mut dev: *mut c_void = ptr::null_mut();
                let mut out = None;
                if get_def(enumerator, 0, 1, &mut dev) >= 0 && !dev.is_null() {
                    let vtbl_d = *(dev as *const *const *const c_void);
                    let get_id: extern "system" fn(*mut c_void, *mut *mut u16) -> i32 = std::mem::transmute(*vtbl_d.add(5));
                    let mut id_ptr: *mut u16 = ptr::null_mut();
                    if get_id(dev, &mut id_ptr) >= 0 && !id_ptr.is_null() {
                        let mut len = 0usize;
                        while *id_ptr.add(len) != 0 && len < 512 { len += 1; }
                        out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(id_ptr, len)));
                        CoTaskMemFree(id_ptr as *mut c_void);
                    }
                    let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl_d.add(2));
                    rel(dev);
                }
                let rel_e: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl_e.add(2));
                rel_e(enumerator);
                out
            }
        };

        let mut last_id = get_default_id();
        let mut paused_by_disconnect = false;
        let mut disconnected_id: Option<String> = None;

        while !shutdown.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(900));
            let (auto_pause, auto_resume) = audio.device_watch_config();
            if !auto_pause && !auto_resume {
                continue;
            }
            let cur_id = get_default_id();
            if cur_id != last_id {
                if auto_pause && audio.is_actively_playing() {
                    audio.pause();
                    paused_by_disconnect = true;
                    disconnected_id = last_id.clone();
                    let _ = tx.send(UiEvent::Toast("Headphones disconnected — playback paused".to_string()));
                    if let Some(c) = repaint_ctx.read().unwrap().as_ref() { c.request_repaint(); }
                } else if auto_resume && paused_by_disconnect && cur_id == disconnected_id {
                    audio.resume();
                    paused_by_disconnect = false;
                    let _ = tx.send(UiEvent::Toast("Headphones reconnected — playback resumed".to_string()));
                    if let Some(c) = repaint_ctx.read().unwrap().as_ref() { c.request_repaint(); }
                }
                last_id = cur_id;
            }
        }
    });
    #[cfg(not(target_os = "windows"))]
    { let _ = (audio, tx, repaint_ctx, shutdown); }
}
