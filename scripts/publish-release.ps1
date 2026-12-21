<#
.SYNOPSIS
  Uploads the signed Windows installer (.exe + .sig) to your Ubuntu server and
  publishes it so https://chuweydesk.chuweydev.io/download/windows and in-app
  auto-updates immediately serve it.

.EXAMPLE
  .\scripts\publish-release.ps1 -SshHost root@203.0.113.10
  .\scripts\publish-release.ps1 -SshHost ubuntu@chuweydesk.chuweydev.io -RemoteDeployDir ~/chuweydesk/deploy -Notes "Added system tray unattended mode"
#>
param(
    [Parameter(Mandatory = $true)][string]$SshHost,
    [string]$RemoteDeployDir = '~/chuweydesk/deploy',
    [string]$Notes = 'Windows release'
)
$ErrorActionPreference = 'Stop'

$desktop = Join-Path $PSScriptRoot '..\apps\desktop' | Resolve-Path
$version = (Get-Content (Join-Path $desktop 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$installer = Join-Path $desktop "src-tauri\target\release\bundle\nsis\ChuweyDesk_${version}_x64-setup.exe"
$sig = "${installer}.sig"

if (-not (Test-Path $installer) -or -not (Test-Path $sig)) {
    throw "Installer or .sig not found at $installer. Build it first with .\scripts\build-installer.ps1"
}

$fileName = Split-Path $installer -Leaf
Write-Host "Uploading $fileName and $fileName.sig to ${SshHost}:/tmp/ ..."
scp $installer $sig "${SshHost}:/tmp/"
if ($LASTEXITCODE -ne 0) { throw "scp failed ($LASTEXITCODE)" }

$remoteCmd = @"
set -eu
cd $RemoteDeployDir
docker compose cp /tmp/$fileName web:/tmp/
docker compose cp /tmp/$fileName.sig web:/tmp/
docker compose exec -T web php artisan releases:publish $version /tmp/$fileName --notes "$Notes"
rm -f /tmp/$fileName /tmp/$fileName.sig
"@ -replace "`r`n", "`n"

Write-Host "Publishing v$version inside the web container ..."
ssh $SshHost $remoteCmd
if ($LASTEXITCODE -ne 0) { throw "Remote publish failed ($LASTEXITCODE)" }

Write-Host ""
Write-Host "Published v$version! Download URL: https://chuweydesk.chuweydev.io/download/windows"
