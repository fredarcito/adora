#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# Builds releases/Adora.dmg for Macs with Apple chips.
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --offline --locked --bin adora
bundle=target/release/Adora.app
rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS"
cp target/release/adora "$bundle/Contents/MacOS/Adora"
helper="$bundle/Contents/MacOS/ffmpeg"
resources="$bundle/Contents/Resources"
mkdir -p "$resources"
cp assets/mac/adora.icns "$resources/adora.icns"
decoder=${LUMINA_FFMPEG:-target/lumina-tools/imageio_ffmpeg/binaries/ffmpeg-macos-aarch64-v7.1}
if [ -f "$decoder" ]; then
    mkdir -p "$resources"
    cp "$decoder" "$helper"
    chmod +x "$helper"
    codesign --force --sign - "$helper"
    "$helper" -L > "$resources/FFmpeg-license.txt" 2>&1
elif [ -f "$helper" ]; then
    echo "Indica LUMINA_FFMPEG para reemplazar el decodificador anterior." >&2
    exit 1
else
    echo "Sin FFmpeg integrado. Se requiere ffmpeg en el PATH para video." >&2
fi
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Adora</string>
<key>CFBundleIdentifier</key><string>local.adora.desktop</string>
<key>CFBundleName</key><string>Adora</string>
<key>CFBundleDisplayName</key><string>Adora</string>
<key>CFBundleIconFile</key><string>adora</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
# A disk image with the usual "drag to Applications".
stage=$(mktemp -d)
ditto "$bundle" "$stage/Adora.app"
ln -s /Applications "$stage/Applications"
mkdir -p releases
hdiutil create -quiet -ov -volname Adora -srcfolder "$stage" -format UDZO releases/Adora.dmg
rm -rf "$stage"
shasum -a 256 releases/Adora.dmg
