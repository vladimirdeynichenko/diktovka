//! Общее для Linux и macOS: сигналы и блокировки между процессами программы.
//!
//! Сигнал — сокет в личной папке: пока процесс жив, до сокета можно достучаться,
//! а файл, оставшийся от упавшего процесса, отвечает отказом.

use std::fs::{DirBuilder, File};
use std::os::fd::AsRawFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::time::Duration;

use crate::proc::test_run;
use crate::sys;

fn run_dir() -> PathBuf {
    let dir = sys::run_base().join(if test_run() { "diktovka-test" } else { "diktovka" });
    let _ = DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    dir
}

fn path(what: &str) -> PathBuf {
    run_dir().join(what)
}

/// `None` у сокета — сигнал уже создан другим процессом.
pub struct Signal(Option<(UnixDatagram, PathBuf)>);

impl Signal {
    /// Второе значение — сигнал уже создан другим процессом.
    pub fn new(what: &str) -> Option<(Self, bool)> {
        let _lock = Lock::new("Signals");
        if exists(what) {
            return Some((Signal(None), true));
        }
        let p = path(what);
        let _ = std::fs::remove_file(&p);
        let s = UnixDatagram::bind(&p).ok()?;
        s.set_nonblocking(true).ok()?;
        Some((Signal(Some((s, p))), false))
    }

    /// Пришёл ли сигнал (заодно сбрасывает его).
    pub fn take(&self) -> bool {
        let Some((s, _)) = &self.0 else { return false };
        let mut got = false;
        while s.recv(&mut [0; 8]).is_ok() {
            got = true;
        }
        got
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        // Сначала файл, потом сокет: иначе можно удалить чужой, только что созданный.
        if let Some((_, p)) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Дождаться любого из сигналов; возвращает его номер.
pub fn wait_any(list: &[&Signal]) -> usize {
    let mut fds: Vec<libc::pollfd> =
        list.iter().map(|s| libc::pollfd { fd: s.0.as_ref().map_or(-1, |s| s.0.as_raw_fd()), events: libc::POLLIN, revents: 0 }).collect();
    loop {
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, -1) };
        if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return usize::MAX;
        }
        if let Some(i) = list.iter().position(|s| s.take()) {
            return i;
        }
    }
}

fn connect(what: &str) -> Option<UnixDatagram> {
    let s = UnixDatagram::unbound().ok()?;
    s.connect(path(what)).ok()?;
    Some(s)
}

/// Послать сигнал; `false` — его никто не ждёт.
pub fn signal(what: &str) -> bool {
    let Some(s) = connect(what) else { return false };
    let _ = s.set_nonblocking(true);
    // Переполненная очередь означает, что сигнал уже ждёт получателя.
    s.send(&[1]).is_ok_and(|n| n == 1) || exists(what)
}

pub fn exists(what: &str) -> bool {
    connect(what).is_some()
}

/// Блокировка между процессами; снимается сама, даже если процесс упал.
pub struct Lock(#[allow(dead_code)] Option<File>);

impl Lock {
    pub fn new(what: &str) -> Self {
        let f = File::create(path(&format!("{what}.lock"))).ok();
        if let Some(f) = &f {
            for _ in 0..500 {
                if f.try_lock().is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        Lock(f)
    }
}

/// Занять место единственного фонового процесса.
pub fn first_tray() -> bool {
    let Ok(f) = File::create(path("Tray.lock")) else { return false };
    let first = f.try_lock().is_ok();
    // Держим до конца процесса.
    std::mem::forget(f);
    first
}

pub fn start() {}

pub fn let_foreground() {}

/// Вывести окно списка вперёд.
pub fn bring_up(_: isize, ctx: &eframe::egui::Context) {
    use eframe::egui::ViewportCommand;
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

pub fn mic_default() -> &'static str {
    t!("Как в системе", "System default")
}
pub fn mic_fallback() -> &'static str {
    t!("Сейчас отключён, запись пойдёт с микрофона по умолчанию", "Disconnected now, the default microphone will be used")
}
pub fn autostart_label() -> &'static str {
    t!("Запускать при входе в систему", "Start at login")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals() {
        assert!(!signal("T1") && !exists("T1"));
        let (a, old) = Signal::new("T1").unwrap();
        assert!(!old && exists("T1") && !a.take());
        assert!(signal("T1") && signal("T1") && a.take() && !a.take());
        assert!(Signal::new("T1").unwrap().1);
        assert!(signal("T1"), "чужая копия не должна удалить сокет");
        let (b, _) = Signal::new("T2").unwrap();
        assert_eq!(wait_any(&[&b, &a]), 1);
        drop(a);
        assert!(!exists("T1"));
        // Файл, оставшийся от упавшего процесса.
        std::fs::write(path("T3"), "").unwrap();
        assert!(!Signal::new("T3").unwrap().1);
    }
}
