#!/usr/bin/env bash
# M4 T-402: build GitRune Rune.app (release) from the rune-v3 desktop app.
#
# Produces dist/GitRune-Rune.app next to the repository root:
#   Contents/Info.plist                dev.gitrune.rune / GitRune Rune / gitrune-rune
#   Contents/MacOS/gitrune-rune        target/release/gitrune-desktop, ad-hoc signed
#   Contents/Resources/icon.icns       copied from src-tauri/icons (the Tauri icon is kept)
#
# The Tauri GitRune.app in /Applications is left untouched (user: keep both).
# Usage: apps/desktop/scripts/build-macos-app.sh [--no-build]
set -uo pipefail
cd "$(dirname "$0")/.."
ROOT="$(cd ../.. && pwd)"
BIN=target/release/gitrune-desktop
APP="$ROOT/dist/GitRune-Rune.app"
VERSION="0.1.44"
BUILD_NUMBER="$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 0)"
if [ "${1:-}" != "--no-build" ]; then
  # GITRUNE_RELEASE_BIN=<path>: use a release binary already built elsewhere (e.g. from a fresh
  # clone); otherwise build target/release/gitrune-desktop here.
  if [ -n "${GITRUNE_RELEASE_BIN:-}" ]; then
    cp "$GITRUNE_RELEASE_BIN" "$BIN" || exit 1
  else
    cargo build --release --bin gitrune-desktop 2>&1 | tail -2 || exit 1
  fi
fi
[ -f "$BIN" ] || { echo "missing $BIN (run without --no-build)"; exit 1; }
echo "binary: $(ls -la "$BIN" | awk '{print $5}') bytes, built $(date -r "$BIN" '+%Y-%m-%d %H:%M')"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/gitrune-rune"
chmod 755 "$APP/Contents/MacOS/gitrune-rune"
cp "$ROOT/src-tauri/icons/icon.icns" "$APP/Contents/Resources/icon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>English</string>
	<key>CFBundleDisplayName</key>
	<string>GitRune Rune</string>
	<key>CFBundleExecutable</key>
	<string>gitrune-rune</string>
	<key>CFBundleIdentifier</key>
	<string>dev.gitrune.rune</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>GitRune Rune</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VERSION</string>
	<key>CFBundleVersion</key>
	<string>$BUILD_NUMBER</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>LSMinimumSystemVersion</key>
	<string>13.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>Copyright © 2026 GitRune contributors</string>
	<key>CFBundleDocumentTypes</key>
	<array>
		<dict>
			<key>LSItemContentTypes</key>
			<array>
				<string>public.folder</string>
			</array>
			<key>CFBundleTypeName</key>
			<string>Folder</string>
			<key>CFBundleTypeRole</key>
			<string>Viewer</string>
			<key>LSHandlerRank</key>
			<string>Alternate</string>
		</dict>
	</array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$APP" 2>&1 | sed 's/^/codesign: /'
codesign --verify --verbose=1 "$APP" 2>&1 | sed 's/^/verify: /'
echo "app: $APP ($(du -sh "$APP" | cut -f1))"
# Note: the rune app has no --version flag; it ignores unknown args and opens a window, so the
# bundle is verified by running a real --open/--tree session instead (see docs/v3-m4-delivery.md).
