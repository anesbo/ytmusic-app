# LiquidYTM — 100% Pure-Rust Native Audiophile YouTube Music Client

A lightweight, zero-WebView, high-resolution **YouTube Music** desktop client written **100% in Rust** (`egui`/`eframe` GPU renderer + pure-Rust audiophile DSP & playback engine + Direct InnerTube `WEB_REMIX` + `yt-dlp`/`FFmpeg` + SQLite), featuring an Apple-inspired **Liquid Glass** native UI.

---

## Architecture Highlights

- **Zero Edge WebView2 / Zero Electron / Zero JavaScript**: Single native Windows GPU executable (`dist-exe\LiquidYTM.exe`) with ~70–85 MB RAM footprint and zero `msedgewebview2.exe` child processes.
- **Native GPU Vector UI**: Custom Lucide-style GPU vector icon set (`src/icons.rs`), Windows Segoe UI typography, SDF anti-aliased rounded/circular album art textures, adaptive artwork color extraction, animated ambient mesh background, custom wallpaper support, and specular Liquid Glass panels.
- **Native Multi-Viewport Floating Modes**: OS-level **Dynamic Island** (opens on close when enabled), **Mini-Player** (Bar / Square / Pill), and **Floating Lyrics Overlay**.

## Key Features

### 1. Pure-Rust Audiophile Audio & DSP Engine
- **Pure-Rust Decoding (`symphonia`)**: Decodes Opus (WebM/Ogg), AAC (M4A), FLAC, ALAC, MP3, Vorbis, and WAV natively.
- **Direct OS Output (`cpal`)**: Hardware sample-rate matching + windowed sinc resampler + WASAPI headset unplug auto-pause.
- **Live DSP Studio**: 10-band parametric EQ + 28 AutoEQ headphone profiles, Loudness Normalization (`-14.0 LUFS` target), Spatial 8D, Bass Boost, Reverb, Nightcore / Slowed+Reverb, Vocal Remover, Pitch/Speed shift, Focus Ambience mixer (Rain/Cafe/Vinyl/Fireplace/White Noise), A-B Loop & Clip Export, and 32-band real-time FFT spectrum visualizer.

### 2. Full YouTube Music Experience
- **Views**: Home (Mood chips, Pinned Quick Launch, auto-scrolling scrollbar-free carousels, 3-column Quick Picks, Play My Taste & Vibe Mixer), Explore, Live Search + Suggestions, Library (Synced/Local Playlists, `.m3u8`/`.json` import & export, Local Music scanner, History), Artist pages, Playlist Studio, Listening Stats (Persona, KPIs, 35-day Heatmap, GPU charts), Live 24/7 Radio, Music Galaxy, Downloads, and `Ctrl+K` Command Palette.
- **Overlays**: 3-layout Now Playing (Split / Cinema / Minimal) with synced + translated lyrics, Saved Queue snapshots, Bookmarks, Ambient Lounge Mode, and Kinetic Typography Stage.
- **Integrations**: Discord Rich Presence, Windows SMTC media controls, SponsorBlock auto-skip, Last.fm / ListenBrainz scrobbling, and single-instance loopback guard.

---

## Building & Running

```powershell
# Run directly in release mode
.\run-dev.ps1

# Build standalone dist-exe\LiquidYTM.exe (debug / fast)
.\build-exe.ps1

# Build optimized release dist-exe\LiquidYTM.exe
.\build-exe.ps1 -Release
```

### Keyboard Shortcuts
- `Space` — Play / Pause
- `Left` / `Right` — Seek -5s / +5s
- `M` — Mute / Unmute
- `Ctrl + K` — Command Palette
- `Escape` — Close active overlay
