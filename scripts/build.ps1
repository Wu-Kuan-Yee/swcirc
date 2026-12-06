#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Build helper for swcirc on Windows (PowerShell 7+).

.DESCRIPTION
    Mirrors the POSIX scripts in this directory:

        .\scripts\build.ps1 -Target wasm      # web/public/swcirc.wasm
        .\scripts\build.ps1 -Target web       # web/dist (static web application)
        .\scripts\build.ps1 -Target cli       # target\release\swcirc.exe
        .\scripts\build.ps1 -Target desktop   # Tauri bundles for Windows

    Prerequisites are checked with actionable messages. Extra arguments after
    the parameters are forwarded to `tauri build` for -Target desktop.

.EXAMPLE
    .\scripts\build.ps1 -Target desktop --bundles nsis

.NOTES
    Requires Rust (rustup), Node.js 18+ with pnpm for the web targets, and the
    MSVC build tools for the native targets.
#>
[CmdletBinding()]
param(
    [ValidateSet('cli', 'wasm', 'web', 'desktop')]
    [string]$Target = 'web',

    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ExtraArgs
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot
$WebDir = Join-Path $RepoRoot 'web'
$TauriDir = Join-Path $RepoRoot 'app/src-tauri'

function Write-Info {
    param([string]$Message)
    Write-Host $Message
}

function Fail {
    param([string]$Message)
    Write-Error "error: $Message"
    exit 1
}

function Assert-Command {
    param(
        [string]$Name,
        [string]$Hint
    )
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        Fail "$Name is not on PATH. $Hint"
    }
}

function Get-CargoTargetDir {
    if ($env:CARGO_TARGET_DIR) {
        if (Test-Path -PathType Container $env:CARGO_TARGET_DIR) {
            return (Resolve-Path $env:CARGO_TARGET_DIR).Path
        }
        return $env:CARGO_TARGET_DIR
    }
    return (Join-Path $RepoRoot 'target')
}

function Invoke-WasmBuild {
    Assert-Command 'cargo' 'Install Rust from https://rustup.rs.'
    $wasmTarget = 'wasm32-unknown-unknown'

    if (Get-Command rustup -ErrorAction SilentlyContinue) {
        $installed = & rustup target list --installed 2>$null
        if (-not ($installed | Select-String -SimpleMatch -Quiet $wasmTarget)) {
            Write-Info "Installing the $wasmTarget Rust target..."
            & rustup target add $wasmTarget
            if ($LASTEXITCODE -ne 0) { Fail "could not install $wasmTarget." }
        }
    }
    else {
        Write-Info 'note: rustup not found; make sure the cargo toolchain has the wasm32 std library.'
    }

    $wasmFlags = '-C panic=abort -C opt-level=3'
    if ($env:RUSTFLAGS) { $env:RUSTFLAGS = "$env:RUSTFLAGS $wasmFlags" } else { $env:RUSTFLAGS = $wasmFlags }

    Write-Info 'Building swcirc-wasm for wasm32-unknown-unknown (release)...'
    Push-Location $RepoRoot
    try {
        & cargo build -p swcirc-wasm --target $wasmTarget --release
        if ($LASTEXITCODE -ne 0) { Fail 'the wasm build failed.' }
    }
    finally {
        Pop-Location
    }

    $wasmFile = Join-Path (Get-CargoTargetDir) "$wasmTarget/release/swcirc_wasm.wasm"
    if (-not (Test-Path $wasmFile)) { Fail "expected wasm module at $wasmFile was not produced." }

    $outDir = Join-Path $WebDir 'public'
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $outFile = Join-Path $outDir 'swcirc.wasm'
    Copy-Item -Force $wasmFile $outFile
    Write-Info ''
    Write-Info "wasm module: $outFile ($((Get-Item $outFile).Length) bytes)"
}

function Invoke-WebBuild {
    Assert-Command 'pnpm' "Install it with 'corepack enable pnpm' or 'npm install -g pnpm'."
    Assert-Command 'node' 'Install Node.js 18 or newer from https://nodejs.org.'
    if (-not (Test-Path (Join-Path $WebDir 'package.json'))) {
        Fail "missing $WebDir\package.json: the web front end sources are required."
    }

    Write-Info '==> Building the WebAssembly engine'
    Invoke-WasmBuild

    Write-Info ''
    Write-Info '==> Installing web dependencies'
    Push-Location $RepoRoot
    try {
        if (Test-Path (Join-Path $WebDir 'pnpm-lock.yaml')) {
            & pnpm --dir $WebDir install --frozen-lockfile
        }
        else {
            Write-Info 'note: no pnpm-lock.yaml yet; running a plain pnpm install.'
            & pnpm --dir $WebDir install
        }
        if ($LASTEXITCODE -ne 0) { Fail 'pnpm install failed.' }

        Write-Info ''
        Write-Info '==> Building the web application'
        & pnpm --dir $WebDir build
        if ($LASTEXITCODE -ne 0) { Fail 'the web build failed.' }
    }
    finally {
        Pop-Location
    }

    $index = Join-Path $WebDir 'dist/index.html'
    if (-not (Test-Path $index)) { Fail "the web build finished but $index is missing." }
    Write-Info ''
    Write-Info "web application: $(Join-Path $WebDir 'dist')"
}

function Invoke-CliBuild {
    Assert-Command 'cargo' 'Install Rust from https://rustup.rs.'
    Write-Info 'Building swcirc-cli (release)...'
    Push-Location $RepoRoot
    try {
        & cargo build --release -p swcirc-cli
        if ($LASTEXITCODE -ne 0) { Fail 'the CLI build failed.' }
    }
    finally { Pop-Location }

    $bin = Join-Path (Get-CargoTargetDir) 'release/swcirc.exe'
    if (-not (Test-Path $bin)) {
        $bin = Join-Path (Get-CargoTargetDir) 'release/swcirc'
    }
    if (-not (Test-Path $bin)) { Fail 'the CLI binary was not produced.' }
    Write-Info ''
    Write-Info "CLI binary: $bin"
    Write-Info 'Cross-compile examples (see docs/platforms.md):'
    Write-Info '  cargo zigbuild --release -p swcirc-cli --target x86_64-unknown-linux-musl'
    Write-Info '  cargo zigbuild --release -p swcirc-cli --target aarch64-pc-windows-msvc'
}

function Resolve-TauriArgs {
    if (Get-Command tauri -ErrorAction SilentlyContinue) { return @('tauri') }
    if (Get-Command cargo-tauri -ErrorAction SilentlyContinue) { return @('cargo', 'tauri') }
    $localTauri = Join-Path $WebDir 'node_modules/.bin/tauri.cmd'
    if (Test-Path $localTauri) { return @($localTauri) }
    Assert-Command 'npx' "Install the Tauri CLI with 'cargo install tauri-cli --version ^2' or install Node.js."
    return @('npx', '--yes', '@tauri-apps/cli@2')
}

function Invoke-DesktopBuild {
    if (-not (Test-Path (Join-Path $TauriDir 'tauri.conf.json'))) {
        Fail "missing $TauriDir\tauri.conf.json; the Tauri application sources are required."
    }
    Write-Info '==> Building the web front end'
    Invoke-WebBuild

    Write-Info ''
    Write-Info '==> Bundling the desktop application'
    $tauri = Resolve-TauriArgs
    $command = $tauri[0]
    $prefix = @()
    if ($tauri.Length -gt 1) { $prefix = $tauri[1..($tauri.Length - 1)] }
    Push-Location (Join-Path $RepoRoot 'app')
    try {
        & $command @prefix build @ExtraArgs
        if ($LASTEXITCODE -ne 0) { Fail 'the Tauri desktop build failed.' }
    }
    finally { Pop-Location }

    $bundleDir = Join-Path $TauriDir 'target/release/bundle'
    Write-Info ''
    Write-Info "Bundle directory: $bundleDir"
    if (Test-Path $bundleDir) {
        Get-ChildItem -Path $bundleDir -Recurse -File -Include *.msi, *.exe, *.dmg, *.app |
            ForEach-Object { Write-Info $_.FullName }
    }
    Write-Info 'Unsigned bundles run locally after an explicit SmartScreen approval;'
    Write-Info 'see docs/platforms.md for signing.'
}

switch ($Target) {
    'wasm' { Invoke-WasmBuild }
    'web' { Invoke-WebBuild }
    'cli' { Invoke-CliBuild }
    'desktop' { Invoke-DesktopBuild }
    default { Fail "unknown target '$Target'; use cli, wasm, web or desktop." }
}
