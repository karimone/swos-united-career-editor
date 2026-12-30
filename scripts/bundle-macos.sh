#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${1:-release}"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
[[ -n "$version" ]] || { echo "Version missing in Cargo.toml" >&2; exit 1; }
case "$profile" in
  release) cargo build --release --locked ;;
  debug) cargo build --locked ;;
  *) echo "Usage: $0 [release|debug]" >&2; exit 1 ;;
esac
app="dist/SWOS United Career Editor.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/$profile/swos-career-editor" "$app/Contents/MacOS/swos-career-editor"
strip -x "$app/Contents/MacOS/swos-career-editor"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>swos-career-editor</string>
<key>CFBundleIdentifier</key><string>local.swos.careereditor</string>
<key>CFBundleName</key><string>SWOS United Career Editor</string>
<key>CFBundleDisplayName</key><string>SWOS United Career Editor</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon.icns</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>NSHumanReadableCopyright</key><string>Karim Norman Gorjux (karim@gorjux.net)</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
PLIST
# Remove the legacy misplaced license from a previous local bundle.
rm -f "$app/Contents/LICENSE"
cp LICENSE "$app/Contents/Resources/LICENSE"
cp assets/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" "dist/SWOS-United-Career-Editor-v${version}-macOS-$(uname -m).zip"
printf 'Created: %s\n' "$app"
