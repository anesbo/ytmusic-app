# Launches LiquidYTM (100% Pure-Rust Native GPU App) with the 64-bit MinGW toolchain prioritized on PATH.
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

cargo run --release
