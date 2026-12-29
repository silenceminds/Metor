# Metor 2 One-Line Installer for Windows (PowerShell)
# Usage:
#   irm https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.ps1 | iex

$ErrorActionPreference = "Stop"

$Repo = "silenceminds/Metor"
$InstallDir = Join-Path $env:USERPROFILE ".metor\bin"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

Write-Host ""
Write-Host "  m  Installing Metor 2 (forge / metor)..." -ForegroundColor DarkYellow
Write-Host "     Target: $InstallDir" -ForegroundColor Gray
Write-Host ""

$Installed = $false

# 1. Try downloading the latest prebuilt Windows binary from GitHub Releases
try {
    $ReleaseApi = "https://api.github.com/repos/$Repo/releases/latest"
    $Release = Invoke-RestMethod -Uri $ReleaseApi -Headers @{ "User-Agent" = "metor-installer" } -ErrorAction Stop
    $Asset = $Release.assets | Where-Object { $_.name -match "windows.*\.zip$" } | Select-Object -First 1
    if ($Asset) {
        $ZipPath = Join-Path $env:TEMP "metor-release.zip"
        $ExtractDir = Join-Path $env:TEMP "metor-extract"
        Write-Host "  -> Downloading $($Asset.name) ($($Release.tag_name))..." -ForegroundColor Cyan
        Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $ZipPath -UseBasicParsing
        if (Test-Path $ExtractDir) { Remove-Item -Recurse -Force $ExtractDir }
        Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force

        $Exe = Get-ChildItem -Path $ExtractDir -Recurse -Filter "metor.exe" | Select-Object -First 1
        if ($Exe) {
            Copy-Item $Exe.FullName (Join-Path $InstallDir "metor.exe") -Force
            Copy-Item $Exe.FullName (Join-Path $InstallDir "forge.exe") -Force
            $Installed = $true
        }
        Remove-Item -Force $ZipPath -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force $ExtractDir -ErrorAction SilentlyContinue
    }
} catch {
    Write-Host "  -> No prebuilt release found yet; falling back to Cargo install..." -ForegroundColor Yellow
}

# 2. Fallback: build & install directly via Cargo (no manual git clone needed)
if (-not $Installed) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Host "  [ERROR] Cargo (Rust) is required to build Metor 2 from source." -ForegroundColor Red
        Write-Host "  Install Rust first from https://rustup.rs and re-run this installer." -ForegroundColor Yellow
        exit 1
    }
    Write-Host "  -> Installing via cargo install --git https://github.com/$Repo.git ..." -ForegroundColor Cyan
    cargo install --git "https://github.com/$Repo.git" --force
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [ERROR] cargo install failed." -ForegroundColor Red
        exit 1
    }
    $CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    $BuiltExe = Join-Path $CargoBin "metor.exe"
    if (Test-Path $BuiltExe) {
        Copy-Item $BuiltExe (Join-Path $InstallDir "metor.exe") -Force
        Copy-Item $BuiltExe (Join-Path $InstallDir "forge.exe") -Force
        $Installed = $true
    }
}

# 3. Add ~/.metor/bin to user PATH if not already present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $UserPath) { $UserPath = "" }
if (($UserPath -split ";") -notcontains $InstallDir) {
    $NewPath = if ($UserPath.TrimEnd(";") -eq "") { $InstallDir } else { "$($UserPath.TrimEnd(';'));$InstallDir" }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    $env:Path = "$env:Path;$InstallDir"
    Write-Host "  -> Added $InstallDir to your user PATH." -ForegroundColor Green
}

Write-Host ""
Write-Host "  Metor 2 is installed!" -ForegroundColor Green
Write-Host "  Restart your terminal, then run:" -ForegroundColor White
Write-Host "    forge doctor" -ForegroundColor DarkYellow
Write-Host "    forge new my_server" -ForegroundColor DarkYellow
Write-Host "    forge std" -ForegroundColor DarkYellow
Write-Host ""
