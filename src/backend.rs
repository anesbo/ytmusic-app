//! 100% Pure-Rust Native Backend (Zero Tauri, Zero WebView2).
//! Powers audio playback, DSP/EQ/ambience, InnerTube API, SQLite DB, stats,
//! downloads, local library, SponsorBlock, scrobbling, auto-ducking,
//! single-instance guard, and SDF-rounded GPU artwork textures.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use egui::{Color32, ColorImage};

use crate::audio::source::AudioCache;
use crate::audio::{AudioEngine, PlayRequest};
use crate::auth::AuthManager;
use crate::binaries::BinaryManager;
use crate::db::Database;
use crate::innertube::InnerTubeClient;
use crate::integrations::{DiscordRpc, SmtcController, SponsorBlockClient};
use crate::local_library;
use crate::logger;
use crate::models::{
    AccountInfo, AppSettings, AppUpdateInfo, ArtistDetail, AudioDeviceInfo, BinaryStatus,
    CacheStats, DownloadItem, ExploreResponse, HomeResponse, ListeningStats, LocalPlaylistSummary,
    LyricsData, PinnedItem, PlaybackSnapshot, PlaylistDetail, RadioStation, SavedQueueSnapshot,
    SavedSessionState, SearchResponse, ShelfItem, SponsorSegment, Track,
    WatchPlaylistResponse,
};
use crate::scrobbler::ScrobblerAndTranslate;
use crate::theme::extract_artwork_palette;
use crate::ytdlp::YtDlpResolver;

pub enum UiEvent {
    Toast(String),
    HomeLoaded { mood: String, result: Result<HomeResponse, String> },
    ExploreLoaded(Result<ExploreResponse, String>),
    SearchLoaded(Result<SearchResponse, String>),
    SuggestionsLoaded(Vec<String>),
    PlaylistLoaded(Result<PlaylistDetail, String>),
    ArtistLoaded(Result<ArtistDetail, String>),
    LibrariesLoaded { local: Vec<LocalPlaylistSummary>, remote: Vec<ShelfItem> },
    DownloadsLoaded(Vec<DownloadItem>),
    DownloadProgress { id: String, progress: f32, speed: String, eta: String },
    LocalTracksLoaded(Vec<Track>),
    StatsLoaded(Result<ListeningStats, String>),
    LyricsLoaded { video_id: String, result: Result<LyricsData, String> },
    TranslatedLyrics(Vec<String>),
    SponsorSegmentsLoaded { video_id: String, segments: Vec<SponsorSegment> },
    WatchLoaded { video_id: String, watch: WatchPlaylistResponse, auto_play: bool },
    TasteQueueReady { label: String, tracks: Vec<Track> },
    AccountUpdated(AccountInfo),
    BinariesLoaded(BinaryStatus),
    CacheStatsLoaded(CacheStats),
    UpdateChecked(Result<AppUpdateInfo, String>),
    ArtworkLoaded { url: String, rounded: ColorImage, circle: ColorImage, palette: (Color32, Color32, Color32, Color32) },
    ArtworkFailed(String),
    WaveformLoaded { video_id: String, peaks: Vec<f32> },
    WallpaperLoaded(ColorImage),
    TrackEnded,
    WakeMainWindow,
}

pub enum SingleInstanceGuard {
    Primary(std::net::TcpListener),
    HandedOff,
    Unavailable,
}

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
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                if stream.write_all(b"LIQUIDYTM_SHOW\n").is_ok() {
                    let mut reply = [0u8; 64];
                    if let Ok(n) = stream.read(&mut reply) {
                        let txt = String::from_utf8_lossy(&reply[..n]).trim().to_string();
                        if let Some(rest) = txt.strip_prefix("OK:") {
                            let mut parts = rest.split(':');
                            let old_pid = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                            let old_hwnd = parts.next().and_then(|s| s.parse::<isize>().ok()).unwrap_or(0);
                            // Activate directly from THIS new foreground process (which has Windows foreground rights!)
                            if old_hwnd != 0 && activate_existing_window_from_launcher(old_pid, old_hwnd) {
                                return SingleInstanceGuard::HandedOff;
                            }
                            // Old process failed to show a real visible window -> terminate stuck zombie and open fresh!
                            if old_pid != 0 {
                                terminate_stuck_process(old_pid);
                                std::thread::sleep(Duration::from_millis(180));
                            }
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&addr_file);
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

pub fn cleanup_single_instance() {
    let addr_file = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LiquidYTM")
        .join("instance.addr");
    let _ = std::fs::remove_file(addr_file);
}

#[cfg(target_os = "windows")]
pub fn primary_screen_width() -> f32 {
    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(n_index: i32) -> i32;
    }
    let w = unsafe { GetSystemMetrics(0) };
    if w > 320 { w as f32 } else { 1920.0 }
}

#[cfg(not(target_os = "windows"))]
pub fn primary_screen_width() -> f32 {
    1920.0
}

#[cfg(target_os = "windows")]
pub fn find_own_main_hwnd() -> isize {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: isize, lp_string: *mut u16, n_max_count: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    struct SearchState {
        my_pid: u32,
        found: isize,
    }
    extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
        unsafe {
            let st = &mut *(lparam as *mut SearchState);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == st.my_pid {
                let mut buf = [0u16; 64];
                let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if len > 0 {
                    let title = String::from_utf16_lossy(&buf[..len as usize]);
                    if title == "LiquidYTM" {
                        st.found = hwnd;
                        return 0;
                    }
                }
            }
        }
        1
    }

    let mut st = SearchState {
        my_pid: unsafe { GetCurrentProcessId() },
        found: 0,
    };
    unsafe {
        let ptr = (&mut st as *mut SearchState as *mut c_void) as isize;
        EnumWindows(enum_cb, ptr);
    }
    st.found
}

#[cfg(not(target_os = "windows"))]
pub fn find_own_main_hwnd() -> isize {
    0
}

#[cfg(target_os = "windows")]
pub fn is_valid_native_hwnd(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    #[link(name = "user32")]
    extern "system" {
        fn IsWindow(hwnd: isize) -> i32;
    }
    unsafe { IsWindow(hwnd) != 0 }
}

#[cfg(not(target_os = "windows"))]
pub fn is_valid_native_hwnd(hwnd: isize) -> bool {
    hwnd != 0
}

#[cfg(target_os = "windows")]
pub fn activate_existing_window_from_launcher(old_pid: u32, hwnd: isize) -> bool {
    if !is_valid_native_hwnd(hwnd) {
        return false;
    }
    #[link(name = "user32")]
    extern "system" {
        fn AllowSetForegroundWindow(dw_process_id: u32) -> i32;
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn BringWindowToTop(hwnd: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
    }
    unsafe {
        if old_pid != 0 {
            AllowSetForegroundWindow(old_pid);
        }
        // SW_RESTORE = 9, SW_SHOW = 5
        ShowWindow(hwnd, 9);
        ShowWindow(hwnd, 5);
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        std::thread::sleep(Duration::from_millis(120));
        IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
    }
}

#[cfg(not(target_os = "windows"))]
pub fn activate_existing_window_from_launcher(_old_pid: u32, hwnd: isize) -> bool {
    hwnd != 0
}

#[cfg(target_os = "windows")]
pub fn terminate_stuck_process(pid: u32) {
    if pid == 0 {
        return;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn TerminateProcess(handle: isize, exit_code: u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }
    unsafe {
        // PROCESS_TERMINATE = 0x0001
        let h = OpenProcess(0x0001, 0, pid);
        if h != 0 {
            TerminateProcess(h, 0);
            CloseHandle(h);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn terminate_stuck_process(_pid: u32) {}

#[cfg(target_os = "windows")]
pub fn set_window_rounded_region_by_title(title: &str, left: i32, top: i32, right: i32, bottom: i32, radius: i32) {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(cls: *const u16, window_name: *const u16) -> isize;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, redraw: i32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd != 0 && right > left && bottom > top {
            let diam = (radius * 2).max(2);
            let rgn = CreateRoundRectRgn(left, top, right + 1, bottom + 1, diam, diam);
            if rgn != 0 {
                // Windows takes ownership of `rgn` when SetWindowRgn succeeds
                SetWindowRgn(hwnd, rgn, 1);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_rounded_region_by_title(_title: &str, _left: i32, _top: i32, _right: i32, _bottom: i32, _radius: i32) {}

#[cfg(target_os = "windows")]
pub fn wake_native_hwnd(hwnd: isize) {
    if !is_valid_native_hwnd(hwnd) {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn BringWindowToTop(hwnd: isize) -> i32;
    }
    unsafe {
        // Always SW_RESTORE (9) first so minimized windows un-minimize reliably, then SW_SHOW (5)
        ShowWindow(hwnd, 9);
        ShowWindow(hwnd, 5);
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn wake_native_hwnd(_hwnd: isize) {}

#[cfg(target_os = "windows")]
pub fn apply_win32_window_icon(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn LoadImageW(hinst: isize, name: usize, r#type: u32, cx: i32, cy: i32, fuload: u32) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    }
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        // IMAGE_ICON = 1, LR_DEFAULTCOLOR = 0, WM_SETICON = 0x0080, ICON_SMALL = 0, ICON_BIG = 1
        let small = LoadImageW(hinst, 1, 1, 16, 16, 0);
        let big = LoadImageW(hinst, 1, 1, 48, 48, 0);
        if small != 0 {
            SendMessageW(hwnd, 0x0080, 0, small);
        }
        if big != 0 {
            SendMessageW(hwnd, 0x0080, 1, big);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_win32_window_icon(_hwnd: isize) {}

/// Applies silky anti-aliased SDF rounded-rect or circle alpha mask directly on decoded RGBA pixels!
fn mask_rounded_image(rgba: &image::RgbaImage, circle: bool) -> ColorImage {
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    let wf = w as f32;
    let hf = h as f32;
    let rad = if circle { wf.min(hf) * 0.5 } else { wf.min(hf) * 0.11 };
    let half_w = wf * 0.5;
    let half_h = hf * 0.5;
    let bx = half_w - rad;
    let by = half_h - rad;

    let mut out = Vec::with_capacity(w * h * 4);
    for (idx, px) in rgba.pixels().enumerate() {
        let x = (idx % w) as f32 + 0.5 - half_w;
        let y = (idx / w) as f32 + 0.5 - half_h;
        let dist = if circle {
            (x * x + y * y).sqrt() - rad
        } else {
            let qx = x.abs() - bx;
            let qy = y.abs() - by;
            (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - rad
        };
        let cov = (0.5 - dist).clamp(0.0, 1.0);
        let a = ((px[3] as f32) * cov).round() as u8;
        out.push(px[0]);
        out.push(px[1]);
        out.push(px[2]);
        out.push(a);
    }
    ColorImage::from_rgba_unmultiplied([w, h], &out)
}

struct CachedArt {
    rounded: egui::TextureHandle,
    circle: egui::TextureHandle,
    palette: (Color32, Color32, Color32, Color32),
}

/// Async LRU GPU Texture Cache with anti-aliased SDF rounded & circular variants + adaptive color extraction.
pub struct ArtworkCache {
    items: HashMap<String, CachedArt>,
    order: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    max_entries: usize,
    http: reqwest::Client,
    pub wallpaper_tex: Option<egui::TextureHandle>,
    pub loaded_wallpaper_path: String,
}

impl ArtworkCache {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            order: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            max_entries: 1200,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(12))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
            wallpaper_tex: None,
            loaded_wallpaper_path: String::new(),
        }
    }

    pub fn get_or_request(
        &mut self,
        url: &str,
        circle: bool,
        rt: &tokio::runtime::Handle,
        tx: &Sender<UiEvent>,
        egui_ctx: &egui::Context,
    ) -> Option<egui::TextureId> {
        let clean = url.trim();
        if clean.is_empty() || self.failed.contains(clean) {
            return None;
        }
        if let Some(entry) = self.items.get(clean) {
            return Some(if circle { entry.circle.id() } else { entry.rounded.id() });
        }
        if !self.in_flight.contains(clean) && self.in_flight.len() < 12 {
            self.in_flight.insert(clean.to_string());
            let http = self.http.clone();
            let u = clean.to_string();
            let tx = tx.clone();
            let ctx = egui_ctx.clone();
            rt.spawn(async move {
                let mut ok = false;
                if let Ok(resp) = http.get(&u).send().await {
                    if let Ok(bytes) = resp.bytes().await {
                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                            let sq = dyn_img.resize_to_fill(160, 160, image::imageops::FilterType::Triangle);
                            let rgba = sq.to_rgba8();
                            let rounded = mask_rounded_image(&rgba, false);
                            let circle_img = mask_rounded_image(&rgba, true);
                            let palette = extract_artwork_palette(&rounded);
                            let _ = tx.send(UiEvent::ArtworkLoaded {
                                url: u.clone(),
                                rounded,
                                circle: circle_img,
                                palette,
                            });
                            ok = true;
                        }
                    }
                }
                if !ok {
                    let _ = tx.send(UiEvent::ArtworkFailed(u));
                }
                ctx.request_repaint();
            });
        }
        None
    }

    pub fn mark_failed(&mut self, url: String) {
        self.in_flight.remove(&url);
        self.failed.insert(url);
    }

    pub fn palette_for(&self, url: &str) -> Option<(Color32, Color32, Color32, Color32)> {
        self.items.get(url.trim()).map(|e| e.palette)
    }

    pub fn insert(
        &mut self,
        ctx: &egui::Context,
        url: String,
        rounded: ColorImage,
        circle: ColorImage,
        palette: (Color32, Color32, Color32, Color32),
    ) {
        self.in_flight.remove(&url);
        let h_round = ctx.load_texture(format!("r:{url}"), rounded, egui::TextureOptions::LINEAR);
        let h_circ = ctx.load_texture(format!("c:{url}"), circle, egui::TextureOptions::LINEAR);
        self.items.insert(
            url.clone(),
            CachedArt { rounded: h_round, circle: h_circ, palette },
        );
        self.order.push_back(url);
        while self.order.len() > self.max_entries {
            if let Some(old) = self.order.pop_front() {
                self.items.remove(&old);
            }
        }
    }

    pub fn ensure_wallpaper(&mut self, path: &str, rt: &tokio::runtime::Handle, tx: &Sender<UiEvent>, ctx: &egui::Context) {
        if path == self.loaded_wallpaper_path {
            return;
        }
        self.loaded_wallpaper_path = path.to_string();
        if path.trim().is_empty() {
            self.wallpaper_tex = None;
            return;
        }
        let p = PathBuf::from(path);
        let tx = tx.clone();
        let ctx = ctx.clone();
        rt.spawn(async move {
            if let Ok(bytes) = tokio::fs::read(&p).await {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let resized = img.thumbnail(1440, 900);
                    let rgba = resized.to_rgba8();
                    let ci = ColorImage::from_rgba_unmultiplied(
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                    );
                    let _ = tx.send(UiEvent::WallpaperLoaded(ci));
                    ctx.request_repaint();
                }
            }
        });
    }
}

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
    pub sponsorblock: Arc<SponsorBlockClient>,
    pub scrobbler: Arc<ScrobblerAndTranslate>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub play_generation: Arc<AtomicU64>,
    pub active_play_cancel: Arc<Mutex<Option<tokio::sync::watch::Sender<bool>>>>,
    pub download_sem: Arc<tokio::sync::Semaphore>,
    pub active_dl_vids: Arc<Mutex<HashSet<String>>>,
    pub active_dl_cancels: Arc<Mutex<HashMap<String, (String, tokio::sync::watch::Sender<bool>)>>>,
    pub tx: Sender<UiEvent>,
    pub rx: Mutex<Option<Receiver<UiEvent>>>,
    pub repaint_ctx: Arc<RwLock<Option<egui::Context>>>,
    pub main_hwnd: Arc<AtomicIsize>,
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
        // Clean up any stale in-progress/queued download rows left from a previous app shutdown
        if let Ok(prev_dls) = db.list_downloads() {
            for dl in prev_dls {
                if dl.status == "queued" || dl.status == "downloading" {
                    let _ = db.delete_download(&dl.id);
                }
            }
        }
        let initial_settings = db.load_settings(&default_music_dir.to_string_lossy())?;
        let binaries = Arc::new(BinaryManager::new(&app_data_dir)?);
        let auth = Arc::new(AuthManager::new(&app_data_dir)?);
        let innertube = Arc::new(InnerTubeClient::new(auth.clone())?);
        let ytdlp = Arc::new(YtDlpResolver::new(binaries.clone(), auth.clone()));
        let cache = Arc::new(AudioCache::new(&app_data_dir)?);
        let audio = Arc::new(AudioEngine::new(initial_settings.audio.clone()));
        let smtc = Arc::new(SmtcController::new_inactive(initial_settings.media_keys_enabled));
        let discord = Arc::new(DiscordRpc::new(initial_settings.discord_rpc_enabled));
        let sponsorblock = Arc::new(SponsorBlockClient::new()?);
        let scrobbler = Arc::new(ScrobblerAndTranslate::new()?);

        let (tx, rx) = mpsc::channel::<UiEvent>();
        let repaint_ctx: Arc<RwLock<Option<egui::Context>>> = Arc::new(RwLock::new(None));
        let main_hwnd = Arc::new(AtomicIsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));

        let tx_end = tx.clone();
        let ctx_end = repaint_ctx.clone();
        audio.set_on_track_ended(move || {
            let _ = tx_end.send(UiEvent::TrackEnded);
            if let Some(c) = ctx_end.read().unwrap().as_ref() {
                c.request_repaint();
            }
        });

        if let Some(l) = listener {
            let tx_si = tx.clone();
            let ctx_si = repaint_ctx.clone();
            let hwnd_si = main_hwnd.clone();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                for stream in l.incoming().flatten() {
                    let mut s = stream;
                    let _ = s.set_read_timeout(Some(Duration::from_millis(300)));
                    let mut buf = [0u8; 32];
                    if let Ok(n) = s.read(&mut buf) {
                        if buf[..n].starts_with(b"LIQUIDYTM_SHOW") {
                            let mut h = hwnd_si.load(Ordering::Relaxed);
                            if !is_valid_native_hwnd(h) {
                                h = find_own_main_hwnd();
                                hwnd_si.store(h, Ordering::Relaxed);
                            }
                            if is_valid_native_hwnd(h) {
                                wake_native_hwnd(h);
                                let my_pid = std::process::id();
                                let msg = format!("OK:{my_pid}:{h}\n");
                                let _ = s.write_all(msg.as_bytes());
                                let _ = s.flush();
                                let _ = tx_si.send(UiEvent::WakeMainWindow);
                                if let Some(c) = ctx_si.read().unwrap().as_ref() {
                                    c.request_repaint();
                                }
                            } else {
                                // Window is already gone — never block a new launch!
                                cleanup_single_instance();
                            }
                        }
                    }
                }
            });
        }

        // Background SMTC + Discord RPC sync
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
            sponsorblock,
            scrobbler,
            settings: Arc::new(RwLock::new(initial_settings)),
            play_generation: Arc::new(AtomicU64::new(0)),
            active_play_cancel: Arc::new(Mutex::new(None)),
            download_sem: Arc::new(tokio::sync::Semaphore::new(2)),
            active_dl_vids: Arc::new(Mutex::new(HashSet::new())),
            active_dl_cancels: Arc::new(Mutex::new(HashMap::new())),
            tx,
            rx: Mutex::new(Some(rx)),
            repaint_ctx,
            main_hwnd,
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
            // Fire scrobbler & SponsorBlock in the background so local/downloaded files NEVER wait on the internet!
            if settings.scrobble_enabled && !settings.downloads.offline_mode {
                let b_sc = Arc::clone(&backend);
                let s_sc = settings.clone();
                let t_sc = track.clone();
                backend.rt.spawn(async move {
                    b_sc.scrobbler.submit_now_playing(&s_sc, &t_sc).await;
                });
            }
            if settings.audio.sponsorblock_enabled && !settings.downloads.offline_mode && !track.video_id.starts_with("localfile_") {
                let b_sb = Arc::clone(&backend);
                let vid_sb = track.video_id.clone();
                backend.rt.spawn(async move {
                    let segs = b_sb.sponsorblock.get_segments(&vid_sb).await;
                    b_sb.emit(UiEvent::SponsorSegmentsLoaded {
                        video_id: vid_sb,
                        segments: segs,
                    });
                });
            }

            let ffmpeg_path = backend.binaries.resolve_ffmpeg();

            // 1. ALWAYS prefer downloaded / local file on disk (even when connected to the internet & even when played from YouTube playlists/Home/Search!)
            let local_file = track
                .local_path
                .as_ref()
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .or_else(|| {
                    backend
                        .db
                        .get_track(&track.video_id)
                        .ok()
                        .flatten()
                        .and_then(|t| t.local_path)
                        .map(PathBuf::from)
                        .filter(|p| p.is_file())
                });

            if let Some(local) = local_file {
                if backend.play_generation.load(Ordering::SeqCst) != gen { return; }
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

            // 2. Next, prefer cached audio on disk (0 network usage, instant start!)
            if let Some(cached) = backend.cache.cached_file_for(&track.video_id) {
                if backend.play_generation.load(Ordering::SeqCst) != gen { return; }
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

            if settings.downloads.offline_mode {
                backend.audio.set_error("Offline Mode is enabled and this song is not downloaded.".to_string());
                backend.emit(UiEvent::Toast(format!("Offline Mode: \"{}\" isn't downloaded yet", track.title)));
                return;
            }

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
                            if backend.play_generation.load(Ordering::SeqCst) != gen { return; }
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

    /// Pre-warms the next 2 tracks in the queue: resolves stream URLs for both AND pre-caches the immediate next track's audio for <100ms instant start!
    pub fn preload_upcoming(self: &Arc<Self>, video_ids: Vec<String>) {
        let valid: Vec<String> = video_ids
            .into_iter()
            .filter(|v| !v.is_empty() && !v.starts_with("localfile_") && !v.starts_with("live_"))
            .take(2)
            .collect();
        if valid.is_empty() {
            return;
        }
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let quality = b.settings.read().unwrap().audio.streaming_quality.clone();
            for (idx, vid) in valid.into_iter().enumerate() {
                let is_downloaded = b
                    .db
                    .get_track(&vid)
                    .ok()
                    .flatten()
                    .and_then(|t| t.local_path)
                    .map(|p| PathBuf::from(p).is_file())
                    .unwrap_or(false);
                if is_downloaded || b.cache.cached_file_for(&vid).is_some() {
                    continue;
                }
                let (_tx, mut rx) = tokio::sync::watch::channel(false);
                if let Ok(resolved) = b.ytdlp.resolve_audio_stream_cancellable(&vid, &quality, &mut rx).await {
                    // For the immediate next track (idx == 0), also warm its disk cache so Next / gapless starts instantly!
                    if idx == 0 {
                        let max_mb = b.settings.read().unwrap().downloads.max_cache_mb;
                        let _ = b
                            .cache
                            .download_full_ranged(
                                &vid,
                                &resolved.ext,
                                &resolved.url,
                                &resolved.http_headers,
                                b.auth.cookie_header(),
                                max_mb,
                            )
                            .await;
                    }
                }
            }
        });
    }

    /// Computes a 120-bar SoundCloud-style waveform peak profile in the background once the track file is local/cached.
    pub fn fetch_waveform(self: &Arc<Self>, track: Track) {
        if track.video_id.starts_with("live_") {
            return;
        }
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let Some(ffmpeg) = b.binaries.resolve_ffmpeg() else { return; };
            // Wait up to 8s for progressive caching to finish on newly streamed tracks
            let mut file_path = track
                .local_path
                .as_ref()
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .or_else(|| {
                    b.db.get_track(&track.video_id)
                        .ok()
                        .flatten()
                        .and_then(|t| t.local_path)
                        .map(PathBuf::from)
                        .filter(|p| p.is_file())
                })
                .or_else(|| b.cache.cached_file_for(&track.video_id));
            if file_path.is_none() {
                for _ in 0..8 {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    file_path = b.cache.cached_file_for(&track.video_id);
                    if file_path.is_some() {
                        break;
                    }
                }
            }
            let Some(path) = file_path else { return; };
            let vid = track.video_id.clone();
            let audio = b.audio.clone();
            if let Ok(Ok(peaks)) = tokio::task::spawn_blocking(move || audio.compute_waveform_peaks(&vid, &path, &ffmpeg)).await {
                if !peaks.is_empty() {
                    b.emit(UiEvent::WaveformLoaded { video_id: track.video_id, peaks });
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
                    Ok((u, _)) => u,
                    Err(e) => {
                        backend.audio.set_error(e.to_string());
                        backend.emit(UiEvent::Toast(format!("Radio resolve error: {e}")));
                        return;
                    }
                }
            } else {
                station.url.clone()
            };
            if backend.play_generation.load(Ordering::SeqCst) != gen { return; }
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
            b.emit(UiEvent::SearchLoaded(res));
        });
    }

    pub fn fetch_suggestions(self: &Arc<Self>, query: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            if let Ok(list) = b.innertube.get_search_suggestions(&query).await {
                b.emit(UiEvent::SuggestionsLoaded(list));
            }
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
            b.emit(UiEvent::PlaylistLoaded(res));
        });
    }

    pub fn fetch_artist(self: &Arc<Self>, browse_id: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = b.innertube.get_artist(&browse_id).await.map_err(|e| e.to_string());
            b.emit(UiEvent::ArtistLoaded(res));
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

    pub fn translate_lyrics(self: &Arc<Self>, cache_key: String, lines: Vec<String>, target_lang: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            match b.scrobbler.translate_lines(&cache_key, &lines, &target_lang).await {
                Ok(out) => b.emit(UiEvent::TranslatedLyrics(out)),
                Err(e) => b.emit(UiEvent::Toast(format!("Translation failed: {e}"))),
            }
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

    pub fn add_to_remote_playlist(self: &Arc<Self>, playlist_id: String, playlist_title: String, video_id: String) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let clean_id = playlist_id.strip_prefix("VL").unwrap_or(&playlist_id);
            match b.innertube.add_to_remote_playlist(clean_id, &video_id).await {
                Ok(()) => {
                    b.emit(UiEvent::Toast(format!("Added to YouTube playlist \"{playlist_title}\"")));
                    b.fetch_libraries();
                }
                Err(e) => b.emit(UiEvent::Toast(format!("Could not add to \"{playlist_title}\": {e}"))),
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

    pub fn subscribe_artist(self: &Arc<Self>, channel_id: String, subscribe: bool) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            match b.innertube.set_artist_subscription(&channel_id, subscribe).await {
                Ok(()) => b.emit(UiEvent::Toast(if subscribe { "Subscribed to artist" } else { "Unsubscribed" }.to_string())),
                Err(e) => b.emit(UiEvent::Toast(format!("Subscription error: {e}"))),
            }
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
                if out.len() >= target { break; }
                if discovery_pct >= 50 {
                    if let Some(t) = discovery.get(i) { if used.insert(t.video_id.clone()) { out.push(t.clone()); } }
                    if let Some(t) = pool.get(i) { if used.insert(t.video_id.clone()) { out.push(t.clone()); } }
                } else {
                    if let Some(t) = pool.get(i) { if used.insert(t.video_id.clone()) { out.push(t.clone()); } }
                    if let Some(t) = discovery.get(i) { if used.insert(t.video_id.clone()) { out.push(t.clone()); } }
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
        self.enqueue_download_inner(track, false);
    }

    fn enqueue_download_inner(self: &Arc<Self>, track: Track, silent: bool) {
        if track.video_id.starts_with("localfile_") || track.video_id.starts_with("live_") {
            return;
        }
        // Skip if already downloaded on disk or already queued/downloading
        if let Some(local) = self.db.get_track(&track.video_id).ok().flatten().and_then(|t| t.local_path) {
            if PathBuf::from(&local).is_file() {
                if !silent {
                    self.emit(UiEvent::Toast(format!("\"{}\" is already downloaded!", track.title)));
                }
                return;
            }
        }
        {
            let mut active = self.active_dl_vids.lock().unwrap();
            if !active.insert(track.video_id.clone()) {
                if !silent {
                    self.emit(UiEvent::Toast(format!("\"{}\" is already downloading…", track.title)));
                }
                return;
            }
        }

        let id = format!("dl_{}", uuid::Uuid::new_v4().simple());
        let (cancel_tx, mut cancel_rx) = tokio::sync::watch::channel(false);
        self.active_dl_cancels
            .lock()
            .unwrap()
            .insert(id.clone(), (track.video_id.clone(), cancel_tx));

        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let settings = b.settings.read().unwrap().clone();
            let _ = b.db.upsert_track(&track);
            let mut item = DownloadItem {
                id: id.clone(),
                video_id: track.video_id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                thumbnail: track.thumbnail.clone(),
                duration_secs: track.duration_secs,
                status: "queued".to_string(),
                progress: 0.0,
                speed: String::new(),
                eta: String::new(),
                format: settings.downloads.format.clone(),
                file_path: None,
                error: None,
                created_at: chrono::Utc::now().timestamp(),
            };
            if *cancel_rx.borrow() {
                b.active_dl_vids.lock().unwrap().remove(&track.video_id);
                b.active_dl_cancels.lock().unwrap().remove(&id);
                return;
            }
            let _ = b.db.upsert_download(&item);
            b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
            if !silent {
                b.emit(UiEvent::Toast(format!("Queued download: \"{}\"", track.title)));
            }

            // Throttle to max 2 parallel downloads, and abort IMMEDIATELY if cancelled while queued!
            let _permit = tokio::select! {
                res = b.download_sem.acquire() => match res {
                    Ok(p) => p,
                    Err(_) => {
                        b.active_dl_vids.lock().unwrap().remove(&track.video_id);
                        b.active_dl_cancels.lock().unwrap().remove(&id);
                        return;
                    }
                },
                _ = async {
                    while !*cancel_rx.borrow() {
                        if cancel_rx.changed().await.is_err() {
                            std::future::pending::<()>().await;
                        }
                    }
                } => {
                    let _ = b.db.delete_download(&id);
                    b.active_dl_vids.lock().unwrap().remove(&track.video_id);
                    b.active_dl_cancels.lock().unwrap().remove(&id);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                    return;
                }
            };

            if *cancel_rx.borrow() {
                let _ = b.db.delete_download(&id);
                b.active_dl_vids.lock().unwrap().remove(&track.video_id);
                b.active_dl_cancels.lock().unwrap().remove(&id);
                b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                return;
            }

            item.status = "downloading".to_string();
            item.progress = 0.0;
            item.speed.clear();
            item.eta.clear();
            let _ = b.db.upsert_download(&item);
            b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));

            let dir = if settings.downloads.directory.trim().is_empty() {
                dirs::audio_dir().unwrap_or_else(|| PathBuf::from(".")).join("LiquidYTM")
            } else {
                PathBuf::from(&settings.downloads.directory)
            };
            let _ = std::fs::create_dir_all(&dir);
            let mut last_emit = std::time::Instant::now() - Duration::from_secs(1);
            let b_prog = Arc::clone(&b);
            let id_prog = id.clone();
            match b
                .ytdlp
                .download_to_cache_cancellable(
                    &track.video_id,
                    &settings.audio.streaming_quality,
                    &dir,
                    &mut cancel_rx,
                    |pct, speed, eta| {
                        if last_emit.elapsed() >= Duration::from_millis(180) || pct >= 99.0 {
                            last_emit = std::time::Instant::now();
                            b_prog.emit(UiEvent::DownloadProgress {
                                id: id_prog.clone(),
                                progress: pct,
                                speed,
                                eta,
                            });
                        }
                    },
                )
                .await
            {
                Ok(path) => {
                    item.status = "completed".to_string();
                    item.progress = 100.0;
                    item.file_path = Some(path.to_string_lossy().to_string());
                    let _ = b.db.upsert_download(&item);
                    let _ = b.db.mark_track_downloaded(&track.video_id, &path.to_string_lossy(), None, None);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                    if !silent {
                        b.emit(UiEvent::Toast(format!("Downloaded \"{}\"", track.title)));
                    }
                }
                Err(_) if *cancel_rx.borrow() => {
                    let _ = b.db.delete_download(&id);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                }
                Err(e) => {
                    item.status = "failed".to_string();
                    item.error = Some(e.to_string());
                    let _ = b.db.upsert_download(&item);
                    b.emit(UiEvent::DownloadsLoaded(b.db.list_downloads().unwrap_or_default()));
                    if !silent {
                        b.emit(UiEvent::Toast(format!("Download failed: {e}")));
                    }
                }
            }
            b.active_dl_vids.lock().unwrap().remove(&track.video_id);
            b.active_dl_cancels.lock().unwrap().remove(&id);
        });
    }

    /// Cancels a single queued or active download immediately (kills its yt-dlp process tree cleanly).
    pub fn cancel_download(self: &Arc<Self>, id: String) {
        if let Some((vid, tx)) = self.active_dl_cancels.lock().unwrap().remove(&id) {
            let _ = tx.send(true);
            self.active_dl_vids.lock().unwrap().remove(&vid);
        }
        let _ = self.db.delete_download(&id);
        self.emit(UiEvent::DownloadsLoaded(self.db.list_downloads().unwrap_or_default()));
        self.emit(UiEvent::Toast("Download cancelled".to_string()));
    }

    /// Cancels ALL active and queued downloads immediately!
    pub fn cancel_all_downloads(self: &Arc<Self>) {
        let entries: Vec<(String, String, tokio::sync::watch::Sender<bool>)> = {
            let mut map = self.active_dl_cancels.lock().unwrap();
            map.drain().map(|(id, (vid, tx))| (id, vid, tx)).collect()
        };
        let mut count = 0usize;
        {
            let mut vids = self.active_dl_vids.lock().unwrap();
            for (id, vid, tx) in entries {
                let _ = tx.send(true);
                vids.remove(&vid);
                let _ = self.db.delete_download(&id);
                count += 1;
            }
        }
        // Also clear any queued/downloading rows in DB
        if let Ok(all) = self.db.list_downloads() {
            for dl in all {
                if dl.status == "queued" || dl.status == "downloading" {
                    let _ = self.db.delete_download(&dl.id);
                    count = count.max(1);
                }
            }
        }
        self.emit(UiEvent::DownloadsLoaded(self.db.list_downloads().unwrap_or_default()));
        if count > 0 {
            self.emit(UiEvent::Toast(format!("Cancelled {count} download(s)")));
        }
    }

    /// Removes a completed/failed history row from the Downloads list (keeps the audio file on disk).
    pub fn remove_download_entry(self: &Arc<Self>, id: String) {
        let _ = self.db.delete_download(&id);
        self.emit(UiEvent::DownloadsLoaded(self.db.list_downloads().unwrap_or_default()));
    }

    /// Queues every un-downloaded song in `tracks` cleanly (deduplicated & semaphore-throttled).
    pub fn enqueue_playlist_downloads(self: &Arc<Self>, playlist_title: String, tracks: Vec<Track>) {
        let mut queued = 0usize;
        for tr in tracks {
            if tr.video_id.starts_with("localfile_") || tr.video_id.starts_with("live_") {
                continue;
            }
            let already_dl = self
                .db
                .get_track(&tr.video_id)
                .ok()
                .flatten()
                .and_then(|t| t.local_path)
                .map(|p| PathBuf::from(p).is_file())
                .unwrap_or(false);
            if !already_dl {
                self.enqueue_download_inner(tr, true);
                queued += 1;
            }
        }
        if queued > 0 {
            self.emit(UiEvent::Toast(format!("Auto-downloading {queued} new song(s) from \"{playlist_title}\"")));
        } else {
            self.emit(UiEvent::Toast(format!("All songs in \"{playlist_title}\" are already downloaded!")));
        }
    }

    /// Background Smart Offline Sync: checks all playlists marked for Auto-Download and downloads any missing tracks!
    pub fn sync_smart_playlists(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let (enabled, ids) = {
                let s = b.settings.read().unwrap();
                (s.downloads.smart_downloads, s.downloads.smart_playlist_ids.clone())
            };
            if !enabled || ids.is_empty() {
                return;
            }
            for id in ids {
                let detail = if id.starts_with("local_") {
                    b.db.get_local_playlist_tracks(&id).ok().map(|(title, _, tracks)| (title, tracks))
                } else if id == "LM" || id == "VLLM" {
                    b.innertube.get_liked_songs().await.ok().map(|d| (d.title, d.tracks))
                } else {
                    b.innertube.get_playlist(&id).await.ok().map(|d| (d.title, d.tracks))
                };
                if let Some((title, tracks)) = detail {
                    b.enqueue_playlist_downloads(title, tracks);
                }
            }
        });
    }

    pub fn export_ab_clip(self: &Arc<Self>, track: Track, start_ms: u64, end_ms: u64, output_path: PathBuf) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let Some(ffmpeg) = b.binaries.resolve_ffmpeg() else {
                b.emit(UiEvent::Toast("ffmpeg not found for clip export".to_string()));
                return;
            };
            let src = track
                .local_path
                .as_ref()
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .or_else(|| b.cache.cached_file_for(&track.video_id));
            let Some(input_path) = src else {
                b.emit(UiEvent::Toast("Wait a few seconds for the track to finish caching before exporting".to_string()));
                return;
            };
            let settings = b.settings.read().unwrap().audio.clone();
            let ext = output_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("mp3")
                .to_lowercase();
            b.emit(UiEvent::Toast("Exporting A-B clip with active FX...".to_string()));
            match crate::audio::export_ab_clip(
                &ffmpeg,
                &input_path,
                &output_path,
                start_ms,
                end_ms,
                &ext,
                settings.playback_speed,
                settings.preserve_pitch,
                settings.pitch_semitones,
                settings.fx.vocal_remover,
            ) {
                Ok(saved) => b.emit(UiEvent::Toast(format!("Saved clip: {saved}"))),
                Err(e) => b.emit(UiEvent::Toast(format!("Clip export failed: {e}"))),
            }
        });
    }

    pub fn update_ytdlp(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            match b.binaries.update_ytdlp().await {
                Ok(msg) => {
                    b.emit(UiEvent::Toast(msg));
                    b.emit(UiEvent::BinariesLoaded(b.binaries.status().await));
                }
                Err(e) => b.emit(UiEvent::Toast(format!("yt-dlp update failed: {e}"))),
            }
        });
    }

    pub fn check_updates(self: &Arc<Self>) {
        let b = Arc::clone(self);
        self.rt.spawn(async move {
            let res = crate::integrations::check_github_update().await.map_err(|e| e.to_string());
            b.emit(UiEvent::UpdateChecked(res));
        });
    }

    pub fn load_pinned(&self) -> Vec<PinnedItem> {
        self.db.load_kv("pinned_items").ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save_pinned(&self, items: &[PinnedItem]) {
        if let Ok(json) = serde_json::to_string(items) {
            let _ = self.db.save_kv("pinned_items", &json);
        }
    }

    pub fn load_session(&self) -> Option<SavedSessionState> {
        self.db.load_kv("session_state").ok().flatten().and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn save_session(&self, sess: &SavedSessionState) {
        if let Ok(json) = serde_json::to_string(sess) {
            let _ = self.db.save_kv("session_state", &json);
        }
    }

    pub fn load_custom_radio(&self) -> Vec<RadioStation> {
        self.db.load_kv("custom_radio_stations").ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save_custom_radio(&self, stations: &[RadioStation]) {
        if let Ok(json) = serde_json::to_string(stations) {
            let _ = self.db.save_kv("custom_radio_stations", &json);
        }
    }

    pub fn list_saved_queues(&self) -> Vec<SavedQueueSnapshot> {
        self.db.list_saved_queues().unwrap_or_default()
    }
}

fn apply_custom_order(tracks: &mut Vec<Track>, order: &[String]) {
    let pos: HashMap<&str, usize> = order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    tracks.sort_by_key(|t| pos.get(t.video_id.as_str()).copied().unwrap_or(usize::MAX));
}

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
            if !auto_pause && !auto_resume { continue; }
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
