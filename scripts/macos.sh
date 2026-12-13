#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-bundle}" in
  icon)
    mkdir -p target/DBI.iconset
    swift -module-cache-path target/swift-cache data/darwin/icon.swift target/DBI.iconset
    iconutil -c icns target/DBI.iconset -o data/darwin/DBI.icns
    exit ;;
  install|bundle) ;;
  *) echo "Usage: $0 [bundle|install|icon]" >&2; exit 2 ;;
esac

cargo build --locked --release --target-dir target
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
app="target/DBI 3D.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
install -m 755 target/release/dbi3d "$contents/MacOS/dbi3d"
cp data/darwin/DBI.icns "$contents/Resources/"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>DBI 3D</string>
  <key>CFBundleIdentifier</key><string>local.dbibackend.dbi3d</string>
  <key>CFBundleExecutable</key><string>dbi3d</string>
  <key>CFBundleIconFile</key><string>DBI.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
if [[ ${1:-bundle} == install ]]; then
    dest="$HOME/Applications/DBI 3D.app"
    if [[ -L "$dest" ]] || { [[ -e "$dest" ]] && [[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$dest/Contents/Info.plist") != local.dbibackend.dbi3d ]]; }; then
        echo "Refusing to overwrite an unrelated app at $dest" >&2
        exit 1
    fi
    mkdir -p "$HOME/Applications"
    ditto "$app" "$dest"
    codesign --verify --strict "$dest"
    echo "Installed $dest"
fi
