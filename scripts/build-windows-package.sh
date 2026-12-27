#!/usr/bin/env bash
# Builds the Windows client package (zip with discord-client.exe).
# On Windows (MSYS2/GitHub windows-latest) this builds natively; on Linux it
# cross-compiles for x86_64-pc-windows-gnu when a mingw linker is available.
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(grep -E '^version = "' crates/client/Cargo.toml | head -1 | sed -E 's/.*"([^"]+)".*/\1/' || true)"
if [ -z "$VERSION" ] || [ "$VERSION" = "workspace = true" ]; then
    VERSION="$(awk '/^\[workspace.package\]/{f=1} f && /^version/{gsub(/"/,"",$3); print $3; exit}' Cargo.toml)"
fi

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*)
        echo "== building discord-client $VERSION (native Windows) =="
        rustc --version || true
        cargo --version || true
        which fxc || true
        # LiveKit's libwebrtc is built against the static MSVC runtime
        # (/MT); match it or the link fails with LNK2038 mismatches.
        export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
        cargo build --release --features capture -p discord-client
        BIN="target/release/discord-client.exe"
        ;;
    *)
        TARGET="x86_64-pc-windows-gnu"
        echo "== cross-building discord-client $VERSION for $TARGET =="
        rustup target add "$TARGET" >/dev/null 2>&1 || true
        if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
            export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        fi
        cargo build --release --target "$TARGET" --features capture -p discord-client
        BIN="target/$TARGET/release/discord-client.exe"
        ;;
esac
[ -f "$BIN" ] || { echo "Windows binary not found at $BIN" >&2; exit 1; }

STAGE="dist/windows/discord-client-$VERSION"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp "$BIN" "$STAGE/discord-client.exe"
cp README.md "$STAGE/" 2>/dev/null || true
cp LICENSE "$STAGE/" 2>/dev/null || true

OUT="dist/discord-client_${VERSION}_windows-x86_64.zip"
if command -v zip >/dev/null 2>&1; then
    (cd dist/windows && zip -qr "../discord-client_${VERSION}_windows-x86_64.zip" "discord-client-$VERSION")
elif command -v python3 >/dev/null 2>&1; then
    python3 -c "import shutil,sys; shutil.make_archive('dist/discord-client_${VERSION}_windows-x86_64','zip','dist/windows','discord-client-$VERSION')"
else
    python -c "import shutil,sys; shutil.make_archive('dist/discord-client_${VERSION}_windows-x86_64','zip','dist/windows','discord-client-$VERSION')"
fi
echo "Windows package written to $OUT"
ls -lh "$OUT"
