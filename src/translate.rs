//! Перевод текста на этом компьютере моделями Mozilla (те же, что в Firefox).
//!
//! Модель переводит в одну сторону, и одна из сторон — всегда английский. Поэтому русская речь
//! идёт на немецкий в два шага: ru-en, затем en-de. Модель ru-en лежит в установщике, остальные
//! скачиваются по кнопке. Интернет нужен только для скачивания.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use fxtranslate::cache::{Cache, ModelFiles};
use fxtranslate::engine::Engine;
use fxtranslate::fetch::{DownloadOutcome, Fetch, FetchError, NetworkFetch, Sink};
use fxtranslate::loader;

use crate::langs::CATALOG;
use crate::{i18n, speech};

pub const EN: &str = "en";

/// Папка скачанных языков. Проверочный запуск держит их в своём профиле.
pub fn dir() -> Result<PathBuf, String> {
    let test = std::env::var_os("DIKTOVKA_CONFIG_DIR").map(PathBuf::from);
    test.or_else(crate::sys::data_dir).map(|d| d.join("translate")).ok_or(t!("Не найдена папка для языков", "Languages folder not found").into())
}

fn cache() -> Result<Cache, String> {
    dir().map(Cache::with_root)
}

fn model(from: &str, to: &str) -> Option<ModelFiles> {
    let own = cache().ok().and_then(|c| c.cached_model(from, to));
    own.or_else(|| Cache::with_root(speech::models_dir().ok()?.join("translate")).cached_model(from, to))
}

pub fn name(code: &str) -> &str {
    if code == EN { t!("Английский", "English") } else { CATALOG.iter().find(|l| l.0 == code).map_or(code, |l| if i18n::en() { l.2 } else { l.1 }) }
}

/// Название посреди фразы: по-русски со строчной буквы, по-английски с заглавной.
pub fn name_inside(code: &str) -> String {
    if i18n::en() { name(code).into() } else { name(code).to_lowercase() }
}

/// Языки, на которые можно переводить уже сейчас: английский и папки `en-xx`.
pub fn installed() -> Vec<String> {
    let mut v: Vec<String> = dir()
        .and_then(|d| std::fs::read_dir(d).map_err(|e| e.to_string()))
        .map(|list| list.flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_prefix("en-")?.to_string())).filter(|c| model(EN, c).is_some()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| name(a).cmp(name(b)));
    v.insert(0, EN.into());
    v
}

fn legs(from: &str, to: &str) -> Result<Vec<ModelFiles>, String> {
    if from == to {
        return Err(t!("Речь и перевод на одном языке. Выберите другой в настройках", "Speech and translation are in the same language. Choose another one in Settings").into());
    }
    let mut v = vec![];
    if from != EN {
        v.push(model(from, EN).ok_or(t!("Не найдена модель перевода. Переустановите программу", "The translation model is missing. Reinstall the program"))?);
    }
    if to != EN {
        v.push(model(EN, to).ok_or_else(|| tf!("Язык не скачан: {}. Добавьте его в настройках", "This language is not downloaded: {}. Add it in Settings", name_inside(to)))?);
    }
    Ok(v)
}

/// Можно ли перевести: узнаём до записи, чтобы не говорить впустую.
pub fn ready(from: &str, to: &str) -> Result<(), String> {
    legs(from, to).map(|_| ())
}

pub fn translate(text: &str, from: &str, to: &str) -> Result<String, String> {
    #[cfg(target_arch = "x86_64")]
    if !std::arch::is_x86_feature_detected!("avx2") {
        return Err(t!("этот процессор слишком старый для перевода", "this processor is too old for translation").into());
    }
    let mut s = text.to_string();
    for f in legs(from, to)? {
        // На повреждённом файле библиотека может и паниковать; диктовка из-за этого пропадать не должна.
        let r = catch_unwind(AssertUnwindSafe(|| Engine::load(&f.model, &f.src_vocab, &f.trg_vocab).map(|e| e.translate_long(&s))));
        s = r.ok().and_then(Result::ok).ok_or(t!("файлы языка повреждены, удалите его и скачайте заново", "the language files are damaged, delete the language and download it again"))?;
    }
    let s = s.trim();
    if s.is_empty() { Err(t!("перевод получился пустым", "the translation came out empty").into()) } else { Ok(s.into()) }
}

/// Удалить скачанный язык.
pub fn remove(code: &str) -> Result<(), String> {
    cache()?.remove_pair(&format!("en-{code}")).map(|_| ())
}

/// Скачивание одного языка.
pub struct Job {
    pub code: String,
    total: u64,
    done: AtomicU64,
    cancel: AtomicBool,
    end: Mutex<Option<Result<(), String>>>,
}

impl Job {
    /// Запустить `work` в отдельном потоке; `wake` вызывается по окончании.
    pub fn start(code: &str, total: u64, work: fn(&Job) -> Result<(), String>, wake: impl FnOnce() + Send + 'static) -> Arc<Job> {
        let job = Arc::new(Job { code: code.into(), total, done: AtomicU64::new(0), cancel: AtomicBool::new(false), end: Mutex::new(None) });
        let j = job.clone();
        std::thread::spawn(move || {
            let r = catch_unwind(AssertUnwindSafe(|| work(&j))).unwrap_or_else(|_| Err(t!("внутренняя ошибка", "internal error").into()));
            *j.end.lock().unwrap() = Some(r);
            wake();
        });
        job
    }

    pub fn set_done(&self, n: u64) {
        self.done.store(n, Ordering::Relaxed);
    }

    pub fn stop(&self) -> &AtomicBool {
        &self.cancel
    }

    pub fn part(&self) -> f32 {
        (self.done.load(Ordering::Relaxed) as f32 / self.total.max(1) as f32).min(1.0)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn take_end(&self) -> Option<Result<(), String>> {
        self.end.lock().unwrap().take()
    }
}

struct Net<'a> {
    net: NetworkFetch,
    job: &'a Job,
    /// Байты уже скачанных файлов языка.
    before: Cell<u64>,
}

/// Запись, которая обрывается по отмене.
struct Stoppable<'a>(&'a mut dyn Sink, &'a Job);

impl std::io::Write for Stoppable<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.1.cancelled() { Err(std::io::Error::other("отменено")) } else { self.0.write(b) }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl std::io::Seek for Stoppable<'_> {
    fn seek(&mut self, p: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(p)
    }
}

impl Fetch for Net<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        self.net.get(url)
    }

    fn get_to(&self, url: &str, from: u64, sink: &mut dyn Sink, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<DownloadOutcome, FetchError> {
        let stop = || FetchError { message: "отменено".into(), retryable: false };
        if self.job.cancelled() {
            return Err(stop());
        }
        let mut last = 0;
        let r = self.net.get_to(url, from, &mut Stoppable(sink, self.job), &mut |n, all| {
            last = n;
            self.job.done.store(self.before.get() + n, Ordering::Relaxed);
            progress(n, all);
        });
        if self.job.cancelled() {
            return Err(stop());
        }
        if r.is_ok() {
            self.before.set(self.before.get() + last);
        }
        r
    }
}

/// Скачать язык в отдельном потоке; `wake` вызывается по окончании.
pub fn download(code: &str, wake: impl FnOnce() + Send + 'static) -> Arc<Job> {
    let total = CATALOG.iter().find(|l| l.0 == code).map_or(0, |l| l.3);
    Job::start(code, total, fetch, wake)
}

fn fetch(job: &Job) -> Result<(), String> {
    let cache = cache()?;
    let net = Net { net: NetworkFetch::new(), job, before: Cell::new(0) };
    let r = loader::ensure_files(&net, &cache, EN, &job.code);
    if r.is_err() && cache.cached_model(EN, &job.code).is_none() {
        // Недокачанный язык места не занимает.
        let _ = cache.remove_pair(&format!("en-{}", job.code));
    }
    if job.cancelled() {
        return Ok(());
    }
    r.map(|_| ()).map_err(|e| {
        eprintln!("{e}");
        let why = if e.starts_with("no ") { t!("этого языка нет в списке для загрузки", "this language is not available for download") } else { t!("проверьте интернет и место на диске", "check your internet connection and disk space") };
        tf!("{}: не удалось скачать, {why}", "{}: download failed, {why}", name(&job.code))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_missing_languages() {
        assert_eq!((name("en"), name("de"), name("xx")), ("Английский", "Немецкий", "xx"));
        assert!(ready("ru", "ru").is_err());
        assert!(ready("ru", "xx").is_err_and(|e| e.contains("не скачан")));
        assert!(ready("ru", "en").is_ok());
    }

    #[test]
    fn translates_and_keeps_paragraphs() {
        let s = translate("Добрый день! Мы ждём вас завтра.\n\nСпасибо за помощь.", "ru", "en").unwrap();
        assert_eq!(s.matches("\n\n").count(), 1, "{s}");
        assert!(s.to_lowercase().contains("tomorrow") && s.to_lowercase().contains("thank"), "{s}");
    }

    /// Нужен интернет и `DIKTOVKA_CONFIG_DIR`: cargo test --release -- --ignored
    #[test]
    #[ignore]
    fn downloads_cancels_and_removes() {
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
        let j = download("ro", || ());
        assert_eq!(wait(&j, 0.2), Ok(()));
        assert!(j.cancelled() && !dir().unwrap().join("en-ro").exists());

        let j = download("ro", || ());
        assert_eq!(wait(&j, 2.0), Ok(()));
        println!("доля {}", j.part());
        assert!(j.part() > 0.97 && installed().contains(&"ro".to_string()));
        println!("{}", translate("Добрый день! Мы ждём вас завтра.\n\nСпасибо за помощь.", "ru", "ro").unwrap());

        // Повреждённый файл — понятная ошибка, а не падение.
        let f = std::fs::read_dir(dir().unwrap().join("en-ro")).unwrap().flatten().map(|e| e.path()).find(|p| p.to_string_lossy().contains("model.")).unwrap();
        let data = std::fs::read(&f).unwrap();
        std::fs::write(&f, &data[..data.len() / 3]).unwrap();
        println!("{:?}", translate("Привет", "ru", "ro").unwrap_err());

        assert!(wait(&download("xx", || ()), 2.0).unwrap_err().contains("нет в списке"));
        remove("ro").unwrap();
        assert_eq!(installed(), ["en"]);
    }
}
