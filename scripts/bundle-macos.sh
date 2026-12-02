#!/bin/sh
# @author: yangtaiwei
#
# Builds GitRune.app from the release binary.
#
# The bundle is assembled here rather than by a packaging tool because there is nothing to
# package but one binary, one icon and one property list — the app embeds its fonts and its
# theme, and reads no resource from the bundle at run time.
#
# Usage: scripts/bundle-macos.sh [output-dir]   (default: dist)
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$here/dist}
app="$out/GitRune.app"
icon_src="$here/design/gitrune-icon-1024.png"

echo "==> building the release binary"
cargo build --release -p gitrune-desktop --manifest-path "$here/Cargo.toml"

echo "==> assembling $app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

cp "$here/target/release/gitrune" "$app/Contents/MacOS/gitrune"
chmod +x "$app/Contents/MacOS/gitrune"

# An .icns is five sizes at two densities; `iconutil` wants them in a folder of that shape.
iconset=$(mktemp -d)/GitRune.iconset
mkdir -p "$iconset"
for size in 16 32 64 128 256 512; do
    sips -z "$size" "$size" "$icon_src" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$icon_src" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/gitrune.icns"

cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>GitRune</string>
    <key>CFBundleDisplayName</key><string>GitRune</string>
    <key>CFBundleExecutable</key><string>gitrune</string>
    <key>CFBundleIdentifier</key><string>dev.gitrune.app</string>
    <key>CFBundleIconFile</key><string>gitrune</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signing: enough for the app to launch locally, not a notarised distribution.
echo "==> signing (ad-hoc)"
codesign --force --sign - "$app" 2>&1 | sed 's/^/    /'

echo "==> done: $app"
du -sh "$app"
