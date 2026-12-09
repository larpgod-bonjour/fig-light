# Release build of FIG Light. Output: dist\FIG Light.exe
# A short build folder avoids Windows' 260-character path limit when the project lives deep on disk.
$ErrorActionPreference = 'Stop'
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'fbLite-build'
# Keep local paths (which contain your Windows user name) out of the finished exe.
# Passed one by one (CARGO_ENCODED_RUSTFLAGS), so folder names with spaces work.
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$PSScriptRoot=.") -join [char]0x1f
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force (Join-Path $PSScriptRoot 'dist') | Out-Null
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\fblite.exe') (Join-Path $PSScriptRoot 'dist\FIG Light.exe') -Force
Write-Host 'Built dist\FIG Light.exe'
