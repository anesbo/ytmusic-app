# Builds 100% Pure-Rust Native GPU LiquidYTM (dist-exe\LiquidYTM.exe — ZERO Edge WebView2!)
param(
    [switch]$DebugBuild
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

$profile = if ($DebugBuild) { "debug" } else { "release" }
Write-Host "Building 100% Pure-Rust Native LiquidYTM ($profile, ZERO WebView2)..." -ForegroundColor Cyan

if ($DebugBuild) {
    cargo build
} else {
    cargo build --release
}

$outDir = Join-Path $env:CARGO_TARGET_DIR $profile
$exeSrc = Join-Path $outDir "liquid-ytm.exe"

if (Test-Path $exeSrc) {
    New-Item -ItemType Directory -Force -Path "dist-exe\bin" | Out-Null
    Copy-Item $exeSrc "dist-exe\LiquidYTM.exe" -Force

    # Ensure zero WebView2 DLLs exist
    if (Test-Path "dist-exe\WebView2Loader.dll") {
        Remove-Item "dist-exe\WebView2Loader.dll" -Force -ErrorAction SilentlyContinue
    }

    # Bundle unpacked yt-dlp & ffmpeg helper binaries
    if (Test-Path "vendor-bin\yt-dlp\yt-dlp.exe") {
        $ytDst = "dist-exe\bin\yt-dlp"
        if (-not (Test-Path (Join-Path $ytDst "yt-dlp.exe"))) {
            Copy-Item "vendor-bin\yt-dlp" $ytDst -Recurse -Force
        }
    }
    if (Test-Path "vendor-bin\ffmpeg.exe") {
        if (-not (Test-Path "dist-exe\bin\ffmpeg.exe")) {
            Copy-Item "vendor-bin\ffmpeg.exe" "dist-exe\bin\ffmpeg.exe" -Force
        }
    }

    Write-Host "Built 100% Pure-Rust LiquidYTM: dist-exe\LiquidYTM.exe (ZERO Edge WebView2!)" -ForegroundColor Green
} else {
    throw "Could not locate built liquid-ytm.exe in $outDir"
}
