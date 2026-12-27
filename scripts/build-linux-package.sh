#!/usr/bin/env bash
# Builds the Linux client package: a .deb (dpkg-deb), an .rpm (rpmbuild) when
# available, and a portable tarball. Usage: scripts/build-linux-package.sh
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(grep -E '^version = "' crates/client/Cargo.toml | head -1 | sed -E 's/.*"([^"]+)".*/\1/' || true)"
if [ -z "$VERSION" ] || [ "$VERSION" = "workspace = true" ]; then
    VERSION="$(awk '/^\[workspace.package\]/{f=1} f && /^version/{gsub(/"/,"",$3); print $3; exit}' Cargo.toml)"
fi
ARCH_RAW="$(uname -m)"
case "$ARCH_RAW" in
    x86_64) DEB_ARCH=amd64; RPM_ARCH=x86_64 ;;
    aarch64|arm64) DEB_ARCH=arm64; RPM_ARCH=aarch64 ;;
    *) DEB_ARCH="$ARCH_RAW"; RPM_ARCH="$ARCH_RAW" ;;
esac

echo "== building discord-client $VERSION ($ARCH_RAW) =="
cargo build --release --features capture -p discord-client
BIN="target/release/discord-client"
[ -f "$BIN" ] || { echo "release binary not found at $BIN" >&2; exit 1; }

STAGE="dist/linux/discord-client_${VERSION}_${DEB_ARCH}"
rm -rf "$STAGE"
mkdir -p "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/share/doc/discord-client"
cp "$BIN" "$STAGE/usr/bin/discord-client"
chmod +x "$STAGE/usr/bin/discord-client"
cp assets/discord-client.desktop "$STAGE/usr/share/applications/"
cp assets/discord-client.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/discord-client.svg"
cp LICENSE "$STAGE/usr/share/doc/discord-client/" 2>/dev/null || true
cp README.md "$STAGE/usr/share/doc/discord-client/" 2>/dev/null || true

echo "== tarball =="
tar -czf "dist/discord-client_${VERSION}_linux-${RPM_ARCH}.tar.gz" -C dist/linux "discord-client_${VERSION}_${DEB_ARCH}"

echo "== .deb =="
if command -v dpkg-deb >/dev/null 2>&1; then
    mkdir -p "$STAGE/DEBIAN"
    cat > "$STAGE/DEBIAN/control" <<EOF
Package: discord-client
Version: $VERSION
Section: net
Priority: optional
Architecture: $DEB_ARCH
Maintainer: discord contributors
Depends: libc6, libfontconfig1, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libvulkan1, libpipewire-0.3-0
Description: Self-hosted Discord alternative desktop client
 A privacy-first, self-hosted community chat client with end-to-end
 encrypted conversations. Connects to a local discord-server instance.
EOF
    dpkg-deb --root-owner-group --build "$STAGE" "dist/discord-client_${VERSION}_${DEB_ARCH}.deb"
    dpkg-deb --info "dist/discord-client_${VERSION}_${DEB_ARCH}.deb" | head -12
else
    echo "dpkg-deb not found, skipping .deb" >&2
fi

echo "== .rpm =="
if command -v rpmbuild >/dev/null 2>&1; then
    RPMBUILD_ROOT="$(mktemp -d)"
    mkdir -p "$RPMBUILD_ROOT/RPMS" "$RPMBUILD_ROOT/BUILD" "$RPMBUILD_ROOT/SOURCES" "$RPMBUILD_ROOT/specs"
    cp "dist/discord-client_${VERSION}_linux-${RPM_ARCH}.tar.gz" "$RPMBUILD_ROOT/SOURCES/"
    cat > "$RPMBUILD_ROOT/specs/discord-client.spec" <<EOF
%undefine _debugsource_packages
%global __debug_package 0
Name: discord-client
Version: $VERSION
Release: 1%{?dist}
Summary: Self-hosted Discord alternative desktop client
License: MIT
Source0: discord-client_${VERSION}_linux-${RPM_ARCH}.tar.gz
Requires: fontconfig, libwayland-client, libxkbcommon, libxkbcommon-x11, libxcb, vulkan-loader, pipewire-libs
%description
A privacy-first, self-hosted community chat client with end-to-end
encrypted conversations.
%prep
%autosetup -p1 -n discord-client_${VERSION}_${DEB_ARCH}
%install
cp -a usr/* %{buildroot}/usr/ 2>/dev/null || cp -a usr/. %{buildroot}/usr/
%files
/usr/bin/discord-client
/usr/share/applications/discord-client.desktop
/usr/share/icons/hicolor/scalable/apps/discord-client.svg
/usr/share/doc/discord-client/*
%changelog
* Thu Dec 24 2026 discord contributors - $VERSION-1
- Initial package.
EOF
    rpmbuild --define "_topdir $RPMBUILD_ROOT" -bb "$RPMBUILD_ROOT/specs/discord-client.spec" >/dev/null
    find "$RPMBUILD_ROOT/RPMS" -name "discord-client-[0-9]*.rpm" -exec cp {} dist/ \;
    ls -la dist/*.rpm
else
    echo "rpmbuild not found, skipping .rpm" >&2
fi

echo "Linux package build complete:"
ls -la dist/discord-client_* 2>/dev/null | grep -Ev "discord-client_${VERSION}_${DEB_ARCH}/" || true
