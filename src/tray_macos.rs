//! Фоновый режим в macOS: значок в строке меню и горячие клавиши.

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, DeclaredClass, class, declare_class, msg_send, msg_send_id, mutability, sel};
use objc2_foundation::NSObject;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::WindowId;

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
    Key(u32),
    Release,
    Menu(String),
    Reload,
    Quit,
    /// Вышла новая версия.
    News(String),
}

struct Tray {
    icon: Option<TrayIcon>,
    keys: GlobalHotKeyManager,
    /// Обычная диктовка и диктовка с переводом.
    set: [Option<HotKey>; 2],
    reopen: Option<Retained<Reopen>>,
}

declare_class!(
    /// Программу открыли из Finder или Launchpad, когда работает только фоновый режим.
    struct Reopen;

    unsafe impl ClassType for Reopen {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "DiktovkaReopen";
    }

    impl DeclaredClass for Reopen {}

    unsafe impl Reopen {
        #[method(reopen:reply:)]
        fn reopen(&self, _event: *mut AnyObject, _reply: *mut AnyObject) {
            spawn("--list");
        }
    }
);

fn listen_reopen() -> Retained<Reopen> {
    unsafe {
        let me: Retained<Reopen> = msg_send_id![Reopen::class(), new];
        let m: Retained<AnyObject> = msg_send_id![class!(NSAppleEventManager), sharedAppleEventManager];
        let (class, id) = (u32::from_be_bytes(*b"aevt"), u32::from_be_bytes(*b"rapp"));
        let _: () = msg_send![&m, setEventHandler: &*me, andSelector: sel!(reopen:reply:), forEventClass: class, andEventID: id];
        me
    }
}

fn key(h: &Hotkey) -> Option<HotKey> {
    let mut s = String::new();
    for (on, n) in [(h.ctrl, "control+"), (h.shift, "shift+"), (h.alt, "alt+"), (h.cmd, "super+")] {
        if on {
            s.push_str(n);
        }
    }
    s.push_str(if h.key == "~" { "Backquote" } else { &h.key });
    s.parse().ok()
}

fn menu(s: &Settings) -> Menu {
    let m = Menu::new();
    let item = |id: &str, text: String| MenuItem::with_id(id, text, true, None);
    let _ = m.append_items(&[
        &item("talk", tf!("Диктовать или закончить   {}", "Start or stop dictation   {}", s.hotkey.shown())),
        &item("translate", tf!("С переводом: {}   {}", "With translation: {}   {}", translate::name_inside(&s.target), s.hotkey_tr.shown())),
        &item("list", t!("Последние тексты", "Recent texts").into()),
        &PredefinedMenuItem::separator(),
        &item("settings", t!("Настройки…", "Settings…").into()),
        &PredefinedMenuItem::separator(),
        &item("quit", t!("Выход", "Quit").into()),
    ]);
    if let Some(v) = update::news() {
        let _ = m.insert(&item("update", tf!("Обновить до {v}…", "Update to {v}…")), 4);
    }
    m
}

impl Tray {
    fn load(&mut self) {
        let s = Settings::load();
        crate::i18n::set(&s.ui);
        let _ = self.keys.unregister_all(&self.set.iter().flatten().copied().collect::<Vec<_>>());
        self.set = [&s.hotkey, &s.hotkey_tr].map(|h| {
            let k = key(h)?;
            if self.keys.register(k).is_err() {
                sys::notify(&tf!("Сочетание {} занято другой программой. Выберите другое в настройках", "Another program already uses {}. Choose a different shortcut in Settings", h.shown()));
                return None;
            }
            Some(k)
        });
        let tip = tf!("Диктовка — {}", "Diktovka — {}", s.hotkey.shown());
        match &self.icon {
            Some(i) => {
                i.set_menu(Some(Box::new(menu(&s))));
                let _ = i.set_tooltip(Some(tip));
            }
            None => {
                let n = 44;
                self.icon = Icon::from_rgba(crate::icon_pixels::render(n), n as u32, n as u32)
                    .ok()
                    .and_then(|i| TrayIconBuilder::new().with_menu(Box::new(menu(&s))).with_tooltip(tip).with_icon(i).build().ok());
            }
        }
    }
}

impl ApplicationHandler<Cmd> for Tray {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::Init) {
            el.set_control_flow(ControlFlow::Wait);
            self.load();
            self.reopen = Some(listen_reopen());
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: Cmd) {
        match e {
            Cmd::Key(id) => {
                let n = self.set.iter().position(|k| k.is_some_and(|k| k.id() == id));
                if let Some(n) = n.filter(|_| !sys::exists(PICKING)) {
                    press(n == 1);
                }
            }
            Cmd::Release => release(),
            Cmd::Menu(id) => match id.as_str() {
                "talk" | "translate" => {
                    talk(id == "translate");
                }
                "list" => spawn("--list"),
                "settings" => spawn("--settings"),
                "update" => spawn("--new-version"),
                _ => el.exit(),
            },
            Cmd::Reload => self.load(),
            Cmd::Quit => el.exit(),
            Cmd::News(v) => {
                if let Some(i) = &self.icon {
                    i.set_menu(Some(Box::new(menu(&Settings::load()))));
                }
                sys::notify(&update::notice(&v));
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

pub fn run() -> Result<(), String> {
    if !sys::first_tray() {
        return Ok(());
    }
    let make = |n| sys::Signal::new(n).map(|s| s.0).ok_or(t!("не удалось запустить фоновый режим", "could not start in the background"));
    let (quit, reload) = (make(QUIT)?, make(RELOAD)?);
    let el = EventLoop::<Cmd>::with_user_event().with_activation_policy(ActivationPolicy::Accessory).build().map_err(|e| e.to_string())?;
    let p = el.create_proxy();
    std::thread::spawn(move || {
        loop {
            let c = if sys::wait_any(&[&quit, &reload]) == 1 { Cmd::Reload } else { Cmd::Quit };
            if p.send_event(c).is_err() {
                return;
            }
        }
    });
    let p = el.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        let _ = p.send_event(if e.state == HotKeyState::Pressed { Cmd::Key(e.id) } else { Cmd::Release });
    }));
    let p = el.create_proxy();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = p.send_event(Cmd::Menu(e.id.0));
    }));
    let p = el.create_proxy();
    update::watch(move |v| drop(p.send_event(Cmd::News(v.into()))));
    let keys = GlobalHotKeyManager::new().map_err(|e| tf!("Горячие клавиши не работают: {e}", "Shortcuts do not work: {e}"))?;
    let mut tray = Tray { icon: None, keys, set: [None; 2], reopen: None };
    el.run_app(&mut tray).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_known_to_macos() {
        for (k, _) in crate::settings::keys() {
            let h = Hotkey::parse(&format!("Ctrl+Cmd+{k}")).unwrap();
            assert!(key(&h).is_some(), "{k}");
        }
    }
}
