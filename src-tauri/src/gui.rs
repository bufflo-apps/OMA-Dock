use crate::{apps, store};
use serde::Serialize;
use gtk::prelude::WidgetExt;
use tauri_plugin_dialog::DialogExt;
use std::{env, fs, path::PathBuf, thread, time::Duration};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};

// ui/index.html의 CSS 값과 맞춰야 한다.
const GAP: f64 = 4.0;
const PAD: f64 = 8.0;
const HANDLE: f64 = 36.0;
/// 하단 버전 표시줄 높이 (ui/style.css의 #version 자리와 맞춤)
const FOOTER: f64 = 14.0;

#[derive(Serialize)]
struct View {
    cols: usize,
    rows: usize,
    show_names: bool,
    cell: u32,
    theme: String,
    language: String,
    items: Vec<ViewItem>,
}

#[derive(Serialize)]
struct ViewItem {
    slot: usize,
    name: String,
    /// 검색용 파일 이름(명령어 항목은 명령어 전체).
    file: String,
    icon: Option<String>,
}

fn fit(window: &WebviewWindow, cols: usize, rows: usize, cell: u32) {
    let side = |n: usize| n as f64 * f64::from(cell) + (n as f64 - 1.0) * GAP + 2.0 * PAD;
    let mut size = LogicalSize::new(side(cols), side(rows) + HANDLE + FOOTER);
    // 격자가 화면보다 크면 창은 화면 안에 맞추고, 안쪽을 스크롤한다.
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
        size.width = size.width.min((screen.width * 0.94).floor());
        size.height = size.height.min((screen.height * 0.9).floor());
    }
    // GTK는 크기 고정 창을 줄이지 못하므로 최소/최대 크기로도 지정한다.
    let _ = window.set_min_size(Some(size));
    let _ = window.set_max_size(Some(size));
    let _ = window.set_size(size);
    // 내용 크기를 지정하지 않으면 GTK가 200px보다 작게 만들지 않는다.
    if let Ok(content) = window.default_vbox() {
        content.set_size_request(size.width as i32, size.height as i32);
    }
}

#[tauri::command]
fn get_view(window: WebviewWindow) -> Result<View, String> {
    let config = store::load()?;
    fit(&window, config.cols, config.rows, config.cell);
    let items = config
        .items
        .iter()
        .map(|i| {
            // 경로는 마지막 파일 이름만, 명령어는 전체를 검색 대상으로 한다.
            let file = match i.kind {
                store::Kind::Path => i.target.rsplit('/').next().unwrap_or_default().to_string(),
                store::Kind::Command => i.target.clone(),
            };
            ViewItem { slot: i.slot, name: i.name.clone(), file, icon: apps::icon_for(i) }
        })
        .collect();
    Ok(View {
        cols: config.cols,
        rows: config.rows,
        show_names: config.show_names,
        cell: config.cell,
        theme: config.theme.clone(),
        language: config.language.clone(),
        items,
    })
}

#[tauri::command]
fn add_paths(paths: Vec<PathBuf>, slot: Option<usize>) -> Result<(), String> {
    let items = paths.iter().map(|p| apps::path_item(p)).collect::<Result<Vec<_>, _>>()?;
    store::update(|config| {
        for (n, item) in items.into_iter().enumerate() {
            config.add(item, slot.map(|s| s + n))?;
        }
        Ok(())
    })
}

/// 입력창으로 등록. dock의 작업 폴더는 의미가 없으므로 `/`나 `~`로 시작할 때만 경로로 본다.
#[tauri::command]
fn add_input(input: String, name: String, slot: usize) -> Result<(), String> {
    let input = input.trim();
    let home = env::var("HOME").unwrap_or_default();
    let expanded = match input.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => input.to_string(),
    };
    let path = std::path::Path::new(&expanded);
    let mut item = if path.is_absolute() && path.exists() {
        apps::path_item(path)?
    } else if input.contains('/') {
        apps::command_item(input)?
    } else {
        apps::resolve_app(input)?
    };
    if !name.trim().is_empty() {
        item.name = name.trim().to_string();
    }
    store::update(|c| c.add(item, Some(slot)).map(drop))
}

#[tauri::command]
fn launch(slot: usize) -> Result<(), String> {
    let config = store::load()?;
    let item = config.items.iter().find(|i| i.slot == slot).ok_or("빈 칸입니다")?;
    apps::launch(item)
}

#[tauri::command]
fn remove(slot: usize) -> Result<(), String> {
    store::update(|c| c.remove(slot).map(drop))
}

/// 빈 문자열이면 기본 아이콘.
#[tauri::command]
fn set_icon(slot: usize, icon: String) -> Result<(), String> {
    let icon = if icon.trim().is_empty() { None } else { Some(apps::custom_icon(&icon)?) };
    store::update(|c| c.set_icon(slot, icon))
}

/// 이미지 파일 선택 창. 취소하면 `None`. 선택 창이 UI 스레드를 쓰므로 async여야 한다.
#[tauri::command]
async fn pick_image(window: WebviewWindow) -> Option<String> {
    window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title(if store::lang_is_ko() { "아이콘 이미지 선택" } else { "Choose icon image" })
        .add_filter("이미지", &["png", "svg", "jpg", "jpeg", "gif", "webp", "ico"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[derive(Serialize)]
struct AppView {
    name: String,
    group: &'static str,
    path: String,
    favorite: bool,
    added: bool,
}

/// 시스템 메뉴에서 고른 앱을 dock에 등록하지 않고 바로 실행한다.
#[tauri::command]
fn launch_app(path: PathBuf) -> Result<(), String> {
    apps::launch(&apps::path_item(&path)?)
}

#[tauri::command]
async fn list_apps() -> Result<Vec<AppView>, String> {
    let favorites = apps::favorites();
    let added: Vec<String> = store::load()?.items.into_iter().map(|i| i.target).collect();
    Ok(apps::installed()
        .into_iter()
        .map(|a| {
            let path = a.path.to_string_lossy().into_owned();
            AppView { favorite: favorites.contains(&a.path), added: added.contains(&path), group: a.group, name: a.name, path }
        })
        .collect())
}

/// 목록의 아이콘은 보일 때마다 하나씩 불러온다.
#[tauri::command]
async fn app_icon(path: String) -> Option<String> {
    apps::icon_for(&apps::path_item(std::path::Path::new(&path)).ok()?)
}

#[tauri::command]
async fn search_programs(query: String) -> Vec<apps::Hit> {
    apps::search(&query)
}

/// 아이콘 없는 항목에 아이콘을 자동으로 붙인다.
#[tauri::command]
async fn auto_icons() -> Result<String, String> {
    apps::auto_icons().map(|r| r.to_string())
}

#[tauri::command]
async fn import_apps(paths: Vec<PathBuf>) -> Result<String, String> {
    apps::import(&paths, false).map(|s| s.to_string())
}

#[tauri::command]
async fn import_favorites() -> Result<String, String> {
    let favorites = apps::favorites();
    if favorites.is_empty() {
        return Err("즐겨찾기 앱을 찾지 못했습니다".into());
    }
    apps::import(&favorites, false).map(|s| s.to_string())
}

/// 설치된 앱을 모두 등록한다. 되돌릴 수 있게 직전 설정을 config.json.bak로 남기고 격자를 키운다.
#[tauri::command]
async fn import_all_apps() -> Result<String, String> {
    apps::import_all()
}

/// 등록되지 않은 프로그램·파일·폴더를 선택 창에서 고른다. 취소하면 빈 목록.
#[tauri::command]
async fn pick_programs(window: WebviewWindow, folder: bool) -> Vec<String> {
    let dialog = window.dialog().file().set_parent(&window);
    let picked = if folder {
        dialog
            .set_title(if store::lang_is_ko() { "폴더 선택" } else { "Choose folder" })
            .blocking_pick_folder()
            .into_iter()
            .collect()
    } else {
        dialog
            .set_title(if store::lang_is_ko() { "프로그램 · 파일 선택" } else { "Choose program / file" })
            .blocking_pick_files()
            .unwrap_or_default()
    };
    picked.into_iter().filter_map(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect()
}

/// 테마·언어 저장 (상단 오른쪽 🎨와 언어 선택).
#[tauri::command]
fn set_prefs(theme: String, language: String) -> Result<(), String> {
    if !store::THEMES.contains(&theme.as_str()) {
        return Err(format!("unknown theme: {theme}"));
    }
    if language != "en" && language != "ko" {
        return Err(format!("unknown language: {language}"));
    }
    store::update(|c| {
        c.theme = theme;
        c.language = language;
        Ok(())
    })
}

#[tauri::command]
fn set_show_names(on: bool) -> Result<(), String> {
    store::update(|c| {
        c.show_names = on;
        Ok(())
    })
}

#[tauri::command]
fn set_cell(px: u32) -> Result<(), String> {
    store::update(|c| c.set_cell(px))
}

#[tauri::command]
fn swap(from: usize, to: usize) -> Result<(), String> {
    store::update(|c| {
        c.swap(from, to);
        Ok(())
    })
}

/// 작은 격자에서도 메뉴와 입력창이 보이도록, 열려 있는 동안 창을 키운다.
#[tauri::command]
fn overlay(window: WebviewWindow, open: bool) -> Result<(), String> {
    let config = store::load()?;
    let (cols, rows) = if open { (config.cols.max(4), config.rows.max(6)) } else { (config.cols, config.rows) };
    fit(&window, cols, rows, config.cell);
    Ok(())
}

#[tauri::command]
fn autostart_enabled() -> bool {
    store::autostart_enabled()
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    store::set_autostart(on)
}

#[tauri::command]
fn set_grid(size: String) -> Result<(), String> {
    let (cols, rows) = store::parse_grid(&size).ok_or("10*3 형식으로 입력하세요")?;
    store::update(|c| c.set_grid(cols, rows))
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// 설정 파일이 바뀌면(CLI 등) UI에 알리고, 창 위치가 바뀌면 저장한다.
fn watch(window: WebviewWindow, track_position: bool) {
    thread::spawn(move || {
        let stamp = || fs::metadata(store::path()).and_then(|m| m.modified()).ok();
        let mut seen = stamp();
        let mut saved = store::load().ok().and_then(|c| c.position);
        let mut moving = saved;
        loop {
            thread::sleep(Duration::from_millis(500));
            // Wayland 창은 위치를 알 수 없어 항상 0,0이 오므로 저장하지 않는다.
            let now = window.outer_position().ok().filter(|_| track_position).map(|p| (p.x, p.y));
            // 이동이 멈춘 뒤(연속 두 번 같은 값) 한 번만 저장한다.
            if now.is_some() && now == moving && now != saved {
                let _ = store::update(|c| {
                    c.position = now;
                    Ok(())
                });
                saved = now;
            }
            moving = now;
            let current = stamp();
            if current != seen {
                seen = current;
                let _ = window.emit("config-changed", ());
            }
        }
    });
}

/// GDK가 X11(XWayland 포함)로 창을 만드는지. `GDK_BACKEND`는 우선순위 목록이다.
fn uses_x11(backend: Option<&str>, wayland_session: bool) -> bool {
    match backend.and_then(|b| b.split(',').next()) {
        Some("x11") => true,
        None | Some("" | "*") => !wayland_session,
        Some(_) => false,
    }
}

pub fn run() -> Result<(), String> {
    // Wayland 네이티브 창은 위치 저장과 '항상 위'가 불가능해서 XWayland를 쓴다.
    // GDK_BACKEND를 직접 지정하면 그 값을 따른다.
    if env::var_os("GDK_BACKEND").is_none() && env::var_os("DISPLAY").is_some() {
        env::set_var("GDK_BACKEND", "x11");
        env::set_var(crate::BACKEND_MARK, "1");
    }

    let x11 = uses_x11(env::var("GDK_BACKEND").ok().as_deref(), env::var_os("WAYLAND_DISPLAY").is_some());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![get_view, add_paths, add_input, launch, launch_app, remove, swap, set_grid, set_show_names, set_cell, set_icon, pick_image, pick_programs, list_apps, auto_icons, import_all_apps, search_programs, app_icon, import_apps, import_favorites, overlay, autostart_enabled, set_autostart, set_prefs, quit])
        .setup(move |app| {
            let window = app.get_webview_window("main").ok_or("main 창이 없습니다")?;
            let config = store::load()?;
            fit(&window, config.cols, config.rows, config.cell);
            if let Some((x, y)) = config.position.filter(|_| x11) {
                // 모니터 구성이 바뀌어 화면 밖이 된 위치는 무시한다.
                let visible = window.available_monitors()?.iter().any(|m| {
                    let (p, s) = (m.position(), m.size());
                    x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
                });
                if visible {
                    window.set_position(PhysicalPosition::new(x, y))?;
                }
            }
            window.show()?;
            watch(window, x11);
            Ok(())
        })
        .on_window_event(|window, event| {
            // dock은 메뉴의 '종료'로 끝낸다. 닫기 요청도 그대로 종료.
            if let WindowEvent::CloseRequested { .. } = event {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::uses_x11;

    #[test]
    fn position_is_tracked_only_on_x11() {
        assert!(uses_x11(Some("x11"), true));
        assert!(uses_x11(None, false));
        assert!(!uses_x11(None, true));
        assert!(!uses_x11(Some("wayland"), true));
        assert!(!uses_x11(Some("wayland,x11"), true));
    }
}
