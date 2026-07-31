# fix-windows-server.ps1
# Automates downloading Mesa Software OpenGL 4.6 (opengl32.dll) for Windows Server / Headless VPS
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  Fixing Windows Server OpenGL 2.0+ (Mesa Software GL)    " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

$destDll = Join-Path $PSScriptRoot "opengl32.dll"

if (Test-Path $destDll) {
    Write-Host "✅ opengl32.dll is already present in application folder!" -ForegroundColor Green
    Exit 0
}

Write-Host "Downloading Mesa Software OpenGL 4.6 (opengl32.dll)..." -ForegroundColor Yellow

$downloadUrl = "https://raw.githubusercontent.com/zrxsa/java-server-manager/main/bin/opengl32.dll"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

try {
    Invoke-WebRequest -Uri $downloadUrl -OutFile $destDll -ErrorAction Stop
    Write-Host "✅ opengl32.dll installed successfully!" -ForegroundColor Green
} catch {
    Write-Host "⚠️ Downloading from alternative Mesa release..." -ForegroundColor Yellow
    $zipUrl = "https://github.com/pal1000/mesa-dist-win/releases/download/v24.1.7/mesa-mini-24.1.7-x64.7z"
    $archivePath = Join-Path $PSScriptRoot "mesa.7z"
    Invoke-WebRequest -Uri $zipUrl -OutFile $archivePath
    if (Get-Command "7z" -ErrorAction SilentlyContinue) {
        & 7z e $archivePath opengl32.dll -y
    } else {
        tar -xf $archivePath opengl32.dll
    }
    Remove-Item $archivePath -ErrorAction SilentlyContinue
}

if (Test-Path $destDll) {
    Write-Host "✅ Mesa Software OpenGL 4.6 installed successfully to $destDll!" -ForegroundColor Green
    Write-Host "Now run: cargo run --release" -ForegroundColor Green
} else {
    Write-Host "⚠️ Download incomplete. Please download opengl32.dll into this directory." -ForegroundColor Red
}
