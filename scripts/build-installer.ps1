<#
.SYNOPSIS
  Builds the signed ChuweyDesk Windows installer for your server.

.EXAMPLE
  .\scripts\build-installer.ps1
  .\scripts\build-installer.ps1 -ServerUrl https://chuweydesk.chuweydev.io

.NOTES
  - The server address is baked into the app; every copy installed from this installer
    connects to it. Use the HTTPS address of the server from DEPLOYMENT.md.
  - Update signing uses the private key at %USERPROFILE%\.tauri\chuweydesk-updater.key
    (never in the repository). If the key has a password, you are asked for it.
#>
param(
    [string]$ServerUrl = 'https://chuweydesk.chuweydev.io',
    [string]$KeyPath = "$env:USERPROFILE\.tauri\chuweydesk-updater.key",
    [switch]$NoKeyPassword
)
$ErrorActionPreference = 'Stop'

$uri = [Uri]$ServerUrl
if ($uri.Scheme -ne 'https' -or $uri.AbsolutePath -ne '/' -or $uri.Query) {
    throw "ServerUrl must be an https:// address with no path, e.g. https://chuweydesk.chuweydev.io"
}
if (-not (Test-Path $KeyPath)) { throw "Update signing key not found at $KeyPath (see DEVELOPMENT.md, Releasing)." }

# Fail early if the server isn't reachable: an installer pointing at a dead address
# would install fine and then stay offline.
try {
    $up = Invoke-WebRequest "$($uri.GetLeftPart('Authority'))/up" -UseBasicParsing -TimeoutSec 15
    Write-Host "Server check: $($up.StatusCode) from $($uri.Host)"
} catch {
    throw "Could not reach $($uri.GetLeftPart('Authority'))/up ($($_.Exception.Message)). Deploy the server first (DEPLOYMENT.md)."
}

$desktop = Join-Path $PSScriptRoot '..\apps\desktop' | Resolve-Path
Push-Location $desktop
try {
    $env:CHUWEYDESK_SERVER_URL = $uri.GetLeftPart('Authority')
    $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw $KeyPath
    if ($NoKeyPassword) {
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
    } elseif (-not (Test-Path Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD)) {
        $secure = Read-Host -AsSecureString "Signing key password (press Enter if it has none)"
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR([Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure))
    }
    pnpm tauri build
    if ($LASTEXITCODE -ne 0) { throw "pnpm tauri build failed ($LASTEXITCODE)" }
} finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD, Env:CHUWEYDESK_SERVER_URL -ErrorAction SilentlyContinue
    Pop-Location
}

$version = (Get-Content (Join-Path $desktop 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$installer = Join-Path $desktop "src-tauri\target\release\bundle\nsis\ChuweyDesk_${version}_x64-setup.exe"
$hash = (Get-FileHash $installer -Algorithm SHA256).Hash

# Sync the newly built installer + signature into backend/releases so Docker deploys
# immediately serve the latest Windows installer on /download/windows.
$releasesDir = Join-Path $PSScriptRoot '..\backend\releases'
New-Item -ItemType Directory -Force -Path $releasesDir | Out-Null
Get-ChildItem $releasesDir -Filter '*.exe*' | Remove-Item -Force
$fileName = Split-Path $installer -Leaf
Copy-Item $installer (Join-Path $releasesDir $fileName) -Force
Copy-Item "${installer}.sig" (Join-Path $releasesDir "${fileName}.sig") -Force
$sigText = (Get-Content -Raw "${installer}.sig").Trim()
$manifest = @{
    version   = $version
    notes     = "ChuweyDesk v$version for Windows"
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss+00:00')
    platforms = @{
        'windows-x86_64' = @{
            file      = $fileName
            signature = $sigText
        }
    }
} | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText((Join-Path (Resolve-Path $releasesDir) 'manifest.json'), $manifest)

Write-Host ""
Write-Host "Installer : $installer"
Write-Host "Bundled   : $(Join-Path (Resolve-Path $releasesDir) $fileName)"
Write-Host "SHA-256   : $hash"
Write-Host "Server    : $($uri.GetLeftPart('Authority'))"
