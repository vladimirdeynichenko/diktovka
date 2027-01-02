//! Распознавание: живой текст во время речи и точный проход по всей записи.

use std::path::PathBuf;
use std::time::Instant;

use tinyasr::{DEFAULT_BEAM, Event, Models, Options, Session, Transcription, Word};

use crate::{english, translate};

const MODEL: &str = "en-ru-uk.tzf";

/// Папка models рядом с программой или выше по дереву (сборка из исходников).
pub fn models_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .skip(1)
        .flat_map(|d| [d.join("models"), d.join("Resources/models")])
        .find(|d| d.join(MODEL).is_file())
        .ok_or_else(|| t!("Не найдена модель распознавания. Переустановите программу", "The speech model is missing. Reinstall the program").into())
}

/// Для английского берём скачанную точную модель; не читается — работаем на встроенной.
pub fn load(lang: &str) -> Result<Models, String> {
    let dir = models_dir()?;
    let open = |p: PathBuf| Models::load_file(p, dir.join("silero_vad.onnx"));
    let own = english::model().filter(|_| lang == translate::EN).and_then(|p| open(p).map_err(|e| eprintln!("en.tzf: {e}")).ok());
    let mut m = own.map_or_else(|| open(dir.join(MODEL)), Ok).map_err(|e| tf!("Модель не загрузилась: {e}", "The model did not load: {e}"))?;
    // Без деления на абзацы работать можно.
    let _ = m.set_para_file(Some(&dir.join("tinypar.tpar")));
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    m.set_threads((cores / 2).clamp(1, 2));
    Ok(m)
}

fn text(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !(w.join || s.is_empty() || s.ends_with('\n')) {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s.trim().to_string()
}

pub fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

/// Текст, который появляется во время речи.
pub struct Live<'m> {
    s: Session<'m>,
    done: Vec<Word>,
    open: Vec<Word>,
}

impl<'m> Live<'m> {
    pub fn new(m: &'m Models, lang: &str) -> Result<Self, String> {
        let start = Instant::now();
        let opt = Options { clock: Some(Box::new(move || start.elapsed().as_secs_f64())), beam: 1, low_cpu: true, ..Default::default() };
        Ok(Self { s: Session::new(m, lang, opt)?, done: vec![], open: vec![] })
    }

    fn take(&mut self, events: Vec<Event>) {
        for e in events {
            match e {
                Event::Commit(w) => {
                    self.done.extend(w);
                    self.open.clear();
                }
                Event::Replace(w) => {
                    self.done = w;
                    self.open.clear();
                }
                Event::Partial { open, tail } => self.open = open.into_iter().chain(tail).collect(),
                Event::Eou { .. } => {}
            }
        }
    }

    pub fn push(&mut self, pcm: &[f32]) {
        let e = self.s.push(pcm);
        self.take(e);
    }

    pub fn finish(&mut self) {
        let e = self.s.finish();
        self.take(e);
    }

    pub fn text(&self) -> String {
        let mut w = self.done.clone();
        w.extend(self.open.iter().cloned());
        text(&w)
    }
}

/// Точный проход по всей записи.
pub fn transcribe(m: &Models, lang: &str, pcm: &[f32]) -> Result<String, String> {
    let mut f = Transcription::new(m, lang, DEFAULT_BEAM)?;
    f.push(pcm);
    f.finish();
    Ok(text(&f.flatten().collect::<Vec<_>>()))
}

/// Итог диктовки. Точный проход изредка теряет фразу целиком — тогда берём живой текст.
pub fn finish(m: &Models, lang: &str, live: &mut Live, pcm: &[f32]) -> Result<String, String> {
    let exact = transcribe(m, lang, pcm)?;
    let heard = word_count(&live.text());
    if heard >= 4 && word_count(&exact) * 10 < heard * 7 {
        live.finish();
        return Ok(live.text());
    }
    Ok(exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_words_and_paragraphs() {
        let w = |t: &str, join| Word { text: t.into(), start: 0.0, end: 0.0, join };
        let v = [w("Привет,", false), w("мир.", false), w("\n\n", true), w("Да", false), w("-да.", true)];
        assert_eq!(text(&v), "Привет, мир.\n\nДа-да.");
        assert_eq!(text(&[]), "");
    }
}
