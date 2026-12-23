//! 설정 파일(~/.config/cdock/config.json). GUI와 CLI가 함께 사용한다.
//! OMA-Dock v1: cdock에서 이름을 바꿨지만 설정 폴더는 그대로 cdock을 써서
//! 기존 등록 항목·격자·위치를 그대로 이어받는다.

use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

pub const MAX_SIDE: usize = 60;
pub const MIN_CELL: u32 = 40;
pub const MAX_CELL: u32 = 160;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 파일, 폴더, 실행 파일, .desktop 파일
    Path,
    /// 셸 명령어
    Command,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub slot: usize,
    pub kind: Kind,
    pub target: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub cols: usize,
    pub rows: usize,
    pub position: Option<(i32, i32)>,
    pub items: Vec<Item>,
    pub show_names: bool,
    /// 칸 한 변의 길이(px)
    pub cell: u32,
    /// 테마 이름 (dark-green/navy/dark-gray/caramel/light-gray/slate).
    /// 옛 cdock 설정에는 없으므로 기본값(caramel)으로 채워진다.
    pub theme: String,
    /// 화면 언어 (en/ko). 기본은 영어.
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cols: 4,
            rows: 7,
            position: None,
            items: Vec::new(),
            show_names: true,
            cell: 72,
            theme: "caramel".into(),
            language: "en".into(),
        }
    }
}

impl Config {
    pub fn capacity(&self) -> usize {
        self.cols * self.rows
    }

    fn is_free(&self, slot: usize) -> bool {
        self.items.iter().all(|i| i.slot != slot)
    }

    fn first_free(&self) -> Option<usize> {
        (0..self.capacity()).find(|&s| self.is_free(s))
    }

    /// `want` 칸이 비어 있으면 그곳에, 아니면 첫 빈 칸에 넣는다.
    pub fn add(&mut self, mut item: Item, want: Option<usize>) -> Result<usize, String> {
        let slot = want
            .filter(|&s| s < self.capacity() && self.is_free(s))
            .or_else(|| self.first_free())
            .ok_or("dock이 가득 찼습니다")?;
        item.slot = slot;
        self.items.push(item);
        self.items.sort_by_key(|i| i.slot);
        Ok(slot)
    }

    pub fn remove(&mut self, slot: usize) -> Result<Item, String> {
        let at = self
            .items
            .iter()
            .position(|i| i.slot == slot)
            .ok_or("해당 칸에 항목이 없습니다")?;
        Ok(self.items.remove(at))
    }

    /// `None`이면 기본 아이콘으로 되돌린다.
    pub fn set_icon(&mut self, slot: usize, icon: Option<String>) -> Result<(), String> {
        let item = self.items.iter_mut().find(|i| i.slot == slot).ok_or("해당 칸에 항목이 없습니다")?;
        item.icon = icon;
        Ok(())
    }

    /// 두 칸의 내용을 맞바꾼다. 대상이 비어 있으면 이동.
    pub fn swap(&mut self, from: usize, to: usize) {
        if to >= self.capacity() || !self.items.iter().any(|i| i.slot == from) {
            return;
        }
        for item in &mut self.items {
            if item.slot == from {
                item.slot = to;
            } else if item.slot == to {
                item.slot = from;
            }
        }
        self.items.sort_by_key(|i| i.slot);
    }

    /// 새 항목 `extra`개가 들어가도록 격자를 키운다. 먼저 줄을 늘리고, 12줄을 넘으면 가로를 넓힌다.
    /// 기존 항목은 화면 위치(열, 행)를 유지한다.
    pub fn grow_for(&mut self, extra: usize) {
        const COMFORT_ROWS: usize = 12;
        let needed = self.items.len() + extra;
        if needed <= self.capacity() {
            return;
        }
        let mut cols = self.cols;
        if needed.div_ceil(cols) > COMFORT_ROWS {
            cols = needed.div_ceil(COMFORT_ROWS).clamp(self.cols, MAX_SIDE);
        }
        let rows = needed.div_ceil(cols).clamp(self.rows, MAX_SIDE);
        let _ = self.set_grid(cols, rows);
    }

    pub fn set_cell(&mut self, px: u32) -> Result<(), String> {
        if !(MIN_CELL..=MAX_CELL).contains(&px) {
            return Err(format!("칸 크기는 {MIN_CELL}~{MAX_CELL} 사이여야 합니다"));
        }
        self.cell = px;
        Ok(())
    }

    pub fn set_grid(&mut self, cols: usize, rows: usize) -> Result<(), String> {
        if !(1..=MAX_SIDE).contains(&cols) || !(1..=MAX_SIDE).contains(&rows) {
            return Err(format!("가로/세로는 1~{MAX_SIDE} 사이여야 합니다"));
        }
        let capacity = cols * rows;
        if self.items.len() > capacity {
            return Err(format!("항목 {}개가 {cols}x{rows}에 다 들어가지 않습니다", self.items.len()));
        }
        // 행/열 위치를 최대한 유지하고, 벗어나는 항목만 빈 칸으로 옮긴다.
        let old_cols = self.cols;
        let mut used = vec![false; capacity];
        let mut homeless = Vec::new();
        for (index, item) in self.items.iter_mut().enumerate() {
            let (col, row) = (item.slot % old_cols, item.slot / old_cols);
            if col < cols && row < rows {
                item.slot = row * cols + col;
                used[item.slot] = true;
            } else {
                homeless.push(index);
            }
        }
        for index in homeless {
            let slot = used.iter().position(|u| !u).expect("capacity checked");
            used[slot] = true;
            self.items[index].slot = slot;
        }
        (self.cols, self.rows) = (cols, rows);
        self.items.sort_by_key(|i| i.slot);
        Ok(())
    }
}

/// `10*3`, `10x3`, `10×3` 형식(가로, 세로).
pub fn parse_grid(text: &str) -> Option<(usize, usize)> {
    let (cols, rows) = text.split_once(['x', 'X', '*', '×'])?;
    Some((cols.trim().parse().ok()?, rows.trim().parse().ok()?))
}

fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// 설정 폴더. cdock 시절 설정을 이어받기 위해 이름은 cdock 그대로 둔다.
pub fn dir() -> PathBuf {
    config_home().join("cdock")
}

/// 고를 수 있는 테마 이름 (Bufflo 공통 테마 6종).
pub const THEMES: [&str; 6] = ["dark-green", "navy", "dark-gray", "caramel", "light-gray", "slate"];

/// 화면 언어가 한국어인지. Rust 쪽 안내 문구 언어를 맞출 때 쓴다.
pub fn lang_is_ko() -> bool {
    load().map(|c| c.language == "ko").unwrap_or(false)
}

fn autostart_file() -> PathBuf {
    // cdock 시절 자동 시작 항목과 같은 파일이라, 끄면 옛 항목도 같이 지워진다.
    config_home().join("autostart/cdock.desktop")
}

pub fn autostart_enabled() -> bool {
    autostart_file().is_file()
}

/// 로그인할 때 지금 실행 파일을 띄우도록 XDG autostart 항목을 만들거나 지운다.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let file = autostart_file();
    if !on {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = env::current_exe().map_err(io)?;
    let exe = exe.to_str().ok_or("UTF-8이 아닌 경로입니다")?;
    if exe.contains(['"', '`', '$', '\\', '%']) {
        return Err(format!("자동 시작에 쓸 수 없는 경로입니다: {exe}"));
    }
    fs::create_dir_all(file.parent().expect("has parent")).map_err(io)?;
    let entry = format!("[Desktop Entry]\nType=Application\nName=OMA-Dock\nExec=\"{exe}\"\nTerminal=false\n");
    fs::write(file, entry).map_err(io)
}

pub fn path() -> PathBuf {
    dir().join("config.json")
}

pub fn load() -> Result<Config, String> {
    match fs::read_to_string(path()) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("설정 파일이 손상되었습니다({}): {e}", path().display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// 잠금을 잡고 읽기-수정-쓰기. `f`가 실패하면 아무것도 저장하지 않는다.
pub fn update<T>(f: impl FnOnce(&mut Config) -> Result<T, String>) -> Result<T, String> {
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir_all(dir()).map_err(io)?;
    let lock = fs::File::create(dir().join("lock")).map_err(io)?;
    lock.lock().map_err(io)?;

    let mut config = load()?;
    let out = f(&mut config)?;
    let tmp = dir().join("config.json.tmp");
    let text = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(io)?;
    fs::rename(&tmp, path()).map_err(io)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Item {
        Item { slot: 0, kind: Kind::Command, target: name.into(), name: name.into(), icon: None }
    }

    #[test]
    fn add_prefers_wanted_slot_then_first_free() {
        let mut c = Config::default();
        assert_eq!(c.add(item("a"), Some(5)), Ok(5));
        assert_eq!(c.add(item("b"), Some(5)), Ok(0));
        assert_eq!(c.add(item("c"), Some(999)), Ok(1));
    }

    #[test]
    fn add_fails_when_full() {
        let mut c = Config::default();
        for _ in 0..28 {
            c.add(item("x"), None).unwrap();
        }
        assert!(c.add(item("y"), None).is_err());
    }

    #[test]
    fn cell_size_is_validated() {
        let mut c = Config::default();
        assert!(c.set_cell(96).is_ok() && c.cell == 96);
        assert!(c.set_cell(10).is_err() && c.set_cell(500).is_err());
        assert_eq!(c.cell, 96);
    }

    #[test]
    fn parses_grid_text() {
        for text in ["10*3", "10x3", "10 × 3"] {
            assert_eq!(parse_grid(text), Some((10, 3)));
        }
        assert_eq!(parse_grid("10"), None);
    }

    #[test]
    fn swap_and_move() {
        let mut c = Config::default();
        c.add(item("a"), Some(0)).unwrap();
        c.add(item("b"), Some(1)).unwrap();
        c.swap(0, 1);
        assert_eq!(c.items[0].name, "b");
        c.swap(0, 9);
        assert_eq!(c.items.iter().find(|i| i.name == "b").unwrap().slot, 9);
    }

    #[test]
    fn grid_change_keeps_row_and_column() {
        let mut c = Config::default();
        c.add(item("a"), Some(5)).unwrap(); // 4열 기준 (1,1)
        c.set_grid(6, 8).unwrap();
        assert_eq!(c.items[0].slot, 7);
        c.add(item("b"), Some(47)).unwrap();
        c.set_grid(4, 7).unwrap();
        let slots: Vec<_> = c.items.iter().map(|i| i.slot).collect();
        assert_eq!(slots, [0, 5]);
    }

    #[test]
    fn grow_keeps_slots_and_caps() {
        let mut c = Config::default();
        c.add(item("a"), Some(27)).unwrap();
        c.grow_for(30);
        assert_eq!((c.cols, c.rows), (4, 8));
        assert_eq!(c.items[0].slot, 27);
        c.grow_for(1000);
        assert_eq!((c.cols, c.rows), (MAX_SIDE, 17)); // 60열 x 17줄 = 1020칸
        let mut d = Config::default();
        d.add(item("b"), Some(5)).unwrap();
        d.grow_for(205);
        assert_eq!((d.cols, d.rows), (18, 12));
        assert_eq!(d.items[0].slot, 1 * 18 + 1); // (열 1, 행 1) 유지
    }

    #[test]
    fn grid_too_small_is_rejected() {
        let mut c = Config::default();
        c.add(item("a"), None).unwrap();
        c.add(item("b"), None).unwrap();
        assert!(c.set_grid(1, 1).is_err());
        assert_eq!((c.cols, c.rows), (4, 7));
    }
}
