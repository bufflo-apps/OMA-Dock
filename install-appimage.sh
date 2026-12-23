#!/usr/bin/env bash
# OMA-Dock AppImage를 사용자 계정에 설치합니다 (sudo 불필요).
#   설치 위치 : ~/.local/opt/bufflodock/OMA-Dock.AppImage
#   실행 명령 : bufflodock  (~/.local/bin/bufflodock 심볼릭 링크)
#               cdock 별칭도 같이 만듭니다 (옛 명령어·스크립트 그대로 쓰게)
#   앱 메뉴   : ~/.local/share/applications/bufflodock.desktop + 아이콘
# 사용법:
#   ./install-appimage.sh [AppImage 경로]   경로 생략 시 빌드 결과에서 최신 파일 사용
#   ./install-appimage.sh --uninstall       설치한 것만 제거 (설정은 안 지움)
#
# 설정은 cdock 시절 그대로 ~/.config/cdock/config.json 을 씁니다.
# 제거해도 설정과 자동 시작 항목(~/.config/autostart/cdock.desktop)은 남으니,
# 자동 시작을 끄려면 dock 메뉴에서 끄거나 `bufflodock autostart off`를 실행하세요.
# BuffloZip v25 스크립트에서 가져온 것이라 target 폴더 찾기, 공유 폴더에서
# OMA-Dock_*.AppImage만 고르기, hicolor index.theme 보완이 들어 있습니다.
set -euo pipefail
cd "$(dirname "$0")"

OPT_DIR="$HOME/.local/opt/bufflodock"
BIN_LINK="$HOME/.local/bin/bufflodock"
DESKTOP="$HOME/.local/share/applications/bufflodock.desktop"
ICON_BASE="$HOME/.local/share/icons/hicolor"
ICON="$ICON_BASE/256x256/apps/bufflodock.png"
ICON_SIZES="32 128 256"
# --no-default는 BuffloZip 시절 습관대로 받아만 둡니다 (dock은 파일 연결이 없습니다).
SET_DEFAULT=1

# 사용자 hicolor 테마에 index.theme가 없으면 gtk-update-icon-cache가
# "No theme index file"로 실패합니다. 시스템 hicolor의 index.theme를
# 그대로 복사해 쓰고, 그것도 없으면 이 앱이 쓰는 크기만 담은
# 최소 index.theme를 만듭니다. 이미 있으면 건드리지 않습니다.
ensure_hicolor_index_theme() {
  mkdir -p "$ICON_BASE"
  [ -f "$ICON_BASE/index.theme" ] && return 0
  if [ -f /usr/share/icons/hicolor/index.theme ]; then
    install -m 644 /usr/share/icons/hicolor/index.theme "$ICON_BASE/index.theme"
    return 0
  fi
  cat > "$ICON_BASE/index.theme" <<'EOF'
[Icon Theme]
Name=Hicolor
Comment=Fallback icon theme
Hidden=true
Directories=32x32/apps,128x128/apps,256x256/apps

[32x32/apps]
Size=32
Context=Applications
Type=Fixed

[128x128/apps]
Size=128
Context=Applications
Type=Fixed

[256x256/apps]
Size=256
Context=Applications
Type=Fixed
EOF
  chmod 644 "$ICON_BASE/index.theme"
}

# desktop 파일과 아이콘 캐시를 앱 메뉴가 바로 읽을 수 있게 갱신합니다.
refresh_desktop_and_icon_cache() {
  ensure_hicolor_index_theme
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f "$ICON_BASE" 2>/dev/null || true
  fi
}

APPIMAGE_ARG=""
for arg in "$@"; do
  case "$arg" in
    --no-default) SET_DEFAULT=0 ;;
    --uninstall) APPIMAGE_ARG="--uninstall" ;;
    *) APPIMAGE_ARG="$arg" ;;
  esac
done

if [ "$APPIMAGE_ARG" = "--uninstall" ]; then
  rm -rf "$OPT_DIR" "$BIN_LINK" "$HOME/.local/bin/cdock" "$DESKTOP"
  for size in $ICON_SIZES; do
    rm -f "$ICON_BASE/${size}x${size}/apps/bufflodock.png"
  done
  refresh_desktop_and_icon_cache
  echo "제거했습니다. 설정(~/.config/cdock)은 그대로 뒀습니다."
  exit 0
fi

# --- AppImage 결과물 찾기 ---
# target 폴더는 환경마다 다릅니다. 아래 순서로 후보를 모아 찾습니다.
#   1) CARGO_TARGET_DIR 환경변수
#   2) ~/.cargo/config.toml(.cargo/config)의 [build] target-dir
#   3) ~/.cache/cargo-target
#   4) 프로젝트 .cargo/config.toml의 target-dir, src-tauri/target, target
# 그래도 없으면 build-appimage.log에 찍힌 "Finished 1 bundle at:" 경로를 씁니다.
TARGET_CANDIDATES=()

expand_home_path() {
  case "$1" in
    "~") printf '%s\n' "$HOME" ;;
    "~/"*) printf '%s/%s\n' "$HOME" "${1#~/}" ;;
    '$HOME') printf '%s\n' "$HOME" ;;
    '$HOME/'*) printf '%s/%s\n' "$HOME" "${1#\$HOME/}" ;;
    *) printf '%s\n' "$1" ;;
  esac
}

# $1: 경로, $2: 상대경로일 때 기준 폴더 (생략 시 현재 폴더)
add_target_candidate() {
  local dir
  [ -n "${1:-}" ] || return 0
  dir="$(expand_home_path "$1")"
  case "$dir" in
    /*) ;;
    *) dir="${2:-$(pwd)}/$dir" ;;
  esac
  local existing
  for existing in "${TARGET_CANDIDATES[@]:-}"; do
    [ "$existing" = "$dir" ] && return 0
  done
  TARGET_CANDIDATES+=("$dir")
}

# cargo config 파일에서 [build] target-dir 값만 뽑습니다.
config_target_dir() {
  [ -f "$1" ] || return 0
  awk '
    /^[[:space:]]*\[[^]]+\]/ {
      section = $0
      gsub(/[[:space:]\[\]]/, "", section)
      in_build = (section == "build")
      next
    }
    in_build && /^[[:space:]]*target-dir[[:space:]]*=/ {
      if (match($0, /"[^"]*"/) || match($0, /'\''[^'\'']*'\''/)) {
        print substr($0, RSTART + 1, RLENGTH - 2)
        exit
      }
    }
  ' "$1"
}

collect_target_candidates() {
  TARGET_CANDIDATES=()
  add_target_candidate "${CARGO_TARGET_DIR:-}"
  local cfg value
  for cfg in "$HOME/.cargo/config.toml" "$HOME/.cargo/config"; do
    value="$(config_target_dir "$cfg")"
    [ -n "$value" ] && add_target_candidate "$value" "$HOME"
  done
  add_target_candidate "$HOME/.cache/cargo-target"
  for cfg in ".cargo/config.toml" ".cargo/config" \
             "src-tauri/.cargo/config.toml" "src-tauri/.cargo/config"; do
    value="$(config_target_dir "$cfg")"
    if [ -n "$value" ]; then
      # config의 상대경로는 .cargo 폴더의 부모 폴더 기준입니다.
      add_target_candidate "$value" "$(cd "$(dirname "$cfg")/.." && pwd)"
    fi
  done
  add_target_candidate "src-tauri/target"
  add_target_candidate "target"
}

find_appimage() {
  collect_target_candidates
  local dir found
  for dir in "${TARGET_CANDIDATES[@]}"; do
    found="$(ls -t "$dir"/release/bundle/appimage/OMA-Dock_*.AppImage 2>/dev/null | head -1 || true)"
    if [ -n "$found" ] && [ -f "$found" ]; then
      printf '%s\n' "$found"
      return 0
    fi
  done
  # 빌드 로그에 완성 경로가 찍혀 있으면 그걸 씁니다.
  if [ -f build-appimage.log ]; then
    found="$(grep -oE '/[^[:space:]]+/OMA-Dock_[^/[:space:]]*\.AppImage' build-appimage.log | tail -1 || true)"
    if [ -n "$found" ] && [ -f "$found" ]; then
      printf '%s\n' "$found"
      return 0
    fi
  fi
  return 1
}

print_searched_places() {
  collect_target_candidates
  local dir
  for dir in "${TARGET_CANDIDATES[@]}"; do
    echo "  $dir/release/bundle/appimage/OMA-Dock_*.AppImage"
  done
}

# OMA-Dock AppImage인지 파일명으로 확인합니다.
# 공유 폴더의 BuffloSRVR_*.AppImage 등 다른 앱을 OMA-Dock로 설치하지 않기 위함입니다.
is_bufflodock_appimage() {
  case "$(basename "$1")" in
    OMA-Dock.AppImage|OMA-Dock_*.AppImage) return 0 ;;
    *) return 1 ;;
  esac
}

APPIMAGE="$APPIMAGE_ARG"
if [ -n "$APPIMAGE" ] && ! is_bufflodock_appimage "$APPIMAGE"; then
  echo "오류: OMA-Dock AppImage가 아닙니다: $APPIMAGE" >&2
  echo "OMA-Dock_*.AppImage 파일만 설치할 수 있습니다. BuffloSRVR 등 다른 앱은 설치하지 않습니다." >&2
  exit 1
fi
if [ -z "$APPIMAGE" ]; then
  APPIMAGE="$(find_appimage || true)"
fi
if [ -z "$APPIMAGE" ] || [ ! -f "$APPIMAGE" ]; then
  echo "OMA-Dock AppImage를 못 찾았습니다. 먼저 ./build-appimage.sh 로 빌드하세요."
  echo "찾아본 곳:"
  print_searched_places
  exit 1
fi
if ! is_bufflodock_appimage "$APPIMAGE"; then
  echo "오류: OMA-Dock AppImage가 아닙니다: $APPIMAGE" >&2
  echo "OMA-Dock_*.AppImage 파일만 설치할 수 있습니다. BuffloSRVR 등 다른 앱은 설치하지 않습니다." >&2
  exit 1
fi
echo "설치할 AppImage: $APPIMAGE"

mkdir -p "$OPT_DIR" "$HOME/.local/bin" "$(dirname "$DESKTOP")"
install -m 755 "$APPIMAGE" "$OPT_DIR/OMA-Dock.AppImage"
ln -sfn "$OPT_DIR/OMA-Dock.AppImage" "$BIN_LINK"
# cdock 시절 명령어·스크립트가 그대로 되게 별칭도 만듭니다.
ln -sfn "$OPT_DIR/OMA-Dock.AppImage" "$HOME/.local/bin/cdock"
# OMA-Dock 아이콘(크림 배경·곤색 테두리·금색)을 크기별로 복사합니다.
for size in $ICON_SIZES; do
  icon_dir="$ICON_BASE/${size}x${size}/apps"
  mkdir -p "$icon_dir"
  install -m 644 "src-tauri/icons/${size}x${size}.png" "$icon_dir/bufflodock.png"
done

cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=OMA-Dock
Comment=Movable always-on-top icon dock
Comment[ko]=이동 가능한 아이콘 dock
TryExec=$OPT_DIR/OMA-Dock.AppImage
Exec="$OPT_DIR/OMA-Dock.AppImage"
Icon=$ICON
Terminal=false
Categories=Utility;
Keywords=dock;launcher;도크;
StartupWMClass=com.bufflo.bufflodock
EOF
chmod +x "$DESKTOP"
refresh_desktop_and_icon_cache


echo "설치 완료: $OPT_DIR/OMA-Dock.AppImage"
echo "실행: 앱 메뉴에서 OMA-Dock 검색, 또는 터미널에서 bufflodock (cdock 별칭도 됩니다)"
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) echo "주의: ~/.local/bin 이 PATH에 없습니다. 앱 메뉴 실행은 그대로 됩니다." ;;
esac
echo "제거: ./install-appimage.sh --uninstall"
echo "실행이 안 되면 FUSE가 없는 경우입니다: Ubuntu는 sudo apt install -y libfuse2t64, Arch는 sudo pacman -S fuse2"
