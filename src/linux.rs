//! Linux: окна, буфер обмена и автозапуск. Работает в X11 и Wayland.
//!
//! В Wayland программа не может сама поставить окно в угол экрана и не забирать фокус,
//! поэтому значок записи рисуется через XWayland, который есть во всех обычных окружениях.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, StackMode};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub use crate::unix::*;

pub const APP_ID: &str = "io.github.vladimirdeynichenko.Diktovka";
pub fn mic_access() -> &'static str {
    t!("Микрофон недоступен. Проверьте звук в параметрах системы", "The microphone is unavailable. Check the sound settings of your system")
}

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home(var: &str, sub: &str) -> Option<PathBuf> {
    env(var).or_else(|| Some(env("HOME")?.join(sub)))
}

pub fn config_dir() -> Option<PathBuf> {
    home("XDG_CONFIG_HOME", ".config").map(|d| d.join("diktovka"))
}

pub fn data_dir() -> Option<PathBuf> {
    home("XDG_DATA_HOME", ".local/share").map(|d| d.join("diktovka"))
}

/// Личная папка для сокетов.
pub fn run_base() -> PathBuf {
    env("XDG_RUNTIME_DIR").or_else(|| home("XDG_CACHE_HOME", ".cache")).unwrap_or_else(std::env::temp_dir)
}

pub fn wayland() -> bool {
    env("WAYLAND_DISPLAY").is_some()
}

pub fn handle(frame: &eframe::Frame) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(h) => Some(h.window as isize),
        RawWindowHandle::Xcb(h) => Some(h.window.get() as isize),
        _ => None,
    }
}

/// Размытия под окном у Linux единого нет: фон рисуем непрозрачным.
pub fn glass(_: isize) -> bool {
    false
}

pub fn panel_options(o: &mut eframe::NativeOptions) {
    o.viewport.window_type = Some(eframe::egui::X11WindowType::Notification);
    if env("DISPLAY").is_some() {
        o.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            b.with_x11();
        }));
    }
}

/// Рабочая область монитора: левый, верхний, правый и нижний край в пикселях.
pub type Place = Option<[i32; 4]>;

/// Монитор, на котором сейчас указатель.
pub fn active_monitor() -> Place {
    let (conn, n) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[n].root;
    let p = conn.query_pointer(root).ok()?.reply().ok()?;
    let mons = conn.randr_get_monitors(root, true).ok()?.reply().ok()?.monitors;
    let under = |m: &&x11rb::protocol::randr::MonitorInfo| {
        let (x, y) = (p.root_x as i32 - m.x as i32, p.root_y as i32 - m.y as i32);
        x >= 0 && y >= 0 && x < m.width as i32 && y < m.height as i32
    };
    let m = mons.iter().find(under).or_else(|| mons.iter().find(|m| m.primary)).or(mons.first())?;
    let mut r = [m.x as i32, m.y as i32, m.x as i32 + m.width as i32, m.y as i32 + m.height as i32];
    // Без панелей окружения; у нескольких мониторов эта область общая, поэтому берём пересечение.
    if let Some(w) = cardinals(&conn, root, "_NET_WORKAREA").filter(|w| w.len() >= 4) {
        let w = [w[0] as i32, w[1] as i32, (w[0] + w[2]) as i32, (w[1] + w[3]) as i32];
        let cut = [r[0].max(w[0]), r[1].max(w[1]), r[2].min(w[2]), r[3].min(w[3])];
        if cut[2] - cut[0] > 200 && cut[3] - cut[1] > 200 {
            r = cut;
        }
    }
    Some(r)
}

fn cardinals(conn: &RustConnection, win: u32, name: &str) -> Option<Vec<u32>> {
    let atom = conn.intern_atom(true, name.as_bytes()).ok()?.reply().ok()?.atom;
    let r = conn.get_property(false, win, atom, AtomEnum::CARDINAL, 0, 64).ok()?.reply().ok()?;
    Some(r.value32()?.collect())
}

/// Значок записи в правом нижнем углу. Окно помечается как не управляемое окружением до первого
/// показа: оно поверх остальных и не забирает фокус у программы, где печатают.
pub fn place_panel(h: isize, place: Place, scale: f32, (w, ht): (f32, f32)) {
    thread_local!(static CONN: Option<RustConnection> = x11rb::connect(None).ok().map(|c| c.0));
    CONN.with(|c| {
        let Some(c) = c else { return };
        let (w, ht) = ((w * scale).round() as i32, (ht * scale).round() as i32);
        let gap = (6.0 * scale) as i32;
        let mut conf = ConfigureWindowAux::new().width(w as u32).height(ht as u32).stack_mode(StackMode::ABOVE);
        if let Some(a) = place {
            conf = conf.x(a[2] - w - gap).y(a[3] - ht - gap);
        }
        let _ = c.change_window_attributes(h as u32, &ChangeWindowAttributesAux::new().override_redirect(1));
        let _ = c.configure_window(h as u32, &conf);
        let _ = c.sync();
    });
}

/// Содержимое буфера в Linux живёт, пока жив процесс, который его положил:
/// держит его отдельный `diktovka --hold-clipboard`, до следующего копирования.
pub fn set_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    let run = || -> std::io::Result<bool> {
        let mut child = Command::new(std::env::current_exe()?).arg("--hold-clipboard").stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
        if let Some(mut s) = child.stdin.take() {
            s.write_all(text.as_bytes())?;
        }
        // Сбой виден сразу: исправный процесс остаётся ждать.
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(10));
            if let Some(code) = child.try_wait()? {
                return Ok(code.success());
            }
        }
        std::thread::spawn(move || child.wait());
        Ok(true)
    };
    match run() {
        Ok(true) => Ok(()),
        Ok(false) => Err(t!("Буфер обмена недоступен", "The clipboard is unavailable").into()),
        Err(e) => Err(tf!("Буфер обмена недоступен: {e}", "The clipboard is unavailable: {e}")),
    }
}

pub fn hold_clipboard() -> Result<(), String> {
    use arboard::SetExtLinux;
    let text = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
    arboard::Clipboard::new().and_then(|mut c| c.set().wait().text(text)).map_err(|e| e.to_string())
}

/// В Wayland программа не может нажимать клавиши в чужих окнах.
pub fn can_paste() -> bool {
    !wayland()
}

/// Чего не хватает для вставки.
pub fn paste_problem() -> Option<&'static str> {
    None
}

pub fn ask_paste() {}

/// Нажать Ctrl+V в активном окне, а в терминале — Ctrl+Shift+V.
pub fn paste() -> Result<(), String> {
    use x11rb::protocol::xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask};
    use x11rb::protocol::xtest::ConnectionExt as _;
    if !can_paste() {
        return Ok(());
    }
    let fail = |e: &dyn std::fmt::Display| tf!("Текст скопирован, но не вставлен: {e}", "The text is copied but not pasted: {e}");
    let (conn, n) = x11rb::connect(None).map_err(|e| fail(&e))?;
    let root = conn.setup().roots[n].root;
    let mods = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4;
    let held = || conn.query_pointer(root).ok().and_then(|c| c.reply().ok()).is_some_and(|r| u16::from(r.mask) & u16::from(mods) != 0);
    if !crate::proc::keys_free(held) {
        return Err(crate::proc::keys_held().into());
    }
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1).map_err(|e| fail(&e))?.reply().map_err(|e| fail(&e))?;
    let per = (map.keysyms_per_keycode as usize).max(1);
    let code = |sym: u32, usual: u8| map.keysyms.chunks(per).position(|s| s.contains(&sym)).map_or(usual, |i| min + i as u8);
    let mut keys = vec![code(0xffe3, 37), code(0x76, 55)];
    if terminal(&conn, root) {
        keys.insert(1, code(0xffe1, 50));
    }
    let press = |kind, k| conn.xtest_fake_input(kind, k, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0).map(drop).map_err(|e| fail(&e));
    for k in &keys {
        press(KEY_PRESS_EVENT, *k)?;
    }
    for k in keys.iter().rev() {
        press(KEY_RELEASE_EVENT, *k)?;
    }
    conn.sync().map_err(|e| fail(&e))
}

/// Активное окно — терминал.
fn terminal(conn: &RustConnection, root: u32) -> bool {
    let class = || {
        let atom = conn.intern_atom(true, b"_NET_ACTIVE_WINDOW").ok()?.reply().ok()?.atom;
        let win = conn.get_property(false, root, atom, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?.value32()?.next()?;
        let class = conn.get_property(false, win, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).ok()?.reply().ok()?;
        Some(String::from_utf8_lossy(&class.value).to_lowercase())
    };
    class().is_some_and(|c| ["term", "konsole", "kitty", "alacritty", "tilix", "ghostty", "ptyxis", "console"].iter().any(|t| c.contains(t)))
}

fn autostart_file() -> Option<PathBuf> {
    home("XDG_CONFIG_HOME", ".config").map(|d| d.join("autostart/diktovka.desktop"))
}

pub fn autostart() -> bool {
    autostart_file().is_some_and(|p| p.is_file())
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let p = autostart_file().ok_or(t!("не найдена домашняя папка", "home folder not found"))?;
    let r = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let text = format!("[Desktop Entry]\nType=Application\nName=Диктовка\nExec=\"{}\" --tray\nIcon=diktovka\nX-GNOME-Autostart-enabled=true\n", exe.display());
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, text))
    } else {
        std::fs::remove_file(p)
    };
    r.map_err(|e| e.to_string())
}

pub fn open_dir(p: &Path) -> std::io::Result<()> {
    let mut c = Command::new("xdg-open").arg(p).spawn()?;
    std::thread::spawn(move || c.wait());
    Ok(())
}

/// Ненавязчивое уведомление окружения.
pub fn notify(text: &str) {
    eprintln!("{text}");
    let _ = Command::new("notify-send").args(["--app-name=Диктовка", "--icon=diktovka", t!("Диктовка", "Diktovka"), text]).status();
}

pub fn message(text: &str) {
    let tries: [(&str, Vec<String>); 2] =
        [("zenity", vec!["--error".into(), "--no-markup".into(), "--title=Диктовка".into(), format!("--text={text}")]), ("kdialog", vec!["--title=Диктовка".into(), "--error".into(), text.into()])];
    if !tries.iter().any(|(p, a)| Command::new(p).args(a).stderr(Stdio::null()).status().is_ok()) {
        notify(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, PropMode, WindowClass};

    /// Какие клавиши доходят до активного окна. Только на виртуальном экране:
    /// `DIKTOVKA_PASTE_TEST=1 xvfb-run cargo test --release -- --ignored`.
    #[test]
    #[ignore]
    fn paste_reaches_active_window() {
        if std::env::var_os("DIKTOVKA_PASTE_TEST").is_none() {
            return;
        }
        let (c, n) = x11rb::connect(None).unwrap();
        let (root, win) = (c.setup().roots[n].root, c.generate_id().unwrap());
        c.create_window(0, win, root, 0, 0, 50, 50, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS).override_redirect(1)).unwrap();
        c.map_window(win).unwrap();
        c.sync().unwrap();
        c.set_input_focus(InputFocus::PARENT, win, 0u32).unwrap();
        let active = c.intern_atom(false, b"_NET_ACTIVE_WINDOW").unwrap().reply().unwrap().atom;
        c.change_property32(PropMode::REPLACE, root, active, AtomEnum::WINDOW, &[win]).unwrap();
        for (class, want) in [("gedit\0Gedit\0", 4), ("xterm\0XTerm\0", 5)] {
            c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, class.as_bytes()).unwrap();
            c.sync().unwrap();
            paste().unwrap();
            let last = loop {
                if let Event::KeyPress(e) = c.wait_for_event().unwrap() {
                    if e.detail == 55 {
                        break u16::from(e.state) & 5;
                    }
                }
            };
            assert_eq!(last, want, "{class}");
        }
    }
}
