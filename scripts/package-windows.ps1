$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
cargo build --locked --release --bin triptych-studio
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item target/release/triptych-studio.exe 'dist/Samsung TV 3-Up Portrait Composer.exe' -Force
Compress-Archive -Path 'dist/Samsung TV 3-Up Portrait Composer.exe' -DestinationPath 'dist/Samsung-TV-3-Up-Portrait-Composer-Windows.zip' -Force
Write-Output 'Built dist/Samsung TV 3-Up Portrait Composer.exe'
