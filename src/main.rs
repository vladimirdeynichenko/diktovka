//! Диктовка: голос → текст → буфер обмена, без интернета. Windows, Linux и macOS.
//!
//!   diktovka              фоновый режим (если не запущен) и окно последних текстов
//!   diktovka --tray       только фоновый режим: значок в трее и горячая клавиша
//!   diktovka --record     начать диктовку; если она уже идёт — закончить
//!   diktovka --record-translate то же, но с переводом
//!   diktovka --settings   окно с настройками
//!   diktovka --new-version окно с обновлением
//!   diktovka --update     поставить новую версию, если она вышла
//!   diktovka --version    номер версии
//!   diktovka --quit       закрыть фоновый режим
//!   diktovka --file a.wav распознать файл и вывести текст (для проверок)

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod capture;
mod history;
mod icon_pixels;
mod english;
mod langs;
mod list;
mod mic;
mod panel;
mod proc;
mod resample;
mod settings;
mod speech;
mod theme;
mod translate;
mod ui;
mod update;
#[cfg(unix)]
mod unix;

#[cfg_attr(windows, path = "win.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod sys;
#[cfg_attr(windows, path = "tray_windows.rs")]
#[cfg_attr(target_os = "linux", path = "tray_linux.rs")]
#[cfg_attr(target_os = "macos", path = "tray_macos.rs")]
mod tray;

fn main() {
    sys::start();
    i18n::set(&settings::Settings::load().ui);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        None => {
            proc::spawn("--tray");
            list::run(list::Start::List)
        }
        Some("--tray") => tray::run(),
        Some("--record") => panel::run(false),
        Some("--record-translate") => panel::run(true),
        Some("--list") => list::run(list::Start::List),
        Some("--settings") => list::run(list::Start::Settings),
        Some("--new-version") => list::run(list::Start::Update),
        Some("--version") => {
            println!("{}", update::NOW);
            Ok(())
        }
        // Без окна с ошибкой: команда для терминала и проверок.
        Some("--update") => {
            if let Err(e) = update::console() {
                eprintln!("{e}");
                std::process::exit(1);
            }
            Ok(())
        }
        Some("--quit") => {
            tray::quit();
            Ok(())
        }
        #[cfg(target_os = "linux")]
        Some("--hold-clipboard") => {
            // Без окна с ошибкой: о ней сообщит тот, кто запустил.
            if let Err(e) = sys::hold_clipboard() {
                eprintln!("{e}");
                std::process::exit(1);
            }
            Ok(())
        }
        Some("--write-icon") => write_icon(&args[1..]),
        Some("--file") => match args.get(1) {
            Some(p) => {
                match file(p) {
                    Ok(t) => println!("{t}"),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                }
                Ok(())
            }
            None => Err(t!("После --file нужен путь к WAV", "--file needs a path to a WAV file").into()),
        },
        Some(a) => Err(tf!("Неизвестный ключ: {a}", "Unknown option: {a}")),
    };
    if let Err(e) = res {
        eprintln!("{e}");
        sys::message(&e);
        std::process::exit(1);
    }
}

/// Значок программы для установщиков: `--write-icon файл.png [размер]`.
fn write_icon(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or(t!("После --write-icon нужен путь", "--write-icon needs a path"))?;
    let n: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(256);
    image::RgbaImage::from_raw(n as u32, n as u32, icon_pixels::render(n)).ok_or(t!("Размер значка", "Icon size"))?.save(path).map_err(|e| e.to_string())
}

fn file(path: &str) -> Result<String, String> {
    let (pcm, rate) = mic::wav(path.as_ref())?;
    let mut rs = resample::Resampler::new(rate);
    let mut x = rs.push(&pcm);
    x.extend(rs.finish());
    let lang = settings::Settings::load().lang;
    speech::transcribe(&speech::load(&lang)?, &lang, &x)
}
