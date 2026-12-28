//! macOS: окна, доступ к микрофону, буфер обмена и автозапуск.

use std::path::{Path, PathBuf};
use std::process::Command;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, msg_send_id};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

pub use crate::unix::*;

pub fn mic_access() -> &'static str {
    t!("Нет доступа к микрофону. Разрешите его Диктовке: Системные настройки → Конфиденциальность и безопасность → Микрофон", "No access to the microphone. Allow it for Diktovka in System Settings → Privacy & Security → Microphone")
}
const AGENT: &str = "io.github.vladimirdeynichenko.diktovka";

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn config_dir() -> Option<PathBuf> {
    home().map(|h| h.join("Library/Application Support/Diktovka"))
}

pub fn data_dir() -> Option<PathBuf> {
    config_dir()
}

/// Личная папка для сокетов: у macOS временная папка у каждого пользователя своя.
pub fn run_base() -> PathBuf {
    std::env::temp_dir()
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

/// Доступ к микрофону уже запрещён: macOS вместо звука отдаёт тишину, поэтому говорим сразу.
pub fn mic_denied() -> bool {
    let status: isize = unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: ns_string!("soun")] };
    status == 1 || status == 2
}

/// NSView окна.
pub fn handle(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr() as isize),
        _ => None,
    }
}

fn ns_window(view: isize) -> Option<Retained<AnyObject>> {
    let view = view as *mut AnyObject;
    if view.is_null() { None } else { unsafe { msg_send_id![view, window] } }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSMainConnectionID() -> *mut AnyObject;
    fn CGSSetWindowBackgroundBlurRadius(conn: *mut AnyObject, window: isize, radius: i64) -> i32;
}

/// Размытый фон под окном — тем же способом, что и у самой библиотеки окон winit.
pub fn glass(h: isize) -> bool {
    let Some(w) = ns_window(h) else { return false };
    unsafe {
        let n: isize = msg_send![&w, windowNumber];
        CGSSetWindowBackgroundBlurRadius(CGSMainConnectionID(), n, 40) == 0
    }
}

pub fn panel_options(o: &mut eframe::NativeOptions) {
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    o.event_loop_builder = Some(Box::new(|b| {
        // Без значка в Dock и без перехода в нашу программу: печатают-то в другой.
        b.with_activation_policy(ActivationPolicy::Accessory).with_activate_ignoring_other_apps(false).with_default_menu(false);
    }));
}

/// Экран выбирается уже при показе окна.
pub type Place = ();

pub fn active_monitor() -> Place {}

/// Значок записи в правом нижнем углу экрана с активным окном, поверх всех окон и рабочих столов.
pub fn place_panel(h: isize, _: Place, _scale: f32, (w, ht): (f32, f32)) {
    let Some(win) = ns_window(h) else { return };
    unsafe {
        let screen: Option<Retained<AnyObject>> = msg_send_id![class!(NSScreen), mainScreen];
        let Some(screen) = screen else { return };
        let area: NSRect = msg_send![&screen, visibleFrame];
        let (w, ht, gap) = (w as f64, ht as f64, 6.0);
        // Начало координат — левый нижний угол.
        let frame = NSRect::new(NSPoint::new(area.origin.x + area.size.width - w - gap, area.origin.y + gap), NSSize::new(w, ht));
        const STATUS_LEVEL: isize = 25;
        // canJoinAllSpaces | stationary | fullScreenAuxiliary
        let everywhere: usize = 1 | 1 << 4 | 1 << 8;
        let _: () = msg_send![&win, setLevel: STATUS_LEVEL];
        let _: () = msg_send![&win, setCollectionBehavior: everywhere];
        let _: () = msg_send![&win, setHasShadow: false];
        let _: () = msg_send![&win, setFrame: frame, display: true];
    }
}

pub fn set_clipboard(text: &str) -> Result<(), String> {
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| tf!("Буфер обмена занят: {e}", "The clipboard is busy: {e}"))
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const AnyObject) -> u8;
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn CGEventCreateKeyboardEvent(source: *const AnyObject, key: u16, down: bool) -> *mut AnyObject;
    fn CGEventSetFlags(event: *mut AnyObject, flags: u64);
    fn CGEventPost(tap: u32, event: *mut AnyObject);
    fn CFRelease(object: *mut AnyObject);
}

pub fn can_paste() -> bool {
    true
}

/// Чего не хватает для вставки: нажимать клавиши в других программах macOS даёт только с разрешения.
pub fn paste_problem() -> Option<&'static str> {
    (unsafe { AXIsProcessTrusted() } == 0).then_some(t!("Разрешите Диктовке вставлять текст: Системные настройки → Конфиденциальность и безопасность → Универсальный доступ", "Allow Diktovka to paste text in System Settings → Privacy & Security → Accessibility"))
}

/// Показать системный запрос разрешения.
pub fn ask_paste() {
    unsafe {
        let yes: Retained<AnyObject> = msg_send_id![class!(NSNumber), numberWithBool: true];
        let options: Retained<AnyObject> = msg_send_id![class!(NSDictionary), dictionaryWithObject: &*yes, forKey: ns_string!("AXTrustedCheckOptionPrompt")];
        AXIsProcessTrustedWithOptions(&*options);
    }
}

/// Нажать Cmd+V в активном окне.
pub fn paste() -> Result<(), String> {
    const CMD: u64 = 1 << 20;
    // Shift, Control, Option и Command.
    const MODS: u64 = 0b1111 << 17;
    if let Some(p) = paste_problem() {
        // Вставка включена с самого начала, поэтому системный запрос показываем сами, один раз.
        if let Ok(asked) = crate::settings::config_dir().map(|d| d.join("paste-asked")) {
            if !asked.exists() && std::fs::write(&asked, "").is_ok() {
                ask_paste();
            }
        }
        return Err(tf!("Текст скопирован. {p}", "The text is copied. {p}"));
    }
    if !crate::proc::keys_free(|| unsafe { CGEventSourceFlagsState(0) } & MODS != 0) {
        return Err(crate::proc::keys_held().into());
    }
    for down in [true, false] {
        unsafe {
            // 9 — клавиша V.
            let e = CGEventCreateKeyboardEvent(std::ptr::null(), 9, down);
            if e.is_null() {
                return Err(t!("Текст скопирован, но не вставлен", "The text is copied but not pasted").into());
            }
            CGEventSetFlags(e, CMD);
            CGEventPost(0, e);
            CFRelease(e);
        }
    }
    Ok(())
}

fn agent_file() -> Option<PathBuf> {
    home().map(|h| h.join("Library/LaunchAgents").join(format!("{AGENT}.plist")))
}

pub fn autostart() -> bool {
    agent_file().is_some_and(|p| p.is_file())
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let p = agent_file().ok_or(t!("не найдена домашняя папка", "home folder not found"))?;
    let r = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{AGENT}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--tray</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
        );
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, text))
    } else {
        std::fs::remove_file(p)
    };
    r.map_err(|e| e.to_string())
}

pub fn open_dir(p: &Path) -> std::io::Result<()> {
    let mut c = Command::new("open").arg(p).spawn()?;
    std::thread::spawn(move || c.wait());
    Ok(())
}

/// Текст передаётся аргументом, а не частью сценария.
fn script(line: &str, text: &str) {
    eprintln!("{text}");
    let _ = Command::new("osascript").args(["-e", "on run argv", "-e", line, "-e", "end run", text]).status();
}

pub fn notify(text: &str) {
    script("display notification (item 1 of argv) with title \"Диктовка\"", text);
}

pub fn message(text: &str) {
    script("display alert \"Диктовка\" message (item 1 of argv)", text);
}
