#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --bin triptych-studio
cargo run --locked --release --example make_icon -- output/Triptych.iconset
iconutil -c icns output/Triptych.iconset -o output/Triptych.icns
APP="dist/Samsung TV 3-Up Portrait Composer.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/triptych-studio "$APP/Contents/MacOS/triptych-studio"
cp output/Triptych.icns "$APP/Contents/Resources/Triptych.icns"
cp assets/Info.plist "$APP/Contents/Info.plist"
codesign --force --deep --sign - "$APP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "dist/Samsung-TV-3-Up-Portrait-Composer-macOS.zip"
printf 'Built %s\n' "$APP"
