//! Фоновый режим (`diktovka --tray`): значок в трее и горячая клавиша.
//!
//! Модель здесь не загружается: каждую диктовку ведёт отдельный процесс `diktovka --record`,
//! поэтому в простое программа почти не занимает память.

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::Shell::{NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::settings::Settings;
use crate::proc::{self, press, release, spawn, talk};
use crate::{sys, translate, update};

const WM_TRAY: u32 = WM_APP + 1;
const WM_TALK: u32 = WM_APP + 2;
const WM_RELOAD: u32 = WM_APP + 3;
const WM_RELEASE: u32 = WM_APP + 4;
const WM_NEWS: u32 = WM_APP + 5;
const ID_TALK: usize = 1;
const ID_TRANSLATE: usize = 5;
const ID_LIST: usize = 2;
const ID_SETTINGS: usize = 3;
const ID_EXIT: usize = 4;
const ID_UPDATE: usize = 6;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static KEY: AtomicU32 = AtomicU32::new(0);
static KEY_TR: AtomicU32 = AtomicU32::new(0);
/// Код нашей клавиши, пока её не отпустили.
static HELD: AtomicU32 = AtomicU32::new(0);

fn post(msg: u32) -> bool {
    unsafe {
        match FindWindowW(&sys::tray_class(), None) {
            Ok(h) => PostMessageW(h, msg, WPARAM(0), LPARAM(0)).is_ok(),
            Err(_) => false,
        }
    }
}

/// Закрыть фоновый процесс (для установщика и удаления).
pub fn quit() {
    post(WM_CLOSE);
}

/// Настройки изменились — перечитать горячую клавишу.
pub fn reload() {
    post(WM_RELOAD);
}

fn load_keys() {
    let s = Settings::load();
    KEY.store(s.hotkey.pack(), Ordering::Relaxed);
    KEY_TR.store(s.hotkey_tr.pack(), Ordering::Relaxed);
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    unsafe {
        if let Ok(m) = GetModuleHandleW(None) {
            nid.hIcon = LoadIconW(m, PCWSTR(1 as _)).unwrap_or_default();
        }
    }
    let tip: Vec<u16> = tf!("Диктовка — {}", "Diktovka — {}", Settings::load().hotkey.shown()).encode_utf16().collect();
    let n = tip.len().min(nid.szTip.len() - 1);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    nid
}

/// Уведомление о новой версии; щелчок по нему открывает обновление.
fn tell(hwnd: HWND) {
    let Some(v) = update::news() else { return };
    let mut nid = icon_data(hwnd);
    nid.uFlags |= NIF_INFO;
    let put = |to: &mut [u16], text: &str| {
        let text: Vec<u16> = text.encode_utf16().take(to.len() - 1).collect();
        to[..text.len()].copy_from_slice(&text);
    };
    put(&mut nid.szInfoTitle, &tf!("Вышла Диктовка {v}", "Diktovka {v} is out"));
    put(&mut nid.szInfo, t!("Нажмите, чтобы посмотреть, что нового, и обновить", "Click to see what is new and update"));
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Наше ли сочетание; `Some(true)` — диктовка с переводом.
fn ours(vk: u32) -> Option<bool> {
    let (key, key_tr) = (KEY.load(Ordering::Relaxed), KEY_TR.load(Ordering::Relaxed));
    if (key & 0xff != vk && key_tr & 0xff != vk) || sys::key_down(VK_LWIN.0 as u32) || sys::key_down(VK_RWIN.0 as u32) {
        return None;
    }
    let down = |v: u16| sys::key_down(v as u32) as u32;
    let now = vk | down(VK_CONTROL.0) << 8 | down(VK_SHIFT.0) << 9 | down(VK_MENU.0) << 10;
    let tr = if now == key { false } else if now == key_tr { true } else { return None };
    (!sys::exists(proc::PICKING)).then_some(tr)
}

unsafe extern "system" fn keyboard_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let vk = unsafe { (*(lp.0 as *const KBDLLHOOKSTRUCT)).vkCode };
        let up = matches!(wp.0 as u32, WM_KEYUP | WM_SYSKEYUP);
        if HELD.load(Ordering::Relaxed) == vk {
            // Автоповтор и отпускание нашей клавиши другим программам не достаются.
            if up {
                HELD.store(0, Ordering::Relaxed);
                unsafe {
                    let _ = PostMessageW(HWND(WINDOW.load(Ordering::Relaxed) as *mut _), WM_RELEASE, WPARAM(0), LPARAM(0));
                }
            }
            return LRESULT(1);
        }
        if !up && let Some(tr) = ours(vk) {
            HELD.store(vk, Ordering::Relaxed);
            unsafe {
                let _ = PostMessageW(HWND(WINDOW.load(Ordering::Relaxed) as *mut _), WM_TALK, WPARAM(tr as usize), LPARAM(0));
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let set = Settings::load();
        let busy = sys::exists(proc::STOP);
        let title = if busy { t!("Закончить диктовку", "Stop dictation") } else { t!("Диктовать", "Dictate") };
        let _ = AppendMenuW(menu, MF_STRING, ID_TALK, &HSTRING::from(format!("{title}\t{}", set.hotkey.shown())));
        if !busy {
            let title = tf!("Диктовать с переводом: {}\t{}", "Dictate with translation: {}\t{}", translate::name_inside(&set.target), set.hotkey_tr.shown());
            let _ = AppendMenuW(menu, MF_STRING, ID_TRANSLATE, &HSTRING::from(title));
        }
        let _ = AppendMenuW(menu, MF_STRING, ID_LIST, &HSTRING::from(t!("Последние тексты", "Recent texts")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        if let Some(v) = update::news() {
            let _ = AppendMenuW(menu, MF_STRING, ID_UPDATE, &HSTRING::from(tf!("Обновить до {v}…", "Update to {v}…")));
        }
        let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS, &HSTRING::from(t!("Настройки…", "Settings…")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, ID_EXIT, &HSTRING::from(t!("Выход", "Quit")));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TALK => press(wp.0 == 1),
            WM_RELEASE => release(),
            WM_RELOAD => {
                crate::i18n::set(&Settings::load().ui);
                load_keys();
                let _ = Shell_NotifyIconW(NIM_MODIFY, &icon_data(hwnd));
            }
            WM_NEWS => tell(hwnd),
            WM_TRAY => match (lp.0 & 0xffff) as u32 {
                WM_LBUTTONUP => spawn("--list"),
                NIN_BALLOONUSERCLICK => spawn("--new-version"),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            },
            WM_COMMAND => match wp.0 & 0xffff {
                id @ (ID_TALK | ID_TRANSLATE) => {
                    talk(id == ID_TRANSLATE);
                }
                ID_LIST => spawn("--list"),
                ID_SETTINGS => spawn("--settings"),
                ID_UPDATE => spawn("--new-version"),
                ID_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            },
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
            }
            WM_DESTROY => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
                PostQuitMessage(0);
            }
            // Проводник перезапустился — вернуть значок.
            m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                let _ = Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd));
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

pub fn run() -> Result<(), String> {
    if !sys::first_tray() {
        return Ok(());
    }
    let run = || -> windows::core::Result<()> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let class = sys::tray_class();
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() };
            RegisterClassW(&wc);
            TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), &class, &HSTRING::from(t!("Диктовка", "Diktovka")), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, hinst, None)?;
            WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
            load_keys();
            let _ = Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd));
            update::watch(|_| {
                let _ = post(WM_NEWS);
            });
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), hinst, 0)?;
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnhookWindowsHookEx(hook);
        }
        Ok(())
    };
    run().map_err(|e| e.message())
}
