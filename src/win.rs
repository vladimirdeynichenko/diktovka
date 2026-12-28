//! Мелочи Windows: сигналы между процессами программы, окно без захвата фокуса, автозапуск, буфер обмена.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::proc::test_run;

pub fn mic_default() -> &'static str {
    t!("Как в Windows", "Windows default")
}
pub fn mic_fallback() -> &'static str {
    t!("Сейчас отключён, запись пойдёт с микрофона Windows", "Disconnected now, the Windows default microphone will be used")
}
pub fn mic_access() -> &'static str {
    t!("Микрофон недоступен. Проверьте доступ к нему в параметрах Windows", "The microphone is unavailable. Check microphone access in Windows Settings")
}
pub fn autostart_label() -> &'static str {
    t!("Запускать вместе с Windows", "Start with Windows")
}

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn config_dir() -> Option<PathBuf> {
    env("APPDATA").map(|d| d.join("Diktovka"))
}

/// Большие файлы, которые не нужно переносить между компьютерами.
pub fn data_dir() -> Option<PathBuf> {
    env("LOCALAPPDATA").map(|d| d.join("Diktovka"))
}

/// Имя объекта; у проверочного запуска оно своё, чтобы не задеть установленную программу.
fn name(s: &str) -> HSTRING {
    let test = if test_run() { "Test" } else { "" };
    HSTRING::from(format!("Local\\Diktovka{test}{s}"))
}

pub struct Signal(HANDLE);
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}

impl Signal {
    /// Второе значение — сигнал уже создан другим процессом.
    pub fn new(what: &str) -> Option<(Self, bool)> {
        unsafe {
            let h = CreateEventW(None, false, false, &name(what)).ok()?;
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            Some((Signal(h), existed))
        }
    }

    /// Пришёл ли сигнал (заодно сбрасывает его).
    pub fn take(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Дождаться любого из сигналов; возвращает его номер.
pub fn wait_any(list: &[&Signal]) -> usize {
    let h: Vec<HANDLE> = list.iter().map(|s| s.0).collect();
    unsafe { (WaitForMultipleObjects(&h, false, INFINITE).0 - WAIT_OBJECT_0.0) as usize }
}

/// Послать сигнал; `false` — его никто не ждёт.
pub fn signal(what: &str) -> bool {
    unsafe {
        let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &name(what)) else { return false };
        let ok = SetEvent(h).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

pub fn exists(what: &str) -> bool {
    unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name(what)).map(|h| CloseHandle(h)).is_ok() }
}

/// Блокировка между процессами.
pub struct Lock(Option<HANDLE>);

impl Lock {
    pub fn new(what: &str) -> Self {
        unsafe {
            let h = CreateMutexW(None, false, &name(what)).ok();
            if let Some(h) = h {
                WaitForSingleObject(h, 5000);
            }
            Lock(h)
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = ReleaseMutex(h);
                let _ = CloseHandle(h);
            }
        }
    }
}

/// Занять место единственного фонового процесса.
pub fn first_tray() -> bool {
    unsafe {
        match CreateMutexW(None, false, &name("Tray")) {
            Ok(h) => {
                let first = GetLastError() != ERROR_ALREADY_EXISTS;
                // Держим до конца процесса.
                let _ = h;
                first
            }
            Err(_) => false,
        }
    }
}

pub fn tray_class() -> HSTRING {
    let test = if test_run() { "Test" } else { "" };
    HSTRING::from(format!("DiktovkaTray{test}"))
}

pub fn handle(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// До первого окна: иначе Windows сообщает масштаб 100 % вместо настоящего.
pub fn start() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Размытый фон под окном (Windows 11 22H2 и новее); `false` — система так не умеет.
pub fn glass(h: isize) -> bool {
    unsafe {
        let h = HWND(h as *mut _);
        let dark = 1i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let kind = DWMSBT_TRANSIENTWINDOW;
        DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as *const _, 4).is_ok()
    }
}

/// Рабочая область монитора и его масштаб.
pub type Place = ([i32; 4], f32);

pub fn panel_options(_: &mut eframe::NativeOptions) {}

/// Монитор, на котором сейчас работают: рабочая область и масштаб.
pub fn active_monitor() -> Place {
    unsafe {
        let m = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let r = i.rcWork;
        ([r.left, r.top, r.right, r.bottom], x as f32 / 96.0)
    }
}

/// Значок записи в правом нижнем углу: поверх всех окон и не забирает фокус у программы, где печатают.
pub fn place_panel(h: isize, (area, scale): Place, _: f32, (w, ht): (f32, f32)) {
    unsafe {
        let h = HWND(h as *mut _);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        let corner = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
        let (w, ht) = ((w * scale).round() as i32, (ht * scale).round() as i32);
        let gap = (6.0 * scale) as i32;
        let (x, y) = (area[2] - w - gap, area[3] - ht - gap);
        let _ = SetWindowPos(h, HWND_TOPMOST, x, y, w, ht, SWP_NOACTIVATE);
    }
}

/// Вывести окно списка вперёд.
pub fn bring_up(h: isize, _: &eframe::egui::Context) {
    unsafe {
        let h = HWND(h as *mut _);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// Разрешить уже открытому окну выйти вперёд от имени этого процесса.
pub fn let_foreground() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

pub fn key_down(vk: u32) -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) < 0 }
}

pub fn open_dir(p: &Path) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe").arg(p).spawn().map(|_| ())
}

pub fn message(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(t!("Диктовка", "Diktovka")), MB_OK | MB_ICONERROR);
    }
}

pub fn set_clipboard(text: &str) -> Result<(), String> {
    // Буфер бывает занят другой программой — пробуем несколько раз.
    let mut err = String::new();
    for _ in 0..10 {
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
            Ok(()) => return Ok(()),
            Err(e) => err = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(tf!("Буфер обмена занят: {err}", "The clipboard is busy: {err}"))
}

pub fn can_paste() -> bool {
    true
}

/// Чего не хватает для вставки.
pub fn paste_problem() -> Option<&'static str> {
    None
}

pub fn ask_paste() {}

/// Нажать Ctrl+V в активном окне.
pub fn paste() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    // Клавиши диктовки ещё могут держать: Ctrl+Shift+V — уже другая команда.
    if !crate::proc::keys_free(|| [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| key_down(k.0 as u32))) {
        return Err(crate::proc::keys_held().into());
    }
    let key = |vk: VIRTUAL_KEY, scan, up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    };
    let all = [key(VK_CONTROL, 0x1d, false), key(VK_V, 0x2f, false), key(VK_V, 0x2f, true), key(VK_CONTROL, 0x1d, true)];
    let sent = unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
    if sent as usize == all.len() { Ok(()) } else { Err(t!("Текст скопирован, но вставить его Windows не дала", "The text is copied, but Windows did not allow pasting it").into()) }
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_NAME: PCWSTR = w!("Diktovka");

pub fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, RRF_RT_REG_SZ, None, None, None).is_ok() }
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let r = unsafe {
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let v: Vec<u16> = format!("\"{}\" --tray\0", exe.display()).encode_utf16().collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME, REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME)
        }
    };
    r.ok().map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    /// Открывает своё окно и вставляет в него текст. Забирает фокус и буфер обмена, поэтому
    /// только на сервере сборки: `DIKTOVKA_PASTE_TEST=1 cargo test --release -- --ignored`.
    #[test]
    #[ignore]
    fn pastes_into_active_window() {
        if std::env::var_os("DIKTOVKA_PASTE_TEST").is_none() {
            return;
        }
        let out = std::env::temp_dir().join("diktovka-paste.txt");
        let _ = std::fs::remove_file(&out);
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "\\test\\field.ps1");
        let mut p = std::process::Command::new("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script]).arg(&out).spawn().unwrap();
        // Окно пишет в файл всё, что в нём появилось; пустой файл — окно готово.
        let read = || std::fs::read_to_string(&out).unwrap_or_default();
        for _ in 0..300 {
            if out.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let want = "Проверка вставки, 1-2-3";
        super::set_clipboard(want).unwrap();
        super::paste().unwrap();
        for _ in 0..50 {
            if read().contains(want) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let got = read();
        let _ = p.kill();
        assert_eq!(got.trim_start_matches('\u{feff}'), want);
    }
}
