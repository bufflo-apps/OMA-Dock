mod apps;
mod gui;
mod store;

use std::{env, process::ExitCode};

/// dock이 GDK_BACKEND를 직접 설정했음을 표시하는 환경 변수.
pub const BACKEND_MARK: &str = "CDOCK_SET_BACKEND";

const HELP: &str = "OMA-Dock (formerly cdock) - icon dock / 아이콘 dock

사용법:
  bufflodock                         dock 실행
  bufflodock add <경로|앱이름|명령어>   등록
      -c, --command             항상 셸 명령어로 등록
      -n, --name <이름>          표시 이름(툴팁)
      -i, --icon <이름|파일>      아이콘
      -s, --slot <번호>          칸 번호(1부터)
  bufflodock list                    등록 목록
  bufflodock remove <칸번호>           삭제
  bufflodock apps [검색어]            설치된 앱 목록
  bufflodock import --favorites      즐겨찾기 앱 등록
  bufflodock import --all            설치된 앱 전부 등록(격자 자동 확장, 직전 설정은 config.json.bak)
  bufflodock import <앱>...           앱 id나 이름으로 등록
  bufflodock icon <칸번호> <이름|파일|default>  아이콘 변경
  bufflodock run <칸번호>              실행
  bufflodock icons auto              아이콘 없는 항목에 아이콘 자동으로 붙이기
  bufflodock cell <픽셀>              칸 크기 (40~160, 기본 72)
  bufflodock grid <가로x세로>          격자 변경 (예: 4x7, 10x3)
  bufflodock autostart <on|off>       로그인할 때 자동 실행
  bufflodock theme [이름]              테마 보기/변경 (dark-green navy dark-gray caramel light-gray slate)
  bufflodock lang [en|ko]              화면 언어 보기/변경 (기본 en)

  설정은 cdock 시절 그대로 ~/.config/cdock/config.json 을 씁니다.
  (cdock 명령어 별칭이 설치돼 있으면 cdock 으로도 같은 명령이 됩니다.)
";

fn slot_number(text: Option<&String>) -> Result<usize, String> {
    text.and_then(|t| t.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1))
        .ok_or_else(|| "칸 번호(1부터)가 필요합니다".to_string())
}

fn add(args: &[String]) -> Result<(), String> {
    let (mut force_command, mut name, mut icon, mut slot) = (false, None, None, None);
    let mut words: Vec<&str> = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().cloned().ok_or(format!("{arg} 값이 필요합니다"));
        match arg.as_str() {
            // 대상이 시작된 뒤의 옵션은 대상 명령어의 것이다.
            _ if !words.is_empty() => words.push(arg),
            "-c" | "--command" => force_command = true,
            "-n" | "--name" => name = Some(value()?),
            "-i" | "--icon" => icon = Some(value()?),
            "-s" | "--slot" => slot = Some(slot_number(Some(&value()?))?),
            "--" => words.extend(args.by_ref().map(String::as_str)),
            a if a.starts_with('-') => return Err(format!("알 수 없는 옵션: {a}")),
            a => words.push(a),
        }
    }
    if words.is_empty() {
        return Err("등록할 대상이 필요합니다".into());
    }
    let input = words.join(" ");
    let mut item = if force_command { apps::command_item(&input)? } else { apps::resolve(&input)? };
    if let Some(name) = name {
        item.name = name;
    }
    item.icon = icon.map(|i| apps::custom_icon(&i)).transpose()?;
    let label = item.name.clone();
    let slot = store::update(|c| c.add(item, slot))?;
    println!("{}번 칸에 등록: {label}", slot + 1);
    Ok(())
}

fn cli(args: &[String]) -> Result<(), String> {
    match args[0].as_str() {
        "add" => add(&args[1..]),
        "list" | "ls" => {
            let config = store::load()?;
            println!("격자 {}x{}, {}개", config.cols, config.rows, config.items.len());
            for i in config.items {
                println!("{:>3}  {}  {}", i.slot + 1, i.name, i.target);
            }
            Ok(())
        }
        "remove" | "rm" => {
            let slot = slot_number(args.get(1))?;
            let item = store::update(|c| c.remove(slot))?;
            println!("삭제: {}", item.name);
            Ok(())
        }
        "run" => {
            let slot = slot_number(args.get(1))?;
            let config = store::load()?;
            let item = config.items.iter().find(|i| i.slot == slot).ok_or("해당 칸에 항목이 없습니다")?;
            apps::launch(item)
        }
        "apps" => {
            let filter = args[1..].join(" ").to_lowercase();
            for app in apps::installed().iter().filter(|a| {
                a.id.to_lowercase().contains(&filter) || a.name.to_lowercase().contains(&filter)
            }) {
                println!("{}  {}", app.id.trim_end_matches(".desktop"), app.name);
            }
            Ok(())
        }
        "import" => {
            let paths: Vec<_> = match args.get(1).map(String::as_str) {
                Some("--all") => {
                    println!("{}", apps::import_all()?);
                    return Ok(());
                }
                Some("--favorites") => apps::favorites(),
                Some(_) => args[1..]
                    .iter()
                    .map(|q| apps::find_installed(q).map(|a| a.path).ok_or(format!("설치된 앱을 찾을 수 없습니다: {q}")))
                    .collect::<Result<_, _>>()?,
                None => return Err("형식: bufflodock import --all | --favorites | <앱 id|이름>...".into()),
            };
            println!("{}", apps::import(&paths, false)?);
            Ok(())
        }
        "icons" => match args.get(1).map(String::as_str) {
            Some("auto") => {
                let report = apps::auto_icons()?;
                for (name, icon) in &report.found {
                    println!("{name}  ←  {icon}");
                }
                println!("{report}");
                Ok(())
            }
            _ => Err("형식: bufflodock icons auto".into()),
        },
        "cell" => {
            let px = args.get(1).and_then(|p| p.parse().ok()).ok_or("형식: bufflodock cell 96 (40~160)")?;
            store::update(|c| c.set_cell(px))
        }
        "icon" => {
            let slot = slot_number(args.get(1))?;
            let icon = args.get(2).ok_or("형식: bufflodock icon <칸번호> <이름|파일|default>")?;
            let icon = if icon == "default" { None } else { Some(apps::custom_icon(icon)?) };
            store::update(|c| c.set_icon(slot, icon))
        }
        "grid" => {
            let (cols, rows) = args
                .get(1)
                .and_then(|g| store::parse_grid(g))
                .ok_or("형식: bufflodock grid 4x7")?;
            store::update(|c| c.set_grid(cols, rows))
        }
        "theme" => match args.get(1) {
            None => {
                println!("{} (가능: {})", store::load()?.theme, store::THEMES.join(" "));
                Ok(())
            }
            Some(name) if store::THEMES.contains(&name.as_str()) => {
                let name = name.clone();
                store::update(|c| {
                    c.theme = name;
                    Ok(())
                })
            }
            Some(name) => Err(format!("알 수 없는 테마: {name} (가능: {})", store::THEMES.join(" "))),
        },
        "lang" | "language" => match args.get(1).map(String::as_str) {
            None => {
                println!("{}", store::load()?.language);
                Ok(())
            }
            Some(lang @ ("en" | "ko")) => {
                let lang = lang.to_string();
                store::update(|c| {
                    c.language = lang;
                    Ok(())
                })
            }
            Some(lang) => Err(format!("알 수 없는 언어: {lang} (en 또는 ko)")),
        },
        "autostart" => match args.get(1).map(String::as_str) {
            Some("on") => store::set_autostart(true),
            Some("off") => store::set_autostart(false),
            _ => Err("형식: bufflodock autostart on|off".into()),
        },
        "help" | "-h" | "--help" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("알 수 없는 명령: {other}\n\n{HELP}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = if args.is_empty() { gui::run() } else { cli(&args) };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bufflodock: {e}");
            ExitCode::FAILURE
        }
    }
}
