# Builds 100% Pure-Rust Native GPU LiquidYTM (ZERO Edge WebView2, ZERO Node.js, ZERO JS!)
param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_DIR = "C:\Users\anes\.cache\liquid-ytm-native-target"

$mingw64Candidates = @(
    "C:\Users\anes\winlibs\mingw64\bin",
    "C:\msys64\mingw64\bin",
    "C:\msys64\ucrt64\bin"
)

foreach ($dir in $mingw64Candidates) {
    if (Test-Path (Join-Path $dir "dlltool.exe")) {
        $env:PATH = "$dir;$env:PATH"
        break
    }
}

$profile = if ($Release) { "release" } else { "debug" }
Write-Host "Building 100% Pure-Rust Native LiquidYTM ($profile, ZERO WebView2)..." -ForegroundColor Cyan

Push-Location "native-rust"
try {
    if ($Release) {
        cargo build --release
    } else {
        cargo build
    }
} finally {
    Pop-Location
}

$outDir = Join-Path $env:CARGO_TARGET_DIR $profile
$exeSrc = Join-Path $outDir "liquid-ytm-native.exe"

if (Test-Path $exeSrc) {
    New-Item -ItemType Directory -Force -Path "dist-exe\bin" | Out-Null
    Copy-Item $exeSrc "dist-exe\LiquidYTM.exe" -Force

    # Remove WebView2Loader.dll — no longer needed!
    if (Test-Path "dist-exe\WebView2Loader.dll") {
        Remove-Item "dist-exe\WebView2Loader.dll" -Force -ErrorAction SilentlyContinue
    }

    # Keep bundled unpacked yt-dlp & ffmpeg for YouTube stream resolution
    if (Test-Path "src-tauri\vendor-bin\yt-dlp\yt-dlp.exe") {
        $ytDst = "dist-exe\bin\yt-dlp"
        if (-not (Test-Path (Join-Path $ytDst "yt-dlp.exe"))) {
            Copy-Item "src-tauri\vendor-bin\yt-dlp" $ytDst -Recurse -Force
        }
    }
    if (Test-Path "src-tauri\vendor-bin\ffmpeg.exe") {
        if (-not (Test-Path "dist-exe\bin\ffmpeg.exe")) {
            Copy-Item "src-tauri\vendor-bin\ffmpeg.exe" "dist-exe\bin\ffmpeg.exe" -Force
        }
    }

    Write-Host "Built 100% Pure-Rust LiquidYTM: dist-exe\LiquidYTM.exe (ZERO Edge WebView2!)" -ForegroundColor Green
} else {
    throw "Could not locate built liquid-ytm-native.exe in $outDir"
}
