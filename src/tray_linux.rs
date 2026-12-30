//! Фоновый режим в Linux: значок в области уведомлений и горячие клавиши.
//!
//! В X11 клавиши захватываются напрямую. В Wayland это делает сама система через портал
//! GlobalShortcuts (KDE Plasma, GNOME 48 и новее, Hyprland); если портала нет, остаётся
//! назначить команду `diktovka --record` в параметрах клавиатуры.

use std::os::unix::process::CommandExt;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use ksni::blocking::TrayMethods;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xkb::{ConnectionExt as _, ID, PerClientFlag};
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};

use crate::proc::{PICKING, QUIT, RELOAD, press, release, spawn, talk};
use crate::settings::{Hotkey, Settings};
use crate::{sys, translate, update};

pub fn quit() {
    sys::signal(QUIT);
}

pub fn reload() {
    sys::signal(RELOAD);
}

enum Cmd {
    Talk(bool),
    /// Горячую клавишу нажали и отпустили.
    Press(bool),
    Release,
    Quit,
    Reload,
    /// Вышла новая версия.
    News(String),
}

struct Tray {
    set: Settings,
    tx: Sender<Cmd>,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "diktovka".into()
    }

    fn title(&self) -> String {
        t!("Диктовка", "Diktovka").into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [24, 48].map(|n| ksni::Icon { width: n as i32, height: n as i32, data: crate::icon_pixels::render(n).chunks_exact(4).flat_map(|c| [c[3], c[0], c[1], c[2]]).collect() }).into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: tf!("Диктовка — {}", "Diktovka — {}", self.set.hotkey.shown()), ..Default::default() }
    }

    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        spawn("--list");
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::MenuItem::Separator;
        let item = |label: String, f: fn(&Tray)| ksni::menu::StandardItem { label, activate: Box::new(move |t: &mut Tray, _| f(t)), ..Default::default() }.into();
        let s = &self.set;
        let mut list = vec![
            item(tf!("Диктовать или закончить   {}", "Start or stop dictation   {}", s.hotkey.shown()), |t| drop(t.tx.send(Cmd::Talk(false)))),
            item(tf!("С переводом: {}   {}", "With translation: {}   {}", translate::name_inside(&s.target), s.hotkey_tr.shown()), |t| drop(t.tx.send(Cmd::Talk(true)))),
            item(t!("Последние тексты", "Recent texts").into(), |_| spawn("--list")),
            Separator,
            item(t!("Настройки…", "Settings…").into(), |_| spawn("--settings")),
            Separator,
            item(t!("Выход", "Quit").into(), |t| drop(t.tx.send(Cmd::Quit))),
        ];
        if let Some(v) = update::news() {
            list.insert(list.len() - 3, item(tf!("Обновить до {v}…", "Update to {v}…"), |_| spawn("--new-version")));
        }
        list
    }
}

pub fn run() -> Result<(), String> {
    if !sys::first_tray() {
        return Ok(());
    }
    let make = |n| sys::Signal::new(n).map(|s| s.0).ok_or(t!("не удалось запустить фоновый режим", "could not start in the background"));
    let (quit, reload) = (make(QUIT)?, make(RELOAD)?);
    let set = Settings::load();
    let (tx, rx) = channel();
    // Значка может не быть (GNOME без расширения) или появиться позже: клавиши работают и так.
    let tray = Tray { set: set.clone(), tx: tx.clone() }.assume_sni_available(true).spawn();
    if let Err(e) = &tray {
        eprintln!("Нет значка в трее: {e}");
    }
    let (t, news) = (tx.clone(), tx.clone());
    std::thread::spawn(move || {
        let got = sys::wait_any(&[&quit, &reload]);
        let _ = t.send(if got == 1 { Cmd::Reload } else { Cmd::Quit });
        // Сигналы живут до конца процесса.
        std::thread::park();
    });
    std::thread::spawn(move || {
        let r = if sys::wayland() && std::env::var_os("DIKTOVKA_X11_KEYS").is_none() { portal(&set, &tx) } else { x11(&set, &tx) };
        if let Err(e) = r {
            sys::notify(&e);
        }
    });
    let t = news;
    update::watch(move |v| drop(t.send(Cmd::News(v.into()))));
    for c in rx {
        match c {
            Cmd::Talk(_) | Cmd::Press(_) if sys::exists(PICKING) => {}
            Cmd::Talk(tr) => {
                talk(tr);
            }
            Cmd::Press(tr) => press(tr),
            Cmd::Release => release(),
            Cmd::Quit => break,
            Cmd::News(v) => {
                if let Ok(t) = &tray {
                    t.update(|_| {}); // перечитать меню
                }
                sys::notify(&update::notice(&v));
            }
            Cmd::Reload => {
                if let Ok(exe) = std::env::current_exe() {
                    // Новый образ вместо этого процесса: клавиши и значок освобождаются сами.
                    return Err(tf!("фоновый режим не перезапустился: {}", "the background process did not restart: {}", std::process::Command::new(exe).arg("--tray").exec()));
                }
            }
        }
    }
    if let Ok(t) = tray {
        t.shutdown().wait();
    }
    Ok(())
}

/// Знак X11 и место клавиши на клавиатуре — запасной вариант для раскладок без латиницы.
fn x_key(key: &str) -> Option<(u32, u8)> {
    let row = |s: &str, first: u8| s.find(key).map(|i| first + i as u8);
    Some(match key {
        "~" => (0x60, 49),
        "Space" => (0x20, 65),
        "Insert" => (0xff63, 118),
        "Pause" => (0xff13, 127),
        k if k.len() > 1 => {
            let n: u8 = k.strip_prefix('F')?.parse().ok()?;
            (0xffbd + n as u32, if n <= 10 { 66 + n } else { 84 + n })
        }
        k => (k.to_ascii_lowercase().as_bytes()[0] as u32, row("1234567890", 10).or(row("QWERTYUIOP", 24)).or(row("ASDFGHJKL", 38)).or(row("ZXCVBNM", 52))?),
    })
}

fn x_mods(h: &Hotkey) -> ModMask {
    let on = |b: bool, m: ModMask| if b { m } else { ModMask::default() };
    on(h.ctrl, ModMask::CONTROL) | on(h.shift, ModMask::SHIFT) | on(h.alt, ModMask::M1)
}

fn x11(set: &Settings, tx: &Sender<Cmd>) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| tf!("Горячие клавиши не работают: {e}", "Shortcuts do not work: {e}");
    let (conn, screen) = x11rb::connect(None).map_err(|e| fail(&e))?;
    let root = conn.setup().roots[screen].root;
    // Без этого удержание клавиши выглядит как частые нажатия и отпускания.
    let _ = conn.xkb_use_extension(1, 0).ok().and_then(|c| c.reply().ok());
    let flag = PerClientFlag::DETECTABLE_AUTO_REPEAT;
    let _ = conn.xkb_per_client_flags(ID::USE_CORE_KBD.into(), flag, flag, Default::default(), Default::default(), Default::default()).ok().and_then(|c| c.reply().ok());

    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1).map_err(|e| fail(&e))?.reply().map_err(|e| fail(&e))?;
    let per = (map.keysyms_per_keycode as usize).max(1);
    let mut keys = vec![];
    let mut busy = vec![];
    for (h, tr) in [(&set.hotkey, false), (&set.hotkey_tr, true)] {
        let Some((sym, place)) = x_key(&h.key) else { continue };
        let code = map.keysyms.chunks(per).position(|s| s.contains(&sym)).map_or(place, |i| min + i as u8);
        let mods = x_mods(h);
        // С учётом Num Lock и Caps Lock. Прежний процесс мог ещё не отпустить клавишу — пробуем снова.
        let grab = || {
            [ModMask::default(), ModMask::M2, ModMask::LOCK, ModMask::M2 | ModMask::LOCK]
                .iter()
                .all(|m| conn.grab_key(true, root, mods | *m, code, GrabMode::ASYNC, GrabMode::ASYNC).is_ok_and(|c| c.check().is_ok()))
        };
        let ok = (0..10).any(|i| {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(100));
            }
            grab()
        });
        if ok { keys.push((code, u16::from(mods), tr)) } else { busy.push(h.shown()) }
    }
    if !busy.is_empty() {
        sys::notify(&tf!("Сочетание {} занято другой программой. Выберите другое в настройках", "Another program already uses {}. Choose a different shortcut in Settings", busy.join(t!(" и ", " and "))));
    }
    let mut held = 0;
    loop {
        match conn.wait_for_event().map_err(|e| fail(&e))? {
            Event::KeyPress(e) if e.detail != held => {
                let state = u16::from(e.state) & u16::from(ModMask::CONTROL | ModMask::SHIFT | ModMask::M1 | ModMask::M4);
                if let Some(&(.., tr)) = keys.iter().find(|(c, m, _)| *c == e.detail && *m == state) {
                    held = e.detail;
                    let _ = tx.send(Cmd::Press(tr));
                }
            }
            Event::KeyRelease(e) if e.detail == held => {
                held = 0;
                let _ = tx.send(Cmd::Release);
            }
            _ => {}
        }
    }
}

/// Сочетание в записи портала: «CTRL+SHIFT+grave».
fn portal_key(h: &Hotkey) -> String {
    let mut s = String::new();
    for (on, n) in [(h.ctrl, "CTRL+"), (h.alt, "ALT+"), (h.shift, "SHIFT+")] {
        if on {
            s.push_str(n);
        }
    }
    s + &match h.key.as_str() {
        "~" => "grave".to_string(),
        "Space" => "space".into(),
        k if k.len() == 1 => k.to_lowercase(),
        k => k.into(),
    }
}

fn portal(set: &Settings, tx: &Sender<Cmd>) -> Result<(), String> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use futures_util::{StreamExt, stream};
    let work = async {
        // Без регистрации портал не знает, чьё это сочетание. Старые порталы так не умеют — не страшно.
        if let Ok(id) = sys::APP_ID.parse::<ashpd::AppID>() {
            let _ = ashpd::register_host_app(id).await;
        }
        let p = GlobalShortcuts::new().await?;
        let s = p.create_session().await?;
        let down = p.receive_activated().await?.map(|e| Cmd::Press(e.shortcut_id() == "translate"));
        let up = p.receive_deactivated().await?.map(|_| Cmd::Release);
        let mut on = stream::select(Box::pin(down), Box::pin(up));
        let make = |id: &str, name: &str, h: &Hotkey| NewShortcut::new(id, name).preferred_trigger(Some(portal_key(h).as_str()));
        let list = [make("talk", t!("Диктовать", "Dictate"), &set.hotkey), make("translate", t!("Диктовать с переводом", "Dictate with translation"), &set.hotkey_tr)];
        p.bind_shortcuts(&s, &list, None).await?.response()?;
        while let Some(e) = on.next().await {
            let _ = tx.send(e);
        }
        Ok::<_, ashpd::Error>(())
    };
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(work).map_err(|e| {
        eprintln!("портал GlobalShortcuts: {e}");
        tf!("Система не дала назначить {}. Назначьте в параметрах клавиатуры команду «diktovka --record», а для перевода — «diktovka --record-translate»", "The system did not allow the shortcut {}. In your keyboard settings, assign a key to the command “diktovka --record”, and “diktovka --record-translate” for translation", set.hotkey.shown())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_place() {
        let mut seen = std::collections::HashSet::new();
        for (k, _) in crate::settings::keys() {
            let (_, place) = x_key(&k).unwrap_or_else(|| panic!("{k}"));
            assert!(seen.insert(place), "{k}");
        }
        assert_eq!((x_key("F1"), x_key("F11"), x_key("Q")), (Some((0xffbe, 67)), Some((0xffc8, 95)), Some((0x71, 24))));
        assert_eq!(portal_key(&Hotkey::parse("Ctrl+Shift+~").unwrap()), "CTRL+SHIFT+grave");
    }
}
