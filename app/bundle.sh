#!/bin/sh
# Makes "Blood Transfusion.app" in the given folder from ../transfuse and the release build. Mac only.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
app="$1/Blood Transfusion.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$here/target/release/blood-transfusion" "$here/../transfuse" "$app/Contents/MacOS/"
icons=$(mktemp -d)/icon.iconset
mkdir "$icons"
for size in 16 32 128 256 512; do
  sips -z $size $size "$here/icon.png" --out "$icons/icon_${size}x$size.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) "$here/icon.png" --out "$icons/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>io.github.robzilla1738.blood-transfusion</string>
  <key>CFBundleName</key><string>Blood Transfusion</string>
  <key>CFBundleExecutable</key><string>blood-transfusion</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --deep --sign - "$app"
