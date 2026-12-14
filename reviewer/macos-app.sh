#!/bin/sh
# Keep the actual child process and its private stdout pipe inside a named Mac app.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
exe=$1
app="$2/文件时光机.app"
if [ -n "${3:-}" ]; then
    [ ! -e "$app" ] || exit 1
fi
identifier=$(plutil -extract identifier raw "$here/tauri.conf.json")
if [ -e "$app" ] || [ -L "$app" ]; then
    [ -d "$app" ] && [ ! -L "$app" ] && [ -z "$(find "$app" -type l -print -quit)" ] &&
        [ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = "$identifier" ] ||
        { echo "构建目录已有其他应用或链接，未覆盖。" >&2; exit 1; }
fi
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$exe" "$app/Contents/MacOS/ftm-review"
if [ -n "${3:-}" ]; then
    cp -R "$3/." "$app/Contents/Resources/"
fi
cp "$here/icons/icon.icns" "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIdentifier</key><string>$identifier</string>
  <key>CFBundleDisplayName</key><string>文件时光机</string>
  <key>CFBundleName</key><string>文件时光机</string>
  <key>CFBundleExecutable</key><string>ftm-review</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleShortVersionString</key><string>2.3.0</string>
  <key>CFBundleVersion</key><string>2.3.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
