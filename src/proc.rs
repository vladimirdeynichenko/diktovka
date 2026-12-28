//! Процессы программы и сигналы, которыми они обмениваются.

use std::process::Command;

use crate::sys;

/// Идёт запись; сигнал — остановить её.
pub const STOP: &str = "Stop";
/// Открыто окно списка; сигнал — показать его.
pub const SHOW: &str = "Show";
/// То же, но сразу с настройками.
pub const SHOW_SETTINGS: &str = "ShowSettings";
/// Список текстов изменился.
pub const CHANGED: &str = "Changed";
/// В настройках выбирают новое сочетание: горячие клавиши временно не срабатывают.
pub const PICKING: &str = "Picking";
/// Фоновому процессу: закрыться и перечитать настройки.
#[cfg(unix)]
pub const QUIT: &str = "Quit";
#[cfg(unix)]
pub const RELOAD: &str = "Reload";

/// Запустить эту же программу с другим режимом.
pub fn spawn(arg: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    let child = Command::new(exe).arg(arg).env_remove("DIKTOVKA_CAPTURE").spawn();
    // В Unix за закончившимся процессом нужно присмотреть, иначе он останется в списке.
    #[cfg(unix)]
    if let Ok(mut c) = child {
        std::thread::spawn(move || c.wait());
    }
    #[cfg(windows)]
    drop(child);
}

/// Начать диктовку или закончить ту, что идёт.
pub fn talk(translate: bool) {
    if !sys::signal(STOP) {
        spawn(if translate { "--record-translate" } else { "--record" });
    }
}

/// Проверочный запуск не должен задевать установленную программу.
pub fn test_run() -> bool {
    std::env::var_os("DIKTOVKA_CONFIG_DIR").is_some()
}
