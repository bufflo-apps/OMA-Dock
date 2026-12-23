# OMA-Dock

A small, movable, always-on-top icon dock for Linux (Rust + Tauri 2).
OMA-Dock is the renamed successor of **cdock** — all cdock features are kept,
and your existing settings are picked up as-is.

**Settings stay compatible:** OMA-Dock reads and writes the same
`~/.config/cdock/config.json` as cdock, so your registered icons, grid size,
cell size, window position and autostart setting carry over. The `cdock`
command is kept as an alias, so old scripts keep working.
Quit the old cdock before starting OMA-Dock — both watch the same config file.

## Install (AppImage)

```bash
./build-appimage.sh --install-deps --install
```

This builds the AppImage and installs it to `~/.local/opt/bufflodock/`,
with `bufflodock` (and `cdock`) commands in `~/.local/bin` and an app-menu entry.
Works on Ubuntu and Arch Linux. Remove with `./install-appimage.sh --uninstall`
(settings in `~/.config/cdock` are kept).

Or build only: `cargo build --release --manifest-path src-tauri/Cargo.toml`

## Use

| Action | How |
|---|---|
| Run | `bufflodock` (or `cdock`) |
| Register | Drag a file, folder or `.desktop` onto a cell |
| Launch | Click an icon |
| Find & register | Click an empty cell → type a name (installed apps and commands are suggested, ↑↓ Enter or click) |
| Rearrange | Drag an icon to another cell |
| Move the dock | Drag the top handle or an empty cell |
| System menu | `▦ System menu` at the top left → click an app (search + Enter launches the first match) |
| Add installed apps | ☰ → Add from system app menu… (category, search, check) |
| Add all installed apps | Right-click → Add all installed apps (grid grows, previous config saved as `config.json.bak`) |
| Add favorites | Right-click → ★ Add favorite apps |
| Unregistered program | Empty cell → Find program… (picker), or right-click → Find program / file to add… |
| Search by name | Type in the dock to filter (↑↓←→ move, Enter launch, Esc clear, Ctrl+F) |
| Auto-find icons | ☰ → Find icons automatically (`bufflodock icons auto`) |
| Change icon | Right-click an icon → Change icon… (file, name, default), or drop an image onto it |
| Theme | 🎨 at the top right — 6 Bufflo themes (Dark Green, Navy, Dark Gray, Cafe Caramel, Light Gray, Slate Blue), saved |
| Language | Top right selector — English by default, 한국어 available, saved |
| Delete / grid size (`10*3`) / autostart / quit | Right-click menu |

The version is shown in small text at the bottom corner (`OMA-Dock v0.1.0`).

## Commands

```bash
bufflodock add firefox                       # installed app name
bufflodock add ~/Documents                   # file/folder path
bufflodock add -n Update -i system-software-update -c 'konsole -e sudo apt update'
bufflodock list
bufflodock remove 3
bufflodock run 1
bufflodock apps firefox                      # find installed apps
bufflodock import --favorites                # register favorites (KDE, GNOME, XFCE)
bufflodock import --all                      # register all installed apps
bufflodock import firefox 'Kate'             # register some
bufflodock icon 1 ~/Pictures/my.png          # 'default' to reset
bufflodock grid '10*3'
bufflodock autostart on                      # off to disable
bufflodock theme navy                        # dark-green navy dark-gray caramel light-gray slate
bufflodock lang ko                           # en (default) or ko
```

Options (`-c -n -i -s`) go before the target. Changes apply to the running dock immediately.

## Notes

- Settings: `~/.config/cdock/config.json` (same file as cdock, on purpose)
- Runs under XWayland so window position saving and always-on-top work.
  For native Wayland: `GDK_BACKEND=wayland bufflodock` (position/always-on-top may not work).
- Arch / XFCE dependencies: `sudo pacman -S --needed webkit2gtk-4.1 gtk3 glib2 xdg-utils`
  (building also needs `rust`, `base-devel`).

## Packages

**Debian / Ubuntu**

```bash
packaging/build-deb.sh
sudo apt install ./dist/bufflodock_0.1.0_amd64.deb
```

**Arch Linux**

```bash
cd packaging/arch && makepkg -si
```

Remove with `sudo apt remove bufflodock` / `sudo pacman -R bufflodock`.

---

# OMA-Dock (한국어)

아이콘만 모아놓은 이동 가능한 dock (Rust + Tauri 2, Linux).
**cdock의 새 이름**이며, cdock 기능은 전부 그대로 있고 기존 설정도 그대로 이어받습니다.

**설정 호환:** cdock과 같은 `~/.config/cdock/config.json`을 읽고 쓰므로
등록한 아이콘·격자 크기·칸 크기·창 위치·자동 시작 설정이 그대로 넘어옵니다.
`cdock` 명령어 별칭도 유지돼 옛 스크립트가 그대로 됩니다.
같은 설정 파일을 보므로, OMA-Dock을 켜기 전에 옛 cdock은 종료하세요.

## 설치 (AppImage)

```bash
./build-appimage.sh --install-deps --install
```

AppImage를 빌드해 `~/.local/opt/bufflodock/`에 설치하고,
`~/.local/bin`에 `bufflodock`(과 `cdock` 별칭) 명령어와 앱 메뉴 항목을 만듭니다.
Ubuntu·Arch Linux 둘 다 됩니다. 제거는 `./install-appimage.sh --uninstall`
(설정 `~/.config/cdock`은 남습니다).

빌드만 하려면: `cargo build --release --manifest-path src-tauri/Cargo.toml`

## 사용

| 동작 | 방법 |
|---|---|
| 실행 | `bufflodock` (또는 `cdock`) |
| 등록 | 파일·폴더·`.desktop`을 칸에 끌어다 놓기 |
| 앱 실행 | 아이콘 클릭 |
| 찾아서 등록 | 빈 칸 클릭 → 이름 입력(설치된 앱·명령어 후보가 뜸, ↑↓ Enter 또는 클릭) |
| 자리 바꾸기 | 아이콘을 다른 칸으로 끌기 |
| dock 이동 | 위쪽 손잡이나 빈 칸 끌기 |
| 시스템 메뉴에서 앱 실행 | 왼쪽 위 `▦ 시스템 메뉴` → 앱 이름 클릭 (검색 후 Enter는 첫 항목 실행) |
| 설치된 앱 전체·일부 등록 | ☰ → 시스템 앱 메뉴에서 추가… (분류 선택, 이름 검색, 체크) |
| 설치된 앱 전부 등록 | 우클릭 → 설치된 앱 전부 등록 (칸이 모자라면 격자 자동 확장, 직전 설정은 `config.json.bak`) |
| 즐겨찾기 앱 등록 | 우클릭 → ★ 즐겨찾기 앱 등록 |
| 등록 안 된 프로그램 | 빈 칸 클릭 → 프로그램 찾기…(선택 창), 또는 우클릭 → 프로그램·파일 찾아서 추가… |
| 이름 검색 | dock에서 글자를 치면 일치하는 항목만 모아 보임 (↑↓←→ 이동, Enter 실행, Esc 해제, Ctrl+F) |
| 아이콘 자동 찾기 | ☰ → 아이콘 자동 찾기 (`bufflodock icons auto`) |
| 아이콘 변경 | 아이콘 우클릭 → 아이콘 변경… (파일 선택, 이름 입력, 기본값), 또는 이미지를 아이콘 위로 끌어다 놓기 |
| 테마 | 상단 오른쪽 🎨 — Bufflo 공통 테마 6종(다크그린·곤색·다크그레이·카페 카라멜·연한그레이·슬레이트), 저장됨 |
| 언어 | 상단 오른쪽 선택 — 기본 영어, 한국어 전환 가능, 저장됨 |
| 삭제 / 크기 선택·입력(`10*3`) / 시작 시 실행 / 종료 | 우클릭 메뉴 |

버전은 하단 구석에 작게 표시됩니다 (`OMA-Dock v0.1.0`).

## 명령어

위 영어 명령어 표와 같습니다. `bufflodock theme navy`, `bufflodock lang ko`가 새로 생겼고,
옵션(`-c -n -i -s`)은 대상보다 앞에 적습니다. 실행 중인 dock에는 바로 반영됩니다.

## 참고

- 설정: `~/.config/cdock/config.json` (일부러 cdock과 같은 파일)
- 창 위치 저장과 '항상 위'를 위해 XWayland로 실행합니다.
  네이티브 Wayland를 원하면 `GDK_BACKEND=wayland bufflodock`.
- Arch Linux / XFCE 의존 패키지: `sudo pacman -S --needed webkit2gtk-4.1 gtk3 glib2 xdg-utils`
  (빌드에는 `rust`, `base-devel`도 필요).
- .deb·Arch 패키지 만드는 법은 위 영어 부분과 같습니다.

## v2 (2026-12-23)

Progress status window for long work (task name, current item, real % with bar and done/total where known, indeterminate bar where not — never a fake %), plus completion and failure notifications. Existing preview/confirm flows, design, menus and features unchanged; nothing runs automatically. Previous version v1 should not be built.
