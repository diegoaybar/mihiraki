#!/bin/sh
set -e
cd "$(dirname "$0")/.."
cargo build --release -p mihiraki-app

APP="gui/Mihiraki.app"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/mihiraki-app "$APP/Contents/MacOS/mihiraki-app"
cp gui/assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Mihiraki</string>
  <key>CFBundleDisplayName</key><string>Mihiraki</string>
  <key>CFBundleIdentifier</key><string>io.github.mihiraki</string>
  <key>CFBundleExecutable</key><string>mihiraki-app</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST
if ! codesign --force --deep --sign - "$APP" 2>/dev/null; then
  echo "Note: ad-hoc signing failed; open the app with right-click > Open the first time."
fi
echo "Built $(pwd)/$APP"
echo "Drag it into /Applications to keep it."
