//! Настройки: `settings.ini` («ключ=значение») в папке программы.
//! `DIKTOVKA_CONFIG_DIR` подменяет папку для проверок.

use std::collections::HashMap;
use std::path::PathBuf;

pub fn config_dir() -> Result<PathBuf, String> {
    let test = std::env::var_os("DIKTOVKA_CONFIG_DIR").map(PathBuf::from);
    let dir = test.or_else(crate::sys::config_dir).ok_or(t!("Не найдена папка настроек", "Settings folder not found"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// Command на клавиатуре Apple.
    pub cmd: bool,
    pub key: String,
}

/// Клавиши, которые можно назначить, и их коды Windows.
pub fn keys() -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = vec![("~".into(), 0xc0), ("Space".into(), 0x20), ("Insert".into(), 0x2d), ("Pause".into(), 0x13)];
    v.extend((1..=12).map(|n| (format!("F{n}"), 0x6f + n)));
    v.extend(('0'..='9').chain('A'..='Z').map(|c| (c.to_string(), c as u32)));
    v
}

impl Hotkey {
    pub fn parse(s: &str) -> Option<Self> {
        let mut h = Hotkey { ctrl: false, shift: false, alt: false, cmd: false, key: String::new() };
        for part in s.split('+') {
            match part {
                "Ctrl" => h.ctrl = true,
                "Shift" => h.shift = true,
                "Alt" => h.alt = true,
                "Cmd" if cfg!(target_os = "macos") => h.cmd = true,
                k if h.key.is_empty() && keys().iter().any(|(n, _)| n == k) => h.key = k.into(),
                _ => return None,
            }
        }
        (!h.key.is_empty()).then_some(h)
    }

    pub fn label(&self) -> String {
        let mut s = String::new();
        for (on, n) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+"), (self.cmd, "Cmd+")] {
            if on {
                s.push_str(n);
            }
        }
        s + &self.key
    }

    /// Как сочетание подписано на клавиатуре.
    pub fn shown(&self) -> String {
        if cfg!(target_os = "macos") { self.label().replace("Alt+", "Option+") } else { self.label() }
    }

    /// Код клавиши и модификаторы одним числом — для перехватчика.
    #[cfg_attr(unix, allow(dead_code))]
    pub fn pack(&self) -> u32 {
        let vk = keys().iter().find(|(n, _)| *n == self.key).map_or(0, |k| k.1);
        vk | (self.ctrl as u32) << 8 | (self.shift as u32) << 9 | (self.alt as u32) << 10
    }

    /// Такое сочетание мешало бы печатать или закрывать окна.
    pub fn problem(&self) -> Option<&'static str> {
        let typing = self.key.chars().count() == 1 || self.key == "Space";
        if typing && !self.ctrl && !self.alt && !self.cmd {
            return Some(t!("Добавьте Ctrl или Alt, иначе клавиша перестанет печатать", "Add Ctrl or Alt, or this key will stop typing"));
        }
        if cfg!(target_os = "macos") {
            return (self.cmd && !self.ctrl && !self.alt && typing).then_some(t!("Такие сочетания с Cmd нужны самим программам. Добавьте Ctrl или Option", "Apps need Cmd shortcuts like this one. Add Ctrl or Option"));
        }
        if self.ctrl && !self.shift && !self.alt && ["A", "C", "V", "X", "Z", "Y", "S"].contains(&self.key.as_str()) {
            return Some(t!("Это сочетание нужно для копирования, вставки и отмены", "This shortcut is needed for copy, paste and undo"));
        }
        (self.alt && self.key == "F4").then_some(t!("Это сочетание закрывает окна", "This shortcut closes windows"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub hotkey: Hotkey,
    /// Диктовка с переводом.
    pub hotkey_tr: Hotkey,
    /// Язык перевода.
    pub target: String,
    /// Язык интерфейса: «ru», «en» или пусто — как в системе.
    pub ui: String,
    /// Пусто — микрофон, выбранный в Windows.
    pub mic: String,
    pub lang: String,
    pub limit: usize,
    pub copy: bool,
    /// Вставлять готовый текст в активное окно; без копирования не бывает.
    pub paste: bool,
    /// Запись идёт, пока клавишу держат; короткое нажатие работает как обычно.
    pub hold: bool,
    /// Показывать текст рядом со значком ещё во время речи.
    pub live: bool,
    /// Раз в день узнавать, нет ли новой версии.
    pub updates: bool,
}

pub const LANGS: [(&str, &str); 2] = [("ru", "Русский"), ("en", "English")];
pub const LIMITS: [usize; 4] = [10, 20, 50, 100];

impl Default for Settings {
    fn default() -> Self {
        Settings { hotkey: Hotkey::parse("Ctrl+~").unwrap(), hotkey_tr: Hotkey::parse("Ctrl+Shift+~").unwrap(), target: "en".into(), ui: String::new(), mic: String::new(), lang: crate::i18n::resolve("").into(), limit: 20, copy: true, paste: true, hold: false, live: false, updates: true }
    }
}

impl Settings {
    pub fn load() -> Self {
        let text = config_dir().ok().and_then(|d| std::fs::read_to_string(d.join("settings.ini")).ok()).unwrap_or_default();
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Self {
        let m: HashMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let d = Settings::default();
        let get = |k: &str| m.get(k).copied();
        let copy = get("copy").map_or(d.copy, |v| v == "1");
        // Кто выключил копирование ещё до появления вставки, тому буфер не трогаем.
        let paste = get("paste").map_or(d.paste && copy, |v| v == "1");
        Settings {
            hotkey: get("hotkey").and_then(Hotkey::parse).filter(|h| h.problem().is_none()).unwrap_or(d.hotkey),
            hotkey_tr: get("hotkey_translate").and_then(Hotkey::parse).filter(|h| h.problem().is_none()).unwrap_or(d.hotkey_tr),
            target: get("translate_to").filter(|v| !v.is_empty()).unwrap_or(&d.target).into(),
            ui: get("ui").filter(|v| LANGS.iter().any(|l| l.0 == *v)).unwrap_or_default().into(),
            mic: get("mic").unwrap_or_default().into(),
            lang: get("lang").filter(|v| LANGS.iter().any(|l| l.0 == *v)).unwrap_or(&d.lang).into(),
            limit: get("limit").and_then(|v| v.parse().ok()).filter(|n| LIMITS.contains(n)).unwrap_or(d.limit),
            copy: copy || paste,
            paste,
            hold: get("hold") == Some("1"),
            live: get("live").map_or(d.live, |v| v == "1"),
            updates: get("updates").map_or(d.updates, |v| v == "1"),
        }
    }

    fn to_text(&self) -> String {
        format!("hotkey={}\nhotkey_translate={}\ntranslate_to={}\nui={}\nmic={}\nlang={}\nlimit={}\ncopy={}\npaste={}\nhold={}\nlive={}\nupdates={}\n", self.hotkey.label(), self.hotkey_tr.label(), self.target, self.ui, self.mic, self.lang, self.limit, self.copy as u8, self.paste as u8, self.hold as u8, self.live as u8, self.updates as u8)
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir()?;
        let tmp = dir.join("settings.ini.tmp");
        std::fs::write(&tmp, self.to_text()).and_then(|_| std::fs::rename(&tmp, dir.join("settings.ini"))).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys() {
        for s in ["Ctrl+~", "Ctrl+Alt+Shift+F5", "Pause", "Alt+Space"] {
            let h = Hotkey::parse(s).unwrap();
            assert_eq!(h.label(), s);
            assert_eq!(h.problem(), None, "{s}");
        }
        assert_eq!(Hotkey::parse("Ctrl+~").unwrap().pack(), 0xc0 | 1 << 8);
        for s in ["Ctrl", "", "Ctrl+Ы", "A+B"] {
            assert_eq!(Hotkey::parse(s), None, "{s}");
        }
        #[cfg(not(target_os = "macos"))]
        for s in ["Ctrl+C", "Alt+F4"] {
            assert!(Hotkey::parse(s).unwrap().problem().is_some(), "{s}");
        }
        for s in ["~", "Shift+S"] {
            assert!(Hotkey::parse(s).unwrap().problem().is_some(), "{s}");
        }
    }

    #[test]
    fn round_trip_and_bad_values() {
        let s = Settings { mic: "Микрофон (USB=2)".into(), limit: 50, copy: false, paste: false, hold: true, live: true, updates: false, lang: "en".into(), hotkey: Hotkey::parse("Alt+F9").unwrap(), hotkey_tr: Hotkey::parse("Ctrl+F9").unwrap(), target: "zh-Hans".into(), ui: "en".into() };
        assert_eq!(Settings::from_text(&s.to_text()), s);
        let p = Settings::from_text("copy=0\npaste=1");
        assert!(p.paste && p.copy, "вставка идёт через буфер обмена");
        assert!(Settings::from_text("copy=1").paste, "после обновления вставка включена");
        let p = Settings::from_text("copy=0");
        assert!(!p.paste && !p.copy, "копирование выключено — буфер не трогаем");
        assert!(!Settings::from_text("copy=1\npaste=0").paste);
        assert_eq!(Settings::from_text("hotkey=Shift+C\nlimit=7\nlang=xx\nмусор"), Settings::default());
    }
}
