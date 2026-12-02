# Builds the standalone Windows Setup Wizard Installer (dist-installer\LiquidYTM-Setup-0.2.0.exe)
param(
    [switch]$Rebuild
)

$ErrorActionPreference = "Stop"

if ($Rebuild -or -not (Test-Path "dist-exe\LiquidYTM.exe")) {
    Write-Host "Building LiquidYTM release binary first..." -ForegroundColor Cyan
    & ".\build-exe.ps1"
    if ($LASTEXITCODE -ne 0) { throw "Release build failed!" }
}

# Locate Inno Setup 6 compiler (ISCC.exe)
$iscc = @(
    "${env:LOCALAPPDATA}\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles}\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $iscc) {
    $cmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}

if (-not $iscc) {
    throw "Inno Setup 6 (ISCC.exe) not found. Install it with: winget install JRSoftware.InnoSetup --scope user"
}

# Generate crisp dark-studio branded wizard BMP artwork from icons\icon.png
Add-Type -AssemblyName System.Drawing
$iconPath = (Resolve-Path "icons\icon.png").Path
$srcImg = [System.Drawing.Image]::FromFile($iconPath)

try {
    # 1. Side Banner (164 x 314)
    $banner = New-Object System.Drawing.Bitmap(164, 314, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($banner)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

    $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.Point(0, 0)),
        (New-Object System.Drawing.Point(164, 314)),
        [System.Drawing.Color]::FromArgb(13, 15, 22),
        [System.Drawing.Color]::FromArgb(24, 14, 24)
    )
    $g.FillRectangle($grad, 0, 0, 164, 314)
    $grad.Dispose()

    # Crisp crimson accent strip along left edge
    $accentBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(225, 29, 72))
    $g.FillRectangle($accentBrush, 0, 0, 5, 314)

    # Centered LiquidYTM logo
    $g.DrawImage($srcImg, 34, 62, 96, 96)

    # Clean brand title & subtitle
    $titleFont = New-Object System.Drawing.Font("Segoe UI", 14, [System.Drawing.FontStyle]::Bold)
    $subFont = New-Object System.Drawing.Font("Segoe UI", 8.5, [System.Drawing.FontStyle]::Regular)
    $whiteBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(244, 244, 245))
    $mutedBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(161, 161, 170))
    $sf = New-Object System.Drawing.StringFormat
    $sf.Alignment = [System.Drawing.StringAlignment]::Center

    $g.DrawString("LiquidYTM", $titleFont, $whiteBrush, (New-Object System.Drawing.RectangleF(6, 172, 152, 28)), $sf)
    $g.DrawString("Pure-Rust Studio`nYouTube Music", $subFont, $mutedBrush, (New-Object System.Drawing.RectangleF(8, 204, 148, 38)), $sf)
    $g.DrawString("v0.2.0 • Native GPU", $subFont, $accentBrush, (New-Object System.Drawing.RectangleF(8, 276, 148, 22)), $sf)

    $banner.Save((Join-Path (Resolve-Path "installer").Path "wizard-banner.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
    $g.Dispose()
    $banner.Dispose()
    $titleFont.Dispose()
    $subFont.Dispose()
    $whiteBrush.Dispose()
    $mutedBrush.Dispose()
    $accentBrush.Dispose()
    $sf.Dispose()

    # 2. Small Top-Right Header Icon (55 x 58)
    $small = New-Object System.Drawing.Bitmap(55, 58, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $gs = [System.Drawing.Graphics]::FromImage($small)
    $gs.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $gs.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $gs.Clear([System.Drawing.Color]::FromArgb(255, 255, 255))
    $gs.DrawImage($srcImg, 5, 7, 44, 44)
    $small.Save((Join-Path (Resolve-Path "installer").Path "wizard-small.bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
    $gs.Dispose()
    $small.Dispose()
}
finally {
    $srcImg.Dispose()
}

New-Item -ItemType Directory -Force -Path "dist-installer" | Out-Null
Write-Host "Compiling Windows Setup Wizard with Inno Setup 6..." -ForegroundColor Cyan
& $iscc "installer\LiquidYTM.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed!" }

$outExe = (Resolve-Path "dist-installer\LiquidYTM-Setup-*.exe" | Select-Object -First 1).Path
$sizeMb = [math]::Round((Get-Item $outExe).Length / 1MB, 2)
Write-Host "Built Windows Installer: $outExe ($sizeMb MB)" -ForegroundColor Green
