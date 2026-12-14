[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Bootstrap)
$ErrorActionPreference = "Stop"
$oldSettings = $env:PATH, $env:CARGO_HOME, $env:RUSTUP_HOME, $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
    if ($Bootstrap -and !(Test-Path '.build\cargo\bin\cargo.exe')) {
        $env:CARGO_HOME = "$PSScriptRoot\.build\cargo"
        $env:RUSTUP_HOME = "$PSScriptRoot\.build\rustup"
        [IO.Directory]::CreateDirectory("$PSScriptRoot\.build") | Out-Null
        $installer = "$PSScriptRoot\.build\rustup-init.exe"
        curl.exe -fsSL --output $installer 'https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-pc-windows-msvc/rustup-init.exe'
        if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $installer).Hash -ne '38027d51d69a5d05493627a0634dbea52d6cd793c8f072d2373d3f4163eec7db') {
            throw 'rustup download or hash check failed'
        }
        & $installer --no-modify-path --no-update-default-toolchain -y --profile minimal --component rustfmt,clippy --default-toolchain stable --default-host x86_64-pc-windows-msvc
        if ($LASTEXITCODE) {throw 'Rust bootstrap failed'}
    }
    if (!$SkipBuild) {
        if (Test-Path '.build\cargo\bin\cargo.exe') {
            $env:CARGO_HOME = "$PSScriptRoot\.build\cargo"
            $env:RUSTUP_HOME = "$PSScriptRoot\.build\rustup"
            $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
        }
        cargo fmt --check
        if ($LASTEXITCODE) {throw 'rustfmt failed'}
        cargo clippy --locked --all-targets -- -D warnings
        if ($LASTEXITCODE) {throw 'clippy failed'}
        cargo test --locked
        if ($LASTEXITCODE) {throw 'tests failed'}
        $remap = @("--remap-path-prefix=$PSScriptRoot=/src", "--remap-path-prefix=$env:USERPROFILE=/user")
        if ($env:CARGO_HOME) { $remap += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
        $prior = if ($env:CARGO_ENCODED_RUSTFLAGS) { $env:CARGO_ENCODED_RUSTFLAGS } elseif ($env:RUSTFLAGS) { ($env:RUSTFLAGS -split ' ') -join [char]31 }
        $env:CARGO_ENCODED_RUSTFLAGS = (@($prior) + $remap | Where-Object { $_ }) -join [char]31
        cargo build --locked --release
        if ($LASTEXITCODE) {throw 'cargo build failed'}
    }
    python scripts/package.py
    if ($LASTEXITCODE) {throw 'packaging failed'}
} finally {
    Pop-Location
    $env:PATH, $env:CARGO_HOME, $env:RUSTUP_HOME, $env:CARGO_ENCODED_RUSTFLAGS = $oldSettings
}
