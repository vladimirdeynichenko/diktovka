//! Последние тексты: `history.json` в папке настроек, новые сверху.
//! Файл меняют и панель записи, и окно списка — под общей блокировкой.

use serde::{Deserialize, Serialize};

use crate::{proc, settings::config_dir, sys};

const FILE: &str = "history.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Время диктовки, мс от 1970 года; оно же — номер записи.
    pub id: i64,
    pub secs: f32,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tr: Option<Translation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Translation {
    pub lang: String,
    pub text: String,
}

pub fn load() -> Vec<Entry> {
    let Ok(dir) = config_dir() else { return vec![] };
    let Ok(data) = std::fs::read(dir.join(FILE)) else { return vec![] };
    serde_json::from_slice(&data).unwrap_or_default()
}

/// Изменить список и записать его; возвращает то, что получилось.
pub fn change(f: impl FnOnce(&mut Vec<Entry>)) -> Result<Vec<Entry>, String> {
    let _lock = sys::Lock::new("History");
    let dir = config_dir()?;
    let path = dir.join(FILE);
    let mut v: Vec<Entry> = match std::fs::read(&path) {
        Ok(data) => match serde_json::from_slice(&data) {
            Ok(v) => v,
            Err(_) => {
                // Повреждённый файл не затираем: вдруг из него можно достать тексты.
                std::fs::rename(&path, dir.join("history.bad.json")).map_err(|e| e.to_string())?;
                vec![]
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e.to_string()),
    };
    f(&mut v);
    v.sort_by_key(|e| std::cmp::Reverse(e.id));
    let data = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| e.to_string())?;
    Ok(v)
}

/// Записать новый текст; возвращает его номер.
pub fn add(text: &str, secs: f32, limit: usize) -> Result<i64, String> {
    let mut id = chrono::Utc::now().timestamp_millis();
    change(|v| id = insert(v, Entry { id, secs, text: text.into(), tr: None }, limit))?;
    sys::signal(proc::CHANGED);
    Ok(id)
}

pub fn set_translation(id: i64, tr: Translation) -> Result<(), String> {
    change(|v| {
        if let Some(e) = v.iter_mut().find(|e| e.id == id) {
            e.tr = Some(tr);
        }
    })?;
    sys::signal(proc::CHANGED);
    Ok(())
}

fn insert(v: &mut Vec<Entry>, mut e: Entry, limit: usize) -> i64 {
    while v.iter().any(|x| x.id == e.id) {
        e.id += 1;
    }
    let id = e.id;
    v.insert(0, e);
    v.sort_by_key(|e| std::cmp::Reverse(e.id));
    v.truncate(limit);
    id
}

/// Вернуть удалённое, не задваивая то, что осталось.
pub fn restore(v: &mut Vec<Entry>, back: Vec<Entry>) {
    for e in back {
        if !v.iter().any(|x| x.id == e.id) {
            v.push(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: i64) -> Entry {
        Entry { id, secs: 1.0, text: format!("текст {id}"), tr: None }
    }

    #[test]
    fn keeps_newest_within_limit() {
        let mut v = vec![];
        for i in 0..25 {
            insert(&mut v, e(i), 20);
        }
        insert(&mut v, e(24), 20); // тот же миг — обе записи остаются
        assert_eq!(v.len(), 20);
        assert_eq!((v[0].id, v[1].id, v[19].id), (25, 24, 6));
    }

    #[test]
    fn reads_files_of_the_first_version() {
        let v: Vec<Entry> = serde_json::from_str(r#"[{"id":1,"secs":1.0,"text":"текст 1"}]"#).unwrap();
        assert_eq!(v, [e(1)]);
        assert!(!serde_json::to_string(&v).unwrap().contains("tr"));
    }

    #[test]
    fn restore_does_not_duplicate() {
        let mut v = vec![e(3), e(1)];
        restore(&mut v, vec![e(2), e(3)]);
        assert_eq!(v.len(), 3);
    }
}
