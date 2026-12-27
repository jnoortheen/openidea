#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$ROOT_DIR/target/release/OpenIDEA.app"
CONTENTS="$APP_DIR/Contents"

echo "Building release binaries (openidea-metal + openidea-server)..."
cargo build --release -p ide-metal-ui --bin openidea-metal
cargo build --release -p ide-host --bin openidea-server

echo "Assembling $APP_DIR..."
rm -rf "$APP_DIR"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources/icons"

cp "$ROOT_DIR/target/release/openidea-metal" "$CONTENTS/MacOS/openidea-metal"
cp "$ROOT_DIR/target/release/openidea-server" "$CONTENTS/MacOS/openidea-server"
cp -R "$ROOT_DIR/crates/ide-metal-ui/lua" "$CONTENTS/Resources/lua"
cp "$ROOT_DIR/src/styles/tokens.css" "$CONTENTS/Resources/tokens.css"
cp -R "$ROOT_DIR/src/platform/locales/text" "$CONTENTS/Resources/locales"
cp -R "$ROOT_DIR/src/ui/expui" "$CONTENTS/Resources/icons/expui"
cp -R "$ROOT_DIR/src/ui/openidea" "$CONTENTS/Resources/icons/openidea"
cp -R "$ROOT_DIR/src/ui/brands" "$CONTENTS/Resources/icons/brands"

cat > "$CONTENTS/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>OpenIDEA</string>
    <key>CFBundleDisplayName</key>
    <string>OpenIDEA</string>
    <key>CFBundleIdentifier</key>
    <string>dev.openidea.metal</string>
    <key>CFBundleVersion</key>
    <string>0.1.63</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.63</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>openidea-metal</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
</dict>
</plist>
EOF

codesign --force --deep --sign - "$APP_DIR" >/dev/null 2>&1 || true
echo "Done: $APP_DIR"
