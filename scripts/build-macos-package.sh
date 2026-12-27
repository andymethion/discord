#!/usr/bin/env bash
# Builds the macOS client package: a DiscordClient.app bundle zipped for
# distribution. Must run on macOS (needs iconutil for the .icns icon when
# present; the bundle is still produced without one).
set -euo pipefail

cd "$(dirname "$0")/.."
if [ "$(uname -s)" != "Darwin" ]; then
    echo "macOS package must be built on macOS" >&2
    exit 1
fi
VERSION="$(grep -E '^version = "' crates/client/Cargo.toml | head -1 | sed -E 's/.*"([^"]+)".*/\1/' || true)"
if [ -z "$VERSION" ] || [ "$VERSION" = "workspace = true" ]; then
    VERSION="$(awk '/^\[workspace.package\]/{f=1} f && /^version/{gsub(/"/,"",$3); print $3; exit}' Cargo.toml)"
fi

echo "== building discord-client $VERSION (macOS) =="
cargo build --release --features capture -p discord-client
BIN="target/release/discord-client"
[ -f "$BIN" ] || { echo "release binary not found at $BIN" >&2; exit 1; }

APP="dist/macos/DiscordClient.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/discord-client"
chmod +x "$APP/Contents/MacOS/discord-client"
cp README.md "$APP/Contents/Resources/" 2>/dev/null || true

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>DiscordClient</string>
    <key>CFBundleDisplayName</key>
    <string>Discord (local)</string>
    <key>CFBundleIdentifier</key>
    <string>com.github.andymethion.discord.client</string>
    <key>CFBundleVersion</key>
    <string>$VERSION</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>discord-client</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

# Optional icon: build .icns from assets/iconset when present.
if [ -d assets/discord-client.iconset ] && command -v iconutil >/dev/null 2>&1; then
    iconutil -c icns assets/discord-client.iconset -o "$APP/Contents/Resources/discord-client.icns" || true
fi

OUT="dist/DiscordClient_${VERSION}_macos.zip"
(cd dist/macos && zip -qr "../DiscordClient_${VERSION}_macos.zip" DiscordClient.app)
echo "macOS package written to $OUT"
ls -lh "$OUT"
