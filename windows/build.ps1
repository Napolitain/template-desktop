#Requires -Version 7.3
<#
.SYNOPSIS
Build Template for Windows.

.DESCRIPTION
Without options, builds target\Template Dev.exe. -Dev also opens it, which
temporarily closes a running release. Setting APP_RELEASE_VERSION to
YYYY.MM.DD builds the x64 release executable target\windows\x64\Template.exe,
which Windows on Arm runs through emulation.
#>
[CmdletBinding()]
param([switch]$Dev)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path -Parent $PSScriptRoot)
# Keep outputs in this checkout even with a global Cargo target dir.
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
$target = $env:CARGO_TARGET_DIR

function Install-Executable([string]$From, [string]$To) {
    try {
        Copy-Item -LiteralPath $From -Destination $To -Force
    } catch {
        throw "Cannot replace $To. Quit it first, then build again."
    }
}

$release = $env:APP_RELEASE_VERSION
if ($release) {
    if ($Dev) { throw 'Release builds take no launch options' }
    if ($release -notmatch '^\d{4}\.\d{2}\.\d{2}$') { throw 'Invalid release version' }
    # Asset names and signature namespaces carry the architecture, so a
    # native arm64 build can join later without changing the format.
    $triple = 'x86_64-pc-windows-msvc'
    cargo build --locked --release --target $triple -p app-windows --bin app
    $out = Join-Path $target 'windows\x64'
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    $exe = Join-Path $out 'Template.exe'
    Install-Executable (Join-Path $target "$triple\release\app.exe") $exe
    $exe
    return
}

cargo build --locked --release -p app-windows --bin app
$exe = Join-Path $target 'Template Dev.exe'
Install-Executable (Join-Path $target 'release\app.exe') $exe
$exe
if ($Dev) {
    Start-Process -FilePath $exe
}
