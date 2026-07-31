# fix-windows-server.ps1
# ==========================================
# Mesa Software OpenGL Installer for
# Headless Windows Server (egui / eframe)
# ==========================================
# الاستخدام: يُشغَّل من داخل مجلد التطبيق
#   powershell -ExecutionPolicy Bypass -File .\fix-windows-server.ps1
# ==========================================

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$appDir   = $PSScriptRoot
$destDll  = Join-Path $appDir "opengl32.dll"
$tempDir  = Join-Path $env:TEMP "mesa_install_$(Get-Random)"

Write-Host ""
Write-Host "========================================================" -ForegroundColor Cyan
Write-Host "  Mesa Software OpenGL Installer for Windows Server     " -ForegroundColor Cyan
Write-Host "  (Enables egui GUI on headless / RDP-only servers)     " -ForegroundColor Cyan
Write-Host "========================================================" -ForegroundColor Cyan
Write-Host ""

# ─── 0. هل الملف موجود بالفعل؟ ────────────────────────────────────────────────
if (Test-Path $destDll) {
    Write-Host "✅ opengl32.dll already present in:" -ForegroundColor Green
    Write-Host "   $destDll" -ForegroundColor Green
    Write-Host ""
    Write-Host "Nothing to do. Run the application now." -ForegroundColor Green
    Exit 0
}

# ─── 1. إنشاء مجلد مؤقت ────────────────────────────────────────────────────────
New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
Write-Host "Temp directory: $tempDir" -ForegroundColor DarkGray

# ─── مساعد: تنزيل ملف مع شريط تقدم ────────────────────────────────────────────
function Download-File {
    param([string]$Url, [string]$OutPath, [string]$Label)
    Write-Host "⬇  Downloading $Label ..." -ForegroundColor Yellow
    Write-Host "   $Url" -ForegroundColor DarkGray
    $wc = New-Object System.Net.WebClient
    $wc.Headers.Add("User-Agent", "Mozilla/5.0")
    $wc.DownloadFile($Url, $OutPath)
    $sizeMb = [math]::Round((Get-Item $OutPath).Length / 1MB, 1)
    Write-Host "   ✅ Downloaded (${sizeMb} MB)" -ForegroundColor Green
}

# ─── 2. تنزيل 7zr.exe (الأداة المدمجة لفك .7z — بدون تثبيت) ──────────────────
$7zrPath = Join-Path $tempDir "7zr.exe"
$7zrUrl  = "https://www.7-zip.org/a/7zr.exe"

try {
    Download-File -Url $7zrUrl -OutPath $7zrPath -Label "7zr.exe (7-Zip standalone)"
} catch {
    Write-Host "⚠️ Could not download 7zr.exe: $_" -ForegroundColor Red
    # Fallback: إذا كان 7-Zip مثبتاً مسبقاً (PS5.1 compatible)
    $7zFound = Get-Command "7z" -ErrorAction SilentlyContinue
    if ($7zFound) {
        $7zrPath = $7zFound.Source
    } else {
        Write-Host "❌ No 7-Zip found. Please install 7-Zip manually or re-run with internet access." -ForegroundColor Red
        Remove-Item $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        Exit 1
    }
}


# ─── 3. تنزيل حزمة Mesa Mini (تحتوي opengl32.dll فقط) ──────────────────────────
$mesaVersion  = "25.1.2"
$mesaArchive  = Join-Path $tempDir "mesa-mini.7z"
$mesaUrl      = "https://github.com/pal1000/mesa-dist-win/releases/download/$mesaVersion/mesa3d-$mesaVersion-release-msvc.7z"

# Fallback URL (نسخة أقدم مضمونة التوافق)
$mesaUrlAlt   = "https://github.com/pal1000/mesa-dist-win/releases/download/24.3.4/mesa3d-24.3.4-release-msvc.7z"

try {
    Download-File -Url $mesaUrl -OutPath $mesaArchive -Label "Mesa3D $mesaVersion (msvc build)"
} catch {
    Write-Host "⚠️ Latest Mesa not available, trying fallback (24.3.4)..." -ForegroundColor Yellow
    try {
        Download-File -Url $mesaUrlAlt -OutPath $mesaArchive -Label "Mesa3D 24.3.4 (fallback)"
    } catch {
        Write-Host "❌ Failed to download Mesa: $_" -ForegroundColor Red
        Remove-Item $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        Exit 1
    }
}

# ─── 4. فك الضغط — نريد فقط x64\opengl32.dll ─────────────────────────────────
Write-Host ""
Write-Host "📦 Extracting opengl32.dll from archive..." -ForegroundColor Yellow

# نجرب المسار المحتمل داخل الأرشيف
$possiblePaths = @(
    "x64\opengl32.dll",
    "x64/opengl32.dll",
    "opengl32.dll"
)

$extracted = $false
foreach ($internalPath in $possiblePaths) {
    try {
        $result = & $7zrPath e $mesaArchive $internalPath -o"$tempDir" -y 2>&1
        $candidate = Join-Path $tempDir "opengl32.dll"
        if (Test-Path $candidate) {
            Copy-Item $candidate $destDll -Force
            $extracted = $true
            Write-Host "   ✅ Extracted from: $internalPath" -ForegroundColor Green
            break
        }
    } catch { }
}

# إذا فشلت المسارات المعروفة، استخرج الكل وابحث
if (-not $extracted) {
    Write-Host "   Trying full extraction to find opengl32.dll..." -ForegroundColor Yellow
    & $7zrPath x $mesaArchive -o"$tempDir\full" -y | Out-Null
    $found = Get-ChildItem -Path "$tempDir\full" -Filter "opengl32.dll" -Recurse |
             Where-Object { $_.DirectoryName -like "*x64*" } |
             Select-Object -First 1

    if (-not $found) {
        $found = Get-ChildItem -Path "$tempDir\full" -Filter "opengl32.dll" -Recurse |
                 Select-Object -First 1
    }

    if ($found) {
        Copy-Item $found.FullName $destDll -Force
        $extracted = $true
        Write-Host "   ✅ Found at: $($found.FullName)" -ForegroundColor Green
    }
}

# ─── 5. تنظيف المؤقت ───────────────────────────────────────────────────────────
Remove-Item $tempDir -Recurse -Force -ErrorAction SilentlyContinue

# ─── 6. التحقق النهائي ─────────────────────────────────────────────────────────
Write-Host ""
if ((Test-Path $destDll) -and $extracted) {
    $sizeMb = [math]::Round((Get-Item $destDll).Length / 1MB, 1)
    Write-Host "========================================================" -ForegroundColor Green
    Write-Host "  ✅ Mesa Software OpenGL installed successfully!       " -ForegroundColor Green
    Write-Host "     opengl32.dll (${sizeMb} MB) → $destDll" -ForegroundColor Green
    Write-Host "========================================================" -ForegroundColor Green
    Write-Host ""
    Write-Host "Now run your application:" -ForegroundColor Cyan
    Write-Host "   .\java-server-manager.exe" -ForegroundColor White
    Write-Host ""
    Write-Host "The GUI will now render using Mesa Software OpenGL 3.3+" -ForegroundColor DarkGray
    Exit 0
} else {
    Write-Host "========================================================" -ForegroundColor Red
    Write-Host "  ❌ Installation failed.                               " -ForegroundColor Red
    Write-Host "========================================================" -ForegroundColor Red
    Write-Host ""
    Write-Host "Manual fix steps:" -ForegroundColor Yellow
    Write-Host "  1. Go to: https://github.com/pal1000/mesa-dist-win/releases" -ForegroundColor White
    Write-Host "  2. Download: mesa3d-X.X.X-release-msvc.7z" -ForegroundColor White
    Write-Host "  3. Extract x64\opengl32.dll next to java-server-manager.exe" -ForegroundColor White
    Exit 1
}
