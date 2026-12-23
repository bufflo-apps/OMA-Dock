//! .desktop 파일 해석, 아이콘 찾기, 실행.

use crate::store::{Item, Kind};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    env, fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default())
}

/// `[group]` 안의 `key=value`를 읽는다.
fn ini_value(text: &str, group: &str, key: &str) -> Option<String> {
    let header = format!("[{group}]");
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == header;
        } else if inside {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn desktop_value(text: &str, key: &str) -> Option<String> {
    ini_value(text, "Desktop Entry", key)
}

fn localized_name(text: &str) -> Option<String> {
    let lang = env::var("LC_ALL")
        .or_else(|_| env::var("LC_MESSAGES"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    let lang = lang.split(['_', '.']).next().unwrap_or("");
    desktop_value(text, &format!("Name[{lang}]")).or_else(|| desktop_value(text, "Name"))
}

fn is_desktop(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "desktop")
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// 설치된 앱 이름(`firefox`, `org.kde.konsole`)으로 .desktop 파일을 찾는다.
fn find_desktop(id: &str) -> Option<PathBuf> {
    if id.is_empty() || id.contains(['/', ' ']) {
        return None;
    }
    let data_home = env::var_os("XDG_DATA_HOME").map_or_else(|| home().join(".local/share"), PathBuf::from);
    let data_dirs = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let file = format!("{}.desktop", id.trim_end_matches(".desktop"));
    std::iter::once(data_home)
        .chain(env::split_paths(&data_dirs))
        .chain([PathBuf::from("/var/lib/snapd/desktop"), "/var/lib/flatpak/exports/share".into()])
        .map(|d| d.join("applications").join(&file))
        .find(|p| p.is_file())
}

pub struct App {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    /// 시스템 앱 메뉴의 대분류(인터넷, 사무, 개발 …)
    pub group: &'static str,
}

/// freedesktop 메뉴 규격의 대표 카테고리 → 표시 분류. 앞에 있는 것이 우선한다.
const GROUPS: [(&str, &str); 13] = [
    ("Settings", "설정"),
    ("System", "시스템"),
    ("Network", "인터넷"),
    ("Office", "사무"),
    ("Development", "개발"),
    ("Graphics", "그래픽"),
    ("AudioVideo", "멀티미디어"),
    ("Audio", "멀티미디어"),
    ("Video", "멀티미디어"),
    ("Game", "게임"),
    ("Education", "교육"),
    ("Science", "과학"),
    ("Utility", "유틸리티"),
];

fn menu_group(text: &str) -> &'static str {
    let categories = desktop_value(text, "Categories").unwrap_or_default();
    let list: Vec<&str> = categories.split(';').collect();
    GROUPS.iter().find(|(key, _)| list.contains(key)).map_or("기타", |(_, label)| label)
}

fn data_dirs() -> Vec<PathBuf> {
    let data_home = env::var_os("XDG_DATA_HOME").map_or_else(|| home().join(".local/share"), PathBuf::from);
    let data_dirs = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    std::iter::once(data_home)
        .chain(env::split_paths(&data_dirs))
        .chain([
            PathBuf::from("/var/lib/snapd/desktop"),
            "/var/lib/flatpak/exports/share".into(),
            home().join(".local/share/flatpak/exports/share"),
        ])
        .collect()
}

fn in_path(program: &str) -> bool {
    if program.contains('/') {
        return is_executable(Path::new(program));
    }
    env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| is_executable(&d.join(program))))
}

/// 앱 메뉴에 보이는 항목인지(NoDisplay, OnlyShowIn, TryExec 규칙).
fn shown_in_menu(text: &str) -> bool {
    if desktop_value(text, "Type").as_deref() != Some("Application") {
        return false;
    }
    if ["NoDisplay", "Hidden"].iter().any(|k| desktop_value(text, k).as_deref() == Some("true")) {
        return false;
    }
    let current = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let current: Vec<&str> = current.split(':').filter(|s| !s.is_empty()).collect();
    let listed = |key| desktop_value(text, key).map(|v| v.split(';').filter(|s| !s.is_empty()).any(|d| current.contains(&d)));
    if listed("OnlyShowIn") == Some(false) || listed("NotShowIn") == Some(true) {
        return false;
    }
    desktop_value(text, "TryExec").is_none_or(|t| in_path(&t))
}

fn collect_apps(dir: &Path, prefix: &str, out: &mut Vec<App>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let file = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_apps(&path, &format!("{prefix}{file}-"), out);
        } else if is_desktop(&path) {
            let id = format!("{prefix}{file}");
            if out.iter().any(|a| a.id == id) {
                continue; // 앞선 디렉터리(사용자 폴더)가 우선
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            if shown_in_menu(&text) {
                let name = localized_name(&text).unwrap_or_else(|| id.clone());
                let group = menu_group(&text);
                out.push(App { id, name, path, group });
            }
        }
    }
}

/// 시스템에 설치되어 앱 메뉴에 보이는 프로그램, 이름순.
pub fn installed() -> Vec<App> {
    let mut apps = Vec::new();
    for dir in data_dirs() {
        collect_apps(&dir.join("applications"), "", &mut apps);
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

/// 앱 id(`firefox.desktop`, `firefox`)나 이름으로 설치된 앱을 찾는다.
pub fn find_installed(query: &str) -> Option<App> {
    let q = query.trim().to_lowercase();
    let q_id = q.trim_end_matches(".desktop");
    installed().into_iter().find(|a| {
        a.id.trim_end_matches(".desktop").to_lowercase() == q_id || a.name.to_lowercase() == q
    })
}

/// 검색 결과 한 줄. 앱이면 `target`이 .desktop 경로, 명령어면 프로그램 이름.
#[derive(serde::Serialize)]
pub struct Hit {
    pub name: String,
    pub target: String,
    pub app: bool,
}

/// 이름 일부로 설치된 앱(이름·id)과 PATH의 실행 파일을 찾는다. 앱이 먼저 나온다.
pub fn search(query: &str) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut apps: Vec<(bool, App)> = installed()
        .into_iter()
        .filter_map(|a| {
            let (name, id) = (a.name.to_lowercase(), a.id.to_lowercase());
            (name.contains(&q) || id.contains(&q)).then(|| (!(name.starts_with(&q) || id.starts_with(&q)), a))
        })
        .collect();
    apps.sort_by_key(|(weak, _)| *weak); // 안정 정렬: 접두사 일치가 위, 이름순 유지
    let mut hits: Vec<Hit> = apps
        .into_iter()
        .take(8)
        .map(|(_, a)| Hit { name: a.name, target: a.path.to_string_lossy().into_owned(), app: true })
        .collect();

    let mut commands: Vec<String> = Vec::new();
    for dir in env::var_os("PATH").iter().flat_map(env::split_paths) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.to_lowercase().starts_with(&q) && is_executable(&entry.path()) && !commands.contains(&name) {
                commands.push(name);
            }
        }
    }
    commands.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    hits.extend(commands.into_iter().take(6).map(|name| Hit { target: name.clone(), name, app: false }));
    hits
}

/// 데스크톱 환경의 즐겨찾기 앱(순서대로). KDE는 kactivitymanagerd, GNOME 계열은 gsettings.
pub fn favorites() -> Vec<PathBuf> {
    let mut ids: Vec<String> = Vec::new();
    fn push(ids: &mut Vec<String>, id: &str) {
        if !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
    }
    let stats = fs::read_to_string(home().join(".config/kactivitymanagerd-statsrc")).unwrap_or_default();
    let mut in_favorites = false;
    for line in stats.lines().map(str::trim) {
        if line.starts_with('[') {
            in_favorites = line.starts_with("[Favorites-");
        } else if let Some(list) = line.strip_prefix("ordering=").filter(|_| in_favorites) {
            for entry in list.split(',') {
                match entry.split_once(':') {
                    Some(("applications", id)) => push(&mut ids, id),
                    _ if entry.starts_with("file://") => push(&mut ids, &entry["file://".len()..]),
                    _ => {}
                }
            }
        }
    }
    if ids.is_empty() {
        let panel = home().join(".config/xfce4/panel");
        let mut files: Vec<PathBuf> = fs::read_dir(panel)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("whiskermenu-") && n.to_string_lossy().ends_with(".rc")))
            .collect();
        files.sort();
        for file in files {
            for id in whisker_favorites(&fs::read_to_string(file).unwrap_or_default()) {
                push(&mut ids, &id);
            }
        }
    }
    if ids.is_empty() {
        let out = Command::new("gsettings").args(["get", "org.gnome.shell", "favorite-apps"]).output();
        if let Some(out) = out.ok().filter(|o| o.status.success()) {
            for id in String::from_utf8_lossy(&out.stdout).split('\'').skip(1).step_by(2) {
                push(&mut ids, id);
            }
        }
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for id in ids {
        let path = if id.starts_with('/') { Some(PathBuf::from(&id)).filter(|p| p.is_file()) } else { find_desktop(&id) };
        if let Some(path) = path.filter(|p| !found.contains(p)) {
            found.push(path);
        }
    }
    found
}

/// XFCE Whisker 메뉴 설정(`favorites=a.desktop,b.desktop`)에서 앱 id를 읽는다.
fn whisker_favorites(text: &str) -> Vec<String> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("favorites="))
        .map(|v| v.split(',').map(str::trim).filter(|s| s.ends_with(".desktop")).map(String::from).collect())
        .unwrap_or_default()
}

/// xfconf의 `/Net/IconThemeName`.
fn xfce_icon_theme() -> Option<String> {
    let xml = fs::read_to_string(home().join(".config/xfce4/xfconf/xfce-perchannel-xml/xsettings.xml")).ok()?;
    let rest = &xml[xml.find("name=\"IconThemeName\"")?..];
    let value = &rest[rest.find("value=\"")? + 7..];
    Some(value[..value.find('"')?].to_string()).filter(|v| !v.is_empty())
}

#[derive(Default)]
pub struct Summary {
    pub added: usize,
    pub duplicate: usize,
    pub no_room: usize,
    pub grown_to: Option<(usize, usize)>,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ko = crate::store::lang_is_ko();
        if ko {
            write!(f, "{}개 등록", self.added)?;
        } else {
            write!(f, "Added {}", self.added)?;
        }
        if let Some((cols, rows)) = self.grown_to {
            if ko {
                write!(f, "(격자를 {cols}×{rows}로 확장)")?;
            } else {
                write!(f, " (grid grown to {cols}×{rows})")?;
            }
        }
        if self.duplicate > 0 {
            if ko {
                write!(f, ", 이미 있음 {}개", self.duplicate)?;
            } else {
                write!(f, ", {} already there", self.duplicate)?;
            }
        }
        if self.no_room > 0 {
            if ko {
                write!(f, ", 빈 칸 부족 {}개(크기를 늘려 보세요)", self.no_room)?;
            } else {
                write!(f, ", {} did not fit (make the grid bigger)", self.no_room)?;
            }
        }
        Ok(())
    }
}

/// 여러 항목을 첫 빈 칸부터 등록한다. 이미 등록된 대상은 건너뛰고, `grow`면 칸이 모자랄 때 격자를 키운다.
pub fn import(paths: &[PathBuf], grow: bool) -> Result<Summary, String> {
    let items: Vec<Item> = paths.iter().filter_map(|p| path_item(p).ok()).collect();
    crate::store::update(|config| {
        let mut summary = Summary::default();
        if grow {
            let new = items.iter().filter(|n| config.items.iter().all(|i| i.target != n.target)).count();
            let before = (config.cols, config.rows);
            config.grow_for(new);
            if (config.cols, config.rows) != before {
                summary.grown_to = Some((config.cols, config.rows));
            }
        }
        for item in items {
            if config.items.iter().any(|i| i.target == item.target) {
                summary.duplicate += 1;
            } else if config.add(item, None).is_ok() {
                summary.added += 1;
            } else {
                summary.no_room += 1;
            }
        }
        Ok(summary)
    })
}

/// 설치된 앱 전부 등록(필요하면 격자 확장). 실행 전 설정을 `config.json.bak`로 백업한다.
pub fn import_all() -> Result<String, String> {
    let _ = fs::copy(crate::store::path(), crate::store::dir().join("config.json.bak"));
    let paths: Vec<PathBuf> = installed().into_iter().map(|a| a.path).collect();
    import(&paths, true).map(|s| s.to_string())
}

pub fn path_item(path: &Path) -> Result<Item, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !path.exists() {
        return Err(format!("파일이 없습니다: {}", path.display()));
    }
    let target = path.to_str().ok_or("UTF-8이 아닌 경로는 지원하지 않습니다")?.to_string();
    let desktop_name = is_desktop(&path)
        .then(|| fs::read_to_string(&path).ok())
        .flatten()
        .and_then(|t| localized_name(&t));
    let name = desktop_name
        .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| target.clone());
    Ok(Item { slot: 0, kind: Kind::Path, target, name, icon: None })
}

/// 명령어에서 실제 프로그램 이름을 찾는다. `systemd-run --user -p X=1 firefox`,
/// `env A=1 nice -n 5 firefox` 같은 앞붙이(래퍼)와 옵션은 건너뛴다.
fn program_word(command: &str) -> Option<&str> {
    const WRAPPERS: [&str; 12] = [
        "systemd-run", "env", "nice", "ionice", "nohup", "setsid", "sudo", "taskset", "timeout",
        "prlimit", "cpulimit", "firejail",
    ];
    let mut words = command.split_whitespace().peekable();
    let mut wrapped = false;
    let mut first = None;
    while let Some(w) = words.next() {
        first.get_or_insert(w);
        let base = w.rsplit('/').next().unwrap_or(w);
        if WRAPPERS.contains(&base) {
            wrapped = true;
            continue;
        }
        if wrapped && (w.starts_with('-') || w.contains('=')) {
            // 옵션 값이 따로 오는 형태(-p X=1, -n 5)는 값도 건너뛴다.
            if w.starts_with('-') && !w.contains('=') && w.len() == 2 {
                if let Some(v) = words.peek() {
                    if !v.starts_with('-') && (v.contains('=') || v.parse::<f64>().is_ok()) {
                        words.next();
                    }
                }
            }
            continue;
        }
        if !wrapped && w.contains('=') && !w.starts_with('/') {
            continue; // VAR=값 firefox
        }
        return Some(w);
    }
    first
}

pub fn command_item(command: &str) -> Result<Item, String> {
    let command = command.trim();
    let first = program_word(command).ok_or("빈 명령어입니다")?;
    let name = first.rsplit('/').next().unwrap_or(first).to_string();
    Ok(Item { slot: 0, kind: Kind::Command, target: command.into(), name, icon: None })
}

/// 설치된 앱 이름이면 그 앱, 아니면 셸 명령어.
pub fn resolve_app(input: &str) -> Result<Item, String> {
    match find_desktop(input) {
        Some(desktop) => path_item(&desktop),
        None => command_item(input),
    }
}

/// 경로 → 설치된 앱 이름 → 셸 명령어 순으로 해석한다.
pub fn resolve(input: &str) -> Result<Item, String> {
    if Path::new(input).exists() {
        path_item(Path::new(input))
    } else {
        resolve_app(input)
    }
}

fn icon_theme() -> String {
    fs::read_to_string(home().join(".config/kdeglobals"))
        .ok()
        .and_then(|t| ini_value(&t, "Icons", "Theme"))
        .or_else(xfce_icon_theme)
        .or_else(|| {
            let t = fs::read_to_string(home().join(".config/gtk-3.0/settings.ini")).ok()?;
            ini_value(&t, "Settings", "gtk-icon-theme-name")
        })
        .unwrap_or_else(|| "breeze".into())
}

fn themed(name: &str) -> Option<PathBuf> {
    if Path::new(name).is_absolute() {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    let theme = icon_theme();
    [theme.as_str(), "breeze", "Adwaita", "hicolor"].iter().find_map(|t| {
        freedesktop_icons::lookup(name)
            .with_theme(t)
            .with_size(48)
            .with_cache()
            .find()
    })
}

/// 웹뷰가 못 읽는 형식(xpm 등)을 gdk-pixbuf로 읽어 PNG data URL로 바꾼다.
fn pixbuf_png(path: &Path) -> Option<String> {
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(path, 128, 128, true).ok()?;
    let bytes = pixbuf.save_to_bufferv("png", &[]).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

/// 실행 파일 이름(`remote-setup`)으로, 같은 Exec를 쓰는 설치된 앱의 아이콘 이름을 찾는다.
fn exec_icons() -> &'static std::collections::HashMap<String, String> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    const GENERIC: [&str; 12] = ["sh", "bash", "env", "xdg-open", "python", "python3", "java", "flatpak", "snap", "gio", "wine", "sudo"];
    MAP.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for app in installed() {
            let Ok(text) = fs::read_to_string(&app.path) else { continue };
            let (Some(exec), Some(icon)) = (desktop_value(&text, "Exec"), desktop_value(&text, "Icon")) else { continue };
            let program = exec.split_whitespace().find(|w| !w.contains('=') && *w != "env").unwrap_or("");
            let base = program.trim_matches('"').rsplit('/').next().unwrap_or("").to_lowercase();
            if !base.is_empty() && !GENERIC.contains(&base.as_str()) {
                map.entry(base).or_insert(icon);
            }
        }
        map
    })
}

/// 설치된 앱 아이콘 파일 색인(이름 → 가장 좋은 파일).
struct IconIndex {
    by_name: std::collections::HashMap<String, PathBuf>,
    names: Vec<String>,
}

fn icon_size_rank(path: &Path) -> u32 {
    match path.extension().and_then(|e| e.to_str()) {
        Some("svg") => 0,
        Some("xpm") => 1000,
        _ => {
            // 48~64px 근처가 좋다. 경로에서 `48x48`, `64` 같은 폴더 이름을 읽는다.
            let size = path
                .components()
                .filter_map(|c| c.as_os_str().to_str()?.split(['x', '@']).next()?.parse::<u32>().ok())
                .last()
                .unwrap_or(48);
            1 + size.abs_diff(64)
        }
    }
}

fn walk_icons(dir: &Path, depth: u32, in_apps: bool, best: &mut std::collections::HashMap<String, (u32, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth < 6 {
                walk_icons(&path, depth + 1, in_apps || name == "apps", best);
            }
        } else if in_apps {
            let Some((stem, ext)) = name.rsplit_once('.') else { continue };
            if matches!(ext, "svg" | "png" | "xpm") {
                let rank = icon_size_rank(&path);
                let slot = best.entry(stem.to_lowercase()).or_insert((u32::MAX, path.clone()));
                if rank < slot.0 {
                    *slot = (rank, path);
                }
            }
        }
    }
}

fn icon_index() -> &'static IconIndex {
    static INDEX: std::sync::OnceLock<IconIndex> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut best = std::collections::HashMap::new();
        for dir in data_dirs() {
            walk_icons(&dir.join("icons"), 0, false, &mut best);
        }
        walk_icons(&home().join(".icons"), 0, false, &mut best);
        walk_icons(Path::new("/usr/share/pixmaps"), 0, true, &mut best);
        let by_name: std::collections::HashMap<_, _> = best.into_iter().map(|(k, (_, p))| (k, p)).collect();
        let mut names: Vec<String> = by_name.keys().cloned().collect();
        names.sort();
        IconIndex { by_name, names }
    })
}

/// 이름 `remote-setup`에서 아이콘 이름 후보를 만든다: 원본, 군더더기 뺀 이름, 구분자 변형.
fn icon_name_variants(name: &str) -> Vec<String> {
    const SUFFIX: [&str; 12] = ["-setup", "-install", "-installer", "-launcher", "-gui", "-cli", "-client", "-bin", "-app", "-desktop", "-start", "-run"];
    let mut base = name.to_lowercase();
    for ext in [".sh", ".py", ".appimage", ".exe", ".bin", ".run", ".pl", ".rb"] {
        if let Some(stripped) = base.strip_suffix(ext) {
            base = stripped.to_string();
        }
    }
    let mut out = vec![base.clone()];
    let mut stem = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-' || c == '_').to_string();
    for suffix in SUFFIX {
        if let Some(s) = stem.strip_suffix(suffix) {
            stem = s.to_string();
        }
    }
    for v in [stem.clone(), stem.replace('-', "_"), stem.replace('_', "-"), stem.replace(['-', '_', ' '], "")] {
        if v.len() >= 3 && !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// 이름이 비슷한 설치된 아이콘 파일을 찾는다. 정확히 같은 이름 → 단어별 → 부분 일치 순.
fn fuzzy_icon(name: &str) -> Option<PathBuf> {
    const STOP: [&str; 16] = ["app", "bin", "run", "setup", "install", "tool", "tools", "gui", "cli", "the", "for", "and", "new", "test", "my", "start"];
    let index = icon_index();
    let variants = icon_name_variants(name);
    if let Some(p) = variants.iter().filter(|v| v.len() >= 3).find_map(|v| index.by_name.get(v)) {
        return Some(p.clone());
    }
    let mut tokens: Vec<String> = variants
        .iter()
        .flat_map(|v| v.split(|c: char| !c.is_alphanumeric()).map(String::from).collect::<Vec<_>>())
        .filter(|t| t.chars().count() >= 3 && !STOP.contains(&t.as_str()))
        .collect();
    tokens.sort_by_key(|t| std::cmp::Reverse(t.len()));
    tokens.dedup();
    if let Some(p) = tokens.iter().find_map(|t| index.by_name.get(t)) {
        return Some(p.clone());
    }
    // 부분 일치는 오탐이 많아 4글자 이상일 때만, 가장 짧은(가장 가까운) 이름을 고른다.
    let contains = |needle: &str| index.names.iter().filter(|n| n.contains(needle)).min_by_key(|n| n.len());
    variants
        .iter()
        .chain(tokens.iter())
        .filter(|v| v.chars().count() >= 4)
        .find_map(|v| contains(v))
        .and_then(|n| index.by_name.get(n).cloned())
}

/// 실행 파일 주변(같은 폴더, 상위 3단계, icons/assets 등 하위 폴더)의 이미지.
fn nearby_icon(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let mut dir = path.parent();
    for _ in 0..4 {
        let d = dir?;
        for sub in ["", "icons", "icon", "assets", "img", "images", "resources", "res", "share/icons"] {
            for base in [stem.as_str(), "icon", "logo", "app"] {
                for ext in ["png", "svg", "ico", "xpm"] {
                    let p = d.join(sub).join(format!("{base}.{ext}"));
                    if p.is_file() && data_url(&p).is_some() {
                        return Some(p);
                    }
                }
            }
        }
        dir = d.parent().filter(|p| p.components().count() > 3); // /home/user 위로는 올라가지 않는다
    }
    None
}

/// 아이콘이 없는 항목에 붙일 아이콘 파일 경로.
pub fn find_icon_for(item: &Item) -> Option<String> {
    let found = match item.kind {
        Kind::Path if is_executable(Path::new(&item.target)) => nearby_icon(Path::new(&item.target)),
        _ => None,
    };
    found
        .or_else(|| fuzzy_icon(&item.name))
        .or_else(|| match item.kind {
            Kind::Path => Path::new(&item.target).file_name().and_then(|n| fuzzy_icon(&n.to_string_lossy())),
            Kind::Command => None,
        })
        .map(|p| p.to_string_lossy().into_owned())
}

pub struct AutoReport {
    pub found: Vec<(String, String)>,
    pub missing: Vec<String>,
}

impl std::fmt::Display for AutoReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ko = crate::store::lang_is_ko();
        if ko {
            write!(f, "아이콘 {}개 붙임", self.found.len())?;
        } else {
            write!(f, "Icons set for {}", self.found.len())?;
        }
        if !self.missing.is_empty() {
            let shown: Vec<&str> = self.missing.iter().take(5).map(String::as_str).collect();
            let more = self.missing.len().saturating_sub(5);
            if ko {
                write!(f, ", 못 찾음 {}개({}{})", self.missing.len(), shown.join(", "), if more > 0 { format!(" 외 {more}") } else { String::new() })?;
            } else {
                write!(f, ", not found for {} ({}{})", self.missing.len(), shown.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })?;
            }
        }
        Ok(())
    }
}

/// 아이콘이 없는(글자 타일로 보이는) 항목에 아이콘을 찾아 설정에 저장한다. 직전 설정은 config.json.bak.
pub fn auto_icons() -> Result<AutoReport, String> {
    let config = crate::store::load()?;
    let (mut found, mut missing) = (Vec::new(), Vec::new());
    let mut apply: Vec<(usize, String, String)> = Vec::new();
    for item in config.items.iter().filter(|i| i.icon.is_none() && icon_for(i).is_none()) {
        match find_icon_for(item) {
            Some(icon) => {
                found.push((item.name.clone(), icon.clone()));
                apply.push((item.slot, item.target.clone(), icon));
            }
            None => missing.push(item.name.clone()),
        }
    }
    if !apply.is_empty() {
        let _ = fs::copy(crate::store::path(), crate::store::dir().join("config.json.bak"));
        crate::store::update(|c| {
            for (slot, target, icon) in &apply {
                if let Some(i) = c.items.iter_mut().find(|i| i.slot == *slot && i.target == *target) {
                    i.icon = Some(icon.clone());
                }
            }
            Ok(())
        })?;
    }
    Ok(AutoReport { found, missing })
}

/// 실행 파일 옆의 `<이름>.png`, `icon.png`, `logo.svg` 같은 이미지.
fn neighbor_icon(path: &Path) -> Option<String> {
    let dir = path.parent()?;
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    [stem.as_str(), "icon", "logo"]
        .iter()
        .flat_map(|base| ["png", "svg", "ico", "xpm"].map(|ext| dir.join(format!("{base}.{ext}"))))
        .filter(|p| p.is_file())
        .find_map(|p| data_url(&p))
}

fn data_url(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if matches!(ext.as_str(), "xpm" | "bmp" | "tif" | "tiff" | "tga" | "pnm" | "ppm" | "pbm") {
        return pixbuf_png(path);
    }
    let mime = match ext.as_str() {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => return None,
    };
    if fs::metadata(path).ok()?.len() > 4 * 1024 * 1024 {
        return None;
    }
    Some(format!("data:{mime};base64,{}", STANDARD.encode(fs::read(path).ok()?)))
}

/// 사용자가 준 아이콘(파일 경로나 테마 아이콘 이름)을 저장할 값으로 바꾼다.
pub fn custom_icon(input: &str) -> Result<String, String> {
    let input = input.trim();
    let expanded = match input.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(input),
    };
    let value = match fs::canonicalize(&expanded) {
        Ok(path) if path.is_file() => path.to_string_lossy().into_owned(),
        _ => input.to_string(),
    };
    themed(&value)
        .and_then(|p| data_url(&p))
        .map(|_| value)
        .ok_or_else(|| format!("아이콘으로 쓸 수 없습니다: {input} (png, svg, jpg, gif, webp, ico 4MB 이하 또는 아이콘 이름)"))
}

/// 항목의 아이콘을 data URL로 돌려준다. 없으면 UI가 글자 아이콘을 그린다.
pub fn icon_for(item: &Item) -> Option<String> {
    let lookup = |name: &str| themed(name).and_then(|p| data_url(&p));
    if let Some(custom) = &item.icon {
        return lookup(custom);
    }
    match item.kind {
        // 테마에 없으면 None: 범용 아이콘 대신 UI가 이름 첫 글자 타일을 그린다.
        Kind::Command => lookup(&item.name)
            .or_else(|| exec_icons().get(&item.name.to_lowercase()).and_then(|n| lookup(n))),
        Kind::Path => {
            let path = Path::new(&item.target);
            if is_desktop(path) {
                let text = fs::read_to_string(path).ok();
                text.and_then(|t| desktop_value(&t, "Icon")).and_then(|n| lookup(&n))
            } else if path.is_dir() {
                lookup("folder")
            } else if let Some(image) = data_url(path) {
                Some(image)
            } else if is_executable(path) {
                let program = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                lookup(&item.name)
                    .or_else(|| exec_icons().get(&program).and_then(|n| lookup(n)))
                    .or_else(|| neighbor_icon(path))
            } else {
                lookup("text-x-generic")
            }
        }
    }
}

fn spawn(mut command: Command) -> Result<(), String> {
    let mut child = command
        .current_dir(home())
        // dock이 자기 창을 위해 설정한 값은 실행한 앱에 물려주지 않는다.
        .env_remove(crate::BACKEND_MARK)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    thread::spawn(move || child.wait());
    Ok(())
}

pub fn launch(item: &Item) -> Result<(), String> {
    let mut command;
    match item.kind {
        Kind::Command => {
            command = Command::new("sh");
            command.arg("-c").arg(&item.target);
        }
        Kind::Path => {
            let path = Path::new(&item.target);
            if !path.exists() {
                return Err(format!("파일이 없습니다: {}", item.target));
            }
            if is_desktop(path) {
                // Exec의 필드 코드, Terminal=, Path= 처리는 gio에 맡긴다.
                command = Command::new("gio");
                command.arg("launch").arg(path);
            } else if is_executable(path) {
                command = Command::new(path);
            } else {
                command = Command::new("xdg-open");
                command.arg(path);
            }
        }
    }
    if env::var_os(crate::BACKEND_MARK).is_some() {
        command.env_remove("GDK_BACKEND");
    }
    spawn(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_desktop_entry_group() {
        let text = "[Desktop Action new]\nName=Wrong\n[Desktop Entry]\nName=Right\nIcon=foo\n";
        assert_eq!(desktop_value(text, "Name").as_deref(), Some("Right"));
        assert_eq!(desktop_value(text, "Icon").as_deref(), Some("foo"));
        assert_eq!(desktop_value(text, "Exec"), None);
    }

    #[test]
    fn reads_whisker_favorites() {
        let rc = "[General]\nrecent=a.desktop\nfavorites=firefox.desktop, exo-terminal-emulator.desktop,/opt/x\nfoo=bar\n";
        assert_eq!(whisker_favorites(rc), ["firefox.desktop", "exo-terminal-emulator.desktop"]);
        assert!(whisker_favorites("[General]\n").is_empty());
    }

    #[test]
    fn icon_name_variants_strip_noise() {
        let v = icon_name_variants("Remote-Setup.sh");
        assert_eq!(v[0], "remote-setup");
        assert!(v.contains(&"remote".to_string()));
        assert!(icon_name_variants("nnn").contains(&"nnn".to_string()));
        assert_eq!(icon_name_variants("tool-2.1")[0], "tool-2.1");
    }

    #[test]
    fn menu_visibility_rules() {
        let entry = |extra: &str| format!("[Desktop Entry]\nType=Application\nName=x\n{extra}\n");
        assert!(shown_in_menu(&entry("")));
        assert!(!shown_in_menu(&entry("NoDisplay=true")));
        assert!(!shown_in_menu(&entry("Hidden=true")));
        assert!(!shown_in_menu(&entry("TryExec=/no/such/program")));
        assert!(shown_in_menu(&entry("TryExec=sh")));
        assert!(!shown_in_menu("[Desktop Entry]\nType=Link\nName=x\n"));
        assert!(!shown_in_menu(&entry("OnlyShowIn=NoSuchDesktop;")));
    }

    #[test]
    fn command_name_is_program_basename() {
        let item = command_item("  /usr/bin/foo --bar ").unwrap();
        assert_eq!((item.name.as_str(), item.target.as_str()), ("foo", "/usr/bin/foo --bar"));
        assert!(command_item("   ").is_err());
    }
}

#[cfg(test)]
mod program_word_tests {
    use super::program_word;

    #[test]
    fn skips_wrappers() {
        assert_eq!(program_word("firefox -P a"), Some("firefox"));
        assert_eq!(
            program_word("systemd-run --user --scope -p MemoryMax=4G -p MemorySwapMax=0 firefox"),
            Some("firefox")
        );
        assert_eq!(program_word("env A=1 nice -n 5 /usr/bin/chromium"), Some("/usr/bin/chromium"));
        assert_eq!(program_word("A=1 firefox"), Some("firefox"));
    }
}
