#!/usr/bin/env bash
# Debian/Ubuntu용 .deb 생성: packaging/build-deb.sh  →  dist/bufflodock_<버전>_<아키텍처>.deb
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/src-tauri/Cargo.toml" | head -n1)
arch=$(dpkg --print-architecture)

cargo build --release --locked --manifest-path "$root/src-tauri/Cargo.toml"
# CARGO_TARGET_DIR를 쓰는 환경에서도 실제 결과물을 찾는다.
target_dir=$(cargo metadata --format-version 1 --no-deps --manifest-path "$root/src-tauri/Cargo.toml" \
  | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | head -n1)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

install -Dm755 "$target_dir/release/bufflodock" "$stage/usr/bin/bufflodock"
# cdock 시절 명령어가 그대로 되게 별칭 링크도 넣는다.
ln -s bufflodock "$stage/usr/bin/cdock"
install -Dm644 "$root/packaging/bufflodock.desktop" "$stage/usr/share/applications/bufflodock.desktop"
install -Dm644 "$root/src-tauri/icons/bufflodock.svg" "$stage/usr/share/icons/hicolor/scalable/apps/bufflodock.svg"

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: bufflodock
Version: $version
Architecture: $arch
Maintainer: Bufflo <noreply@example.invalid>
Section: utils
Priority: optional
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Depends: libc6, libwebkit2gtk-4.1-0, libgtk-3-0 | libgtk-3-0t64, libglib2.0-bin, xdg-utils
Description: Movable always-on-top icon dock
 A small always-on-top grid of launcher icons.
 Register apps by drag and drop, from the installed-app list,
 from the desktop favorites, or with the bufflodock command.
 Formerly cdock; settings stay in ~/.config/cdock/config.json.
CONTROL

mkdir -p "$root/dist"
dpkg-deb --root-owner-group --build "$stage" "$root/dist/bufflodock_${version}_${arch}.deb"
