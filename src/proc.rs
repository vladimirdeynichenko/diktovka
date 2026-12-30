//! Процессы программы и сигналы, которыми они обмениваются.

use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::settings::Settings;
use crate::sys;

/// Идёт запись; сигнал — остановить её.
pub const STOP: &str = "Stop";
/// Открыто окно списка; сигнал — показать его.
pub const SHOW: &str = "Show";
/// То же, но сразу с настройками.
pub const SHOW_SETTINGS: &str = "ShowSettings";
/// То же, но сразу с обновлением.
pub const SHOW_UPDATE: &str = "ShowUpdate";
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

/// Начать диктовку или закончить ту, что идёт; `true` — началась новая.
pub fn talk(translate: bool) -> bool {
    let new = !sys::signal(STOP);
    if new {
        spawn(if translate { "--record-translate" } else { "--record" });
    }
    new
}

/// Держали меньше — это обычное нажатие, запись продолжается до следующего.
const TAP: Duration = Duration::from_millis(400);
/// Когда нажали клавишу, если запись должна закончиться с её отпусканием.
static HELD: Mutex<Option<Instant>> = Mutex::new(None);

/// Нажали горячую клавишу.
pub fn press(translate: bool) {
    let now = Instant::now();
    let new = talk(translate);
    *HELD.lock().unwrap() = (new && Settings::load().hold).then_some(now);
}

/// Отпустили горячую клавишу.
pub fn release() {
    let Some(at) = HELD.lock().unwrap().take().filter(|t| t.elapsed() >= TAP) else { return };
    // Процесс записи на медленном компьютере мог ещё не запуститься.
    std::thread::spawn(move || {
        while !sys::signal(STOP) && at.elapsed() < Duration::from_secs(5) && HELD.lock().unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(30));
        }
    });
}

/// Дождаться, пока отпустят Ctrl, Shift и другие такие клавиши; `false` — держат слишком долго.
pub fn keys_free(held: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while held() {
        if start.elapsed() > Duration::from_secs(3) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    true
}

pub fn keys_held() -> &'static str {
    t!("Текст скопирован, но не вставлен: клавиши ещё нажаты", "The text is copied but not pasted: some keys are still held down")
}

/// Проверочный запуск не должен задевать установленную программу.
pub fn test_run() -> bool {
    std::env::var_os("DIKTOVKA_CONFIG_DIR").is_some()
}
