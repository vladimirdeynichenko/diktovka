//! Точная модель английской речи: скачивается по кнопке и работает вместо встроенной, общей для русского и английского.

use std::path::PathBuf;
use std::sync::Arc;

use crate::translate::{self, Job};
use crate::update;

/// Адрес закреплён за версией tinyasr из `vendor/tinyasr/COMMIT`.
const URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/1aeee83863b9fd795a8b994965d379735dfdab67/models/en.tzf.gz";
const SUM: &str = "90099a89382206519d84202a902d818cac6779187932e2b1f4571c48ba314574";
/// Байт к скачиванию и после распаковки.
pub const SIZE: u64 = 35_370_459;
const FULL: u64 = 39_890_767;

/// Рядом с папкой скачанных языков перевода.
fn path() -> Result<PathBuf, String> {
    Ok(translate::dir()?.with_file_name("speech").join("en.tzf"))
}

/// Скачанная модель, если она на месте целиком.
pub fn model() -> Option<PathBuf> {
    path().ok().filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() == FULL))
}

pub fn remove() -> Result<(), String> {
    std::fs::remove_file(path()?).map_err(|e| e.to_string())
}

pub fn download(wake: impl FnOnce() + Send + 'static) -> Arc<Job> {
    Job::start(translate::EN, SIZE, work, wake)
}

fn work(job: &Job) -> Result<(), String> {
    let dir = update::temp_dir()?;
    let r = get(job, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    // Отмена — не ошибка.
    if job.cancelled() { Ok(()) } else { r }
}

fn get(job: &Job, dir: &std::path::Path) -> Result<(), String> {
    const NAME: &str = "en.tzf.gz";
    update::fetch(URL, dir, NAME, 1800, job.stop(), &|n| job.set_done(n))?;
    let gz = dir.join(NAME);
    if !update::sha256(&gz).is_ok_and(|s| s == SUM) {
        return Err(t!("файл скачался с ошибкой: контрольная сумма не совпала", "the download is damaged: the checksum does not match").into());
    }
    let to = path()?;
    let part = to.with_extension("part");
    let unpack = || -> std::io::Result<()> {
        std::fs::create_dir_all(to.parent().unwrap_or(dir))?;
        let mut out = std::fs::File::create(&part)?;
        std::io::copy(&mut flate2::read::GzDecoder::new(std::fs::File::open(&gz)?), &mut out)?;
        out.sync_all()?;
        drop(out);
        if job.cancelled() { std::fs::remove_file(&part) } else { std::fs::rename(&part, &to) }
    };
    unpack().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        tf!("не сохраняется на диск: {e}", "could not save to disk: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Нужен интернет и `DIKTOVKA_CONFIG_DIR`: cargo test --release -- --ignored
    #[test]
    #[ignore]
    fn downloads_cancels_and_removes_english() {
        assert!(std::env::var_os("DIKTOVKA_CONFIG_DIR").is_some());
        let wait = |j: &Job, stop_at: f32| loop {
            if j.part() >= stop_at {
                j.cancel();
            }
            if let Some(r) = j.take_end() {
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(wait(&download(|| ()), 0.1), Ok(()));
        assert!(model().is_none());
        assert_eq!(wait(&download(|| ()), 2.0), Ok(()));
        // Имя языка есть только в своей модели: русского в ней нет.
        assert!(crate::speech::Live::new(&crate::speech::load("en").unwrap(), "ru").is_err());
        assert!(crate::speech::Live::new(&crate::speech::load("ru").unwrap(), "ru").is_ok());
        // Файл правильной длины, но испорченный: работает встроенная модель.
        std::fs::write(path().unwrap(), vec![0u8; FULL as usize]).unwrap();
        assert!(crate::speech::Live::new(&crate::speech::load("en").unwrap(), "ru").is_ok());
        remove().unwrap();
        assert!(model().is_none());
    }
}
