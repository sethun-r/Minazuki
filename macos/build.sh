#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
arm=aarch64-apple-darwin
intel=x86_64-apple-darwin
app="$PWD/target/mac/Minazuki.app"
resources="$app/Contents/Resources"
exe="$app/Contents/MacOS/Minazuki"
icons="$PWD/target/mac/Minazuki.iconset"
rm -rf "$app" "$icons"
mkdir -p "$resources/web/"{ui,macos} "$app/Contents/MacOS" "$icons"
if [[ "${1:-}" == "--native-test" ]]; then
    cargo build --locked --bin Minazuki
    cp target/debug/Minazuki "$exe"
else
    cargo build --release --locked --bin Minazuki --target "$arm" --target "$intel"
    lipo -create "target/$arm/release/Minazuki" "target/$intel/release/Minazuki" -output "$exe"
    lipo "$exe" -verify_arch arm64 x86_64
fi
cp macos/Info.plist "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
cp -R wallpaper "$resources/web/"
# Both the preview and desktop load the same renderer. Only the Mac build
# ships the software fallback for WebKit without WebGL 2.
cat macos/canvas.js wallpaper/js/main.js > "$resources/web/wallpaper/js/main.js"
cp ui/{mark.svg,style.css,appearance.js} "$resources/web/ui/"
cp macos/settings.{html,css,js} "$resources/web/macos/"
# Only the Mac bundle uses a custom WebKit origin for local content.
sed -i '' 's|https://\*\.paper\.example|minazuki:|g' "$resources/web/wallpaper/index.html"
cp dependencies/Rust-LICENSES.txt "$resources/"
for n in 16 32 128 256 512; do
    sips -s format png -z "$n" "$n" app/Minazuki.ico --out "$icons/icon_""$n""x$n.png" >/dev/null
    sips -s format png -z "$((n*2))" "$((n*2))" app/Minazuki.ico --out "$icons/icon_""$n""x$n@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$resources/Minazuki.icns"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=2 "$app"
echo "Built $app"
