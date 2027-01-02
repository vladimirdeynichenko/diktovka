//! Окно «Последние тексты» и настройки.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use chrono::{Local, TimeZone};
use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Sense, Stroke, ViewportCommand, vec2};

use crate::capture::Capture;
use crate::history::{self, Entry};
use crate::settings::{self, Hotkey, LANGS, LIMITS, Settings};
use crate::theme::{self, Palette};
use crate::ui::{self, Icon, chip, icon_button, icon_primary};
use crate::langs::CATALOG;
use crate::update::{State, Updater};
use crate::{english, i18n, mic, proc, speech, sys, translate, tray, update};

/// Имя программы для Linux: по нему окружение находит значок и ярлык.
const APP_ID: &str = "io.github.vladimirdeynichenko.Diktovka";
const UNDO: f32 = 8.0;
const AMBER: Color32 = Color32::from_rgb(245, 170, 60);

#[derive(Clone, Copy, PartialEq, Hash)]
enum View {
    List,
    Settings,
    Langs,
    Update,
}

/// С чего открыть окно.
#[derive(Clone, Copy, PartialEq)]
pub enum Start {
    List,
    Settings,
    Update,
}

#[derive(Default)]
struct Inbox {
    changed: AtomicBool,
    settings: AtomicBool,
    update: AtomicBool,
    window: AtomicIsize,
}

pub fn run(start: Start) -> Result<(), String> {
    let make = |n| sys::Signal::new(n).ok_or(t!("не удалось открыть окно", "could not open the window"));
    let (show, running) = make(proc::SHOW)?;
    if running {
        sys::let_foreground();
        sys::signal(match start {
            Start::List => proc::SHOW,
            Start::Settings => proc::SHOW_SETTINGS,
            Start::Update => proc::SHOW_UPDATE,
        });
        return Ok(());
    }
    let (show_settings, _) = make(proc::SHOW_SETTINGS)?;
    let (show_update, _) = make(proc::SHOW_UPDATE)?;
    let (changed, _) = make(proc::CHANGED)?;
    let inbox = Arc::new(Inbox::default());

    let vp = egui::ViewportBuilder::default()
        .with_title(t!("Диктовка", "Diktovka"))
        .with_app_id(APP_ID)
        .with_icon(Arc::new(theme::app_icon()))
        .with_inner_size([560.0, 660.0])
        .with_min_inner_size([420.0, 420.0])
        .with_transparent(true);
    let native = eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() };
    eframe::run_native(
        "Diktovka",
        native,
        Box::new(move |cc| {
            let entries = history::load();
            let scripts = scripts(&entries);
            theme::setup_fonts(&cc.egui_ctx, scripts);
            theme::install(&cc.egui_ctx);
            // Заголовок окна тёмный и при светлой теме системы.
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));
            let (ctx, inb) = (cc.egui_ctx.clone(), inbox.clone());
            std::thread::spawn(move || {
                loop {
                    match sys::wait_any(&[&show, &show_settings, &changed, &show_update]) {
                        2 => inb.changed.store(true, Ordering::Relaxed),
                        n @ (0 | 1 | 3) => {
                            if n > 0 {
                                if n == 1 { &inb.settings } else { &inb.update }.store(true, Ordering::Relaxed);
                            }
                            sys::bring_up(inb.window.load(Ordering::Relaxed), &ctx);
                        }
                        _ => return,
                    }
                    ctx.request_repaint();
                }
            });
            let mut w = Window {
                inbox,
                entries,
                scripts,
                removed: None,
                copied: None,
                expanded: HashSet::new(),
                set: Settings::load(),
                view: View::List,
                langs: vec![],
                filter: String::new(),
                job: None,
                voice: None,
                voice_have: english::model().is_some(),
                voice_error: None,
                lang_error: None,
                update: None,
                news: update::news(),
                focused: true,
                mics: vec![],
                autostart: false,
                picking: None,
                problem: None,
                error: None,
                pal: theme::GLASS,
                frames: 0,
                glass: false,
                capture: Capture::from_env(),
            };
            match start {
                Start::List => {}
                Start::Settings => w.open_settings(),
                Start::Update => w.open_update(&cc.egui_ctx),
            }
            Ok(Box::new(w))
        }),
    )
    .map_err(|e| tf!("не удалось открыть окно: {e}", "could not open the window: {e}"))
}

struct Window {
    inbox: Arc<Inbox>,
    entries: Vec<Entry>,
    /// Загруженные шрифты других письменностей.
    scripts: u32,
    /// Удалённое, которое ещё можно вернуть.
    removed: Option<(Vec<Entry>, Instant)>,
    /// Номер записи и что скопировали: текст или перевод.
    copied: Option<((i64, bool), Instant)>,
    expanded: HashSet<i64>,
    set: Settings,
    view: View,
    /// Языки, на которые уже можно переводить.
    langs: Vec<String>,
    filter: String,
    job: Option<Arc<translate::Job>>,
    /// Точная модель английской речи: скачивание, на месте ли, ошибка.
    voice: Option<Arc<translate::Job>>,
    voice_have: bool,
    voice_error: Option<String>,
    lang_error: Option<String>,
    update: Option<Updater>,
    /// Вышедшая версия, о которой ещё не просили молчать.
    news: Option<String>,
    focused: bool,
    mics: Vec<String>,
    autostart: bool,
    /// Выбирают новое сочетание (`true` — для перевода); пока сигнал жив, горячие клавиши не срабатывают.
    picking: Option<(sys::Signal, bool)>,
    problem: Option<(bool, &'static str)>,
    error: Option<String>,
    pal: Palette,
    frames: u32,
    glass: bool,
    capture: Option<Capture>,
}

enum Act {
    Copy(i64, bool),
    Delete(i64),
    Expand(i64),
}

/// Нажатое сейчас сочетание. Читаем у Windows напрямую: egui не отдаёт, например, Ctrl+Insert.
#[cfg(windows)]
fn pressed(_: &egui::Context) -> Option<Hotkey> {
    let (key, _) = settings::keys().into_iter().find(|k| sys::key_down(k.1))?;
    Some(Hotkey { ctrl: sys::key_down(0x11), shift: sys::key_down(0x10), alt: sys::key_down(0x12), cmd: false, key })
}

#[cfg(unix)]
fn pressed(ctx: &egui::Context) -> Option<Hotkey> {
    ctx.input(|i| {
        i.events.iter().find_map(|e| {
            let egui::Event::Key { key, physical_key, pressed: true, modifiers: m, .. } = e else { return None };
            // Место клавиши, а не буква: сочетание не должно зависеть от раскладки.
            let name = physical_key.unwrap_or(*key).name();
            let name = if name == "Backtick" { "~" } else { name };
            let key = settings::keys().into_iter().find(|k| k.0 == name)?.0;
            Some(Hotkey { ctrl: m.ctrl, shift: m.shift, alt: m.alt, cmd: m.mac_cmd, key })
        })
    })
}

fn scripts(v: &[Entry]) -> u32 {
    v.iter().filter_map(|e| e.tr.as_ref()).fold(0, |b, t| b | theme::scripts(&t.text))
}

fn when(id: i64) -> String {
    let Some(t) = Local.timestamp_millis_opt(id).single() else { return String::new() };
    let days = (Local::now().date_naive() - t.date_naive()).num_days();
    match days {
        0 => t.format(t!("Сегодня, %H:%M", "Today, %H:%M")).to_string(),
        1 => t.format(t!("Вчера, %H:%M", "Yesterday, %H:%M")).to_string(),
        _ => t.format(t!("%d.%m.%Y, %H:%M", "%b %-d, %Y, %H:%M")).to_string(),
    }
}

/// Ход скачивания и кнопка отмены; порядок — по раскладке строки.
fn job_bar(ui: &mut egui::Ui, j: &translate::Job, pal: &Palette) {
    let stop = |ui: &mut egui::Ui| {
        if icon_button(ui, Icon::Close, t!("Отменить", "Cancel"), !j.cancelled(), pal).clicked() {
            j.cancel();
        }
    };
    let right = ui.layout().prefer_right_to_left();
    if right {
        stop(ui);
    }
    let (bar, _) = ui.allocate_exact_size(vec2(120.0, 6.0), Sense::hover());
    ui.painter().rect_filled(bar, 3.0, pal.stroke);
    let mut full = bar;
    full.set_width(bar.width() * j.part());
    ui.painter().rect_filled(full, 3.0, pal.accent);
    ui.label(RichText::new(format!("{} %", (j.part() * 100.0) as u32)).size(13.0).color(pal.text_dim));
    if !right {
        stop(ui);
    }
}

impl Window {
    fn open_settings(&mut self) {
        self.view = View::Settings;
        self.langs = translate::installed();
        self.mics = mic::names();
        self.autostart = sys::autostart();
    }

    /// Страница обновления; сразу начинает проверку.
    fn open_update(&mut self, ctx: &egui::Context) {
        self.view = View::Update;
        if self.update.is_none() {
            self.update = Some(Updater::new(ctx));
        }
    }

    fn change(&mut self, f: impl FnOnce(&mut Vec<Entry>)) {
        match history::change(f) {
            Ok(v) => {
                self.entries = v;
                self.error = None;
            }
            Err(e) => self.error = Some(tf!("Список не сохранился: {e}", "The list was not saved: {e}")),
        }
    }

    /// `None` — удалить всё.
    fn remove(&mut self, id: Option<i64>) {
        let mut gone = vec![];
        self.change(|v| {
            let (out, keep) = std::mem::take(v).into_iter().partition(|e| id.is_none_or(|i| e.id == i));
            (gone, *v) = (out, keep);
        });
        if self.error.is_none() && !gone.is_empty() {
            self.removed = Some((gone, Instant::now()));
        }
    }

    fn undo(&mut self) {
        if let Some((back, _)) = self.removed.take() {
            self.change(|v| history::restore(v, back));
        }
    }

    fn back(&mut self) {
        self.picking = None;
        self.problem = None;
        if self.view == View::Update {
            // Начатую установку не прерываем.
            if self.update.as_ref().is_some_and(Updater::installing) {
                return;
            }
            self.update = None;
            self.news = update::news();
            self.open_settings();
            return;
        }
        self.view = if self.view == View::Langs { View::Settings } else { View::List };
    }

    fn save(&mut self) {
        match self.set.save() {
            Ok(()) => tray::reload(),
            Err(e) => self.error = Some(tf!("Настройки не сохранились: {e}", "Settings were not saved: {e}")),
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        ui.horizontal(|ui| {
            ui.set_height(44.0);
            if self.view != View::List {
                let (tip, title) = if self.view == View::Update { (t!("К настройкам  (Esc)", "Back to settings  (Esc)"), t!("Обновление", "Update")) } else if self.view == View::Langs { (t!("К настройкам  (Esc)", "Back to settings  (Esc)"), t!("Языки перевода", "Translation languages")) } else { (t!("К списку  (Esc)", "Back to the list  (Esc)"), t!("Настройки", "Settings")) };
                if icon_button(ui, Icon::Back, tip, true, &pal).clicked() {
                    self.back();
                }
                ui.label(RichText::new(title).size(18.0).color(pal.text));
                return;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(t!("Последние тексты", "Recent texts")).size(18.0).color(pal.text));
            if !self.entries.is_empty() {
                ui.label(RichText::new(self.entries.len().to_string()).size(14.0).color(pal.text_dim));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if icon_primary(ui, Icon::Mic, &tf!("Диктовать  ({})", "Dictate  ({})", self.set.hotkey.shown()), &pal).clicked() {
                    proc::talk(false);
                }
                if icon_button(ui, Icon::Settings, t!("Настройки", "Settings"), true, &pal).clicked() {
                    self.open_settings();
                }
                if icon_button(ui, Icon::Delete, t!("Удалить все тексты", "Delete all texts"), !self.entries.is_empty(), &pal).clicked() {
                    self.remove(None);
                }
            });
        });
    }

    fn empty(&self, ui: &mut egui::Ui) {
        let pal = self.pal;
        ui.add_space((ui.available_height() * 0.3).max(20.0));
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 32.0, pal.accent.gamma_multiply(0.14));
            ui::paint_icon(ui.painter(), r.center(), Icon::Mic, 26.0, pal.accent);
            ui.add_space(12.0);
            ui.label(RichText::new(tf!("{} {} и говорите", "{} {} and speak", if self.set.hold { t!("Держите", "Hold") } else { t!("Нажмите", "Press") }, self.set.hotkey.shown())).size(17.0).color(pal.text));
            ui.add_space(2.0);
            let stop = if self.set.hold { t!("Отпустите, чтобы закончить запись,", "Release to stop,") } else { t!("Второе нажатие закончит запись,", "Press again to stop,") };
            let end = match (self.set.paste, self.set.copy) {
                (true, _) if sys::can_paste() => t!("текст сразу вставится у курсора", "and the text is pasted at the cursor"),
                (_, true) => t!("текст сразу попадёт в буфер обмена", "and the text goes straight to the clipboard"),
                _ => t!("текст появится здесь", "and the text appears here"),
            };
            ui.label(RichText::new(format!("{stop}\n{end}")).size(14.0).color(pal.text_dim));
            if translate::ready(&self.set.lang, &self.set.target).is_ok() {
                ui.add_space(10.0);
                let tr = tf!("С переводом: {}  ·  {}", "With translation: {}  ·  {}", self.set.hotkey_tr.shown(), translate::name_inside(&self.set.target));
                ui.label(RichText::new(tr).size(14.0).color(pal.text_dim));
            }
        });
    }

    fn card(&self, ui: &mut egui::Ui, e: &Entry, acts: &mut Vec<Act>) {
        let pal = self.pal;
        egui::Frame::none().fill(pal.surface).stroke(Stroke::new(1.0_f32, pal.stroke)).rounding(16.0).inner_margin(Margin { left: 16.0, right: 6.0, top: 4.0, bottom: 12.0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_height(36.0);
                let info = format!("{}   ·   {}   ·   {}", when(e.id), ui::clock(e.secs), ui::count(speech::word_count(&e.text), ["слово", "слова", "слов"], ["word", "words"]));
                ui.label(RichText::new(info).size(12.5).color(pal.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if icon_button(ui, Icon::Delete, t!("Удалить", "Delete"), true, &pal).clicked() {
                        acts.push(Act::Delete(e.id));
                    }
                    self.copy_button(ui, e.id, false, if e.tr.is_some() { t!("Скопировать без перевода", "Copy the original") } else { t!("Скопировать", "Copy") }, acts);
                });
            });
            self.body(ui, e.id, &e.text, if e.tr.is_some() { pal.text_dim } else { pal.text }, acts);
            if let Some(t) = &e.tr {
                ui.add_space(8.0);
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, pal.stroke);
                ui.horizontal(|ui| {
                    ui.set_height(34.0);
                    ui.label(RichText::new(translate::name(&t.lang)).size(12.5).color(pal.accent));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(36.0);
                        self.copy_button(ui, e.id, true, t!("Скопировать перевод", "Copy the translation"), acts);
                    });
                });
                self.body(ui, e.id, &t.text, pal.text, acts);
            }
        });
    }

    fn copy_button(&self, ui: &mut egui::Ui, id: i64, tr: bool, tip: &str, acts: &mut Vec<Act>) {
        let fresh = self.copied.is_some_and(|(what, _)| what == (id, tr));
        let (icon, tip) = if fresh { (Icon::Done, t!("Скопировано", "Copied")) } else { (Icon::Copy, tip) };
        if icon_button(ui, icon, tip, true, &self.pal).clicked() {
            acts.push(Act::Copy(id, tr));
        }
    }

    /// Текст карточки: длинный свёрнут до четырёх строк и раскрывается щелчком.
    fn body(&self, ui: &mut egui::Ui, id: i64, text: &str, color: Color32, acts: &mut Vec<Act>) {
        let open = self.expanded.contains(&id);
        let mut job = egui::text::LayoutJob::simple(text.into(), egui::FontId::proportional(14.5), color, ui.available_width() - 8.0);
        if !open {
            job.wrap.max_rows = 4;
        }
        let g = ui.fonts(|f| f.layout_job(job));
        let long = g.elided || open;
        let (r, resp) = ui.allocate_exact_size(g.size(), if long { Sense::click() } else { Sense::hover() });
        ui.painter().galley(r.min, g, color);
        if long && resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if open { t!("Свернуть", "Collapse") } else { t!("Показать весь текст", "Show the whole text") }).clicked() {
            acts.push(Act::Expand(id));
        }
    }

    fn undo_bar(&mut self, ctx: &egui::Context) {
        let Some((gone, at)) = &self.removed else { return };
        let left = UNDO - at.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.removed = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        let pal = self.pal;
        let text = if gone.len() == 1 { t!("Текст удалён", "Text deleted").to_string() } else { tf!("Удалено: {}", "Deleted: {}", ui::count(gone.len(), ["текст", "текста", "текстов"], ["text", "texts"])) };
        let mut undo = false;
        egui::Area::new("undo".into()).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::none()
                .fill(pal.panel)
                .stroke(Stroke::new(1.0_f32, pal.stroke))
                .rounding(22.0)
                .shadow(egui::epaint::Shadow { offset: vec2(0.0, 8.0), blur: 28.0, spread: 0.0, color: pal.shadow })
                .inner_margin(Margin { left: 16.0, right: 6.0, top: 4.0, bottom: 4.0 })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_height(36.0);
                        ui.label(RichText::new(text).size(14.0).color(pal.text));
                        undo = icon_button(ui, Icon::Undo, t!("Вернуть  (Ctrl+Z)", "Undo  (Ctrl+Z)"), true, &pal).clicked();
                    });
                });
        });
        if undo {
            self.undo();
        }
    }

    /// Ждём нажатия нового сочетания. 
    fn pick(&mut self, ctx: &egui::Context) {
        let Some(tr) = self.picking.as_ref().map(|p| p.1) else { return };
        ctx.request_repaint_after(Duration::from_millis(16));
        if !ctx.input(|i| i.focused) {
            self.picking = None;
            return;
        }
        let Some(h) = pressed(ctx) else { return };
        let other = if tr { &self.set.hotkey } else { &self.set.hotkey_tr };
        let problem = if h == *other { Some(t!("Это сочетание уже занято другой диктовкой", "This shortcut is already used by the other dictation")) } else { h.problem() };
        self.problem = problem.map(|p| (tr, p));
        if problem.is_none() {
            *(if tr { &mut self.set.hotkey_tr } else { &mut self.set.hotkey }) = h;
            self.picking = None;
            self.save();
        }
    }

    fn hotkey(&mut self, ui: &mut egui::Ui, tr: bool) {
        let pal = self.pal;
        let set = |s: &Settings| if tr { s.hotkey_tr.clone() } else { s.hotkey.clone() };
        let (now, other, def) = (set(&self.set), if tr { &self.set.hotkey } else { &self.set.hotkey_tr }.clone(), set(&Settings::default()));
        ui.horizontal(|ui| {
            let wait = self.picking.as_ref().is_some_and(|p| p.1 == tr);
            let text = if wait { t!("Нажмите новое сочетание…", "Press a new shortcut…").to_string() } else { now.shown() };
            let b = egui::Button::new(RichText::new(text).size(15.0).color(if wait { pal.accent } else { pal.text }))
                .fill(pal.surface)
                .stroke(Stroke::new(1.0_f32, if wait { pal.accent } else { pal.stroke }))
                .rounding(12.0)
                .min_size(vec2(220.0, 40.0));
            if ui.add(b).on_hover_text(t!("Щёлкните, чтобы сменить", "Click to change")).clicked() {
                self.problem = None;
                self.picking = None;
                if !wait {
                    self.picking = sys::Signal::new(proc::PICKING).map(|s| (s.0, tr));
                }
            }
            if now != def && other != def && !wait && icon_button(ui, Icon::Undo, &tf!("Вернуть {}", "Reset to {}", def.shown()), true, &pal).clicked() {
                *(if tr { &mut self.set.hotkey_tr } else { &mut self.set.hotkey }) = def;
            }
        });
        if let Some((_, p)) = self.problem.filter(|p| p.0 == tr) {
            ui.label(RichText::new(p).size(13.0).color(AMBER));
        }
    }

    /// Скачивание закончилось — обновить список и сразу выбрать новый язык.
    fn check_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let Some(end) = job.take_end() else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        let (code, cancelled) = (job.code.clone(), job.cancelled());
        self.job = None;
        self.langs = translate::installed();
        match end {
            Ok(()) if !cancelled && self.langs.contains(&code) => {
                self.set.target = code;
                self.save();
            }
            Ok(()) => {}
            Err(e) => self.lang_error = Some(e),
        }
    }

    /// Под выбором языка речи: точная модель английского.
    fn english(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let dim = |t: &str| RichText::new(t).size(13.0).color(pal.text_dim);
        if let Some(end) = self.voice.as_ref().and_then(|j| j.take_end()) {
            self.voice = None;
            self.voice_have = english::model().is_some();
            self.voice_error = end.err();
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.set_height(34.0);
            if let Some(j) = &self.voice {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                ui.label(dim(t!("Скачивается точная модель", "Downloading the accurate model")));
                job_bar(ui, j, &pal);
            } else if self.voice_have {
                ui.label(dim(t!("Точная модель английского установлена", "The accurate English model is installed")));
                if icon_button(ui, Icon::Delete, t!("Удалить с компьютера", "Delete from this computer"), true, &pal).clicked() {
                    self.voice_error = english::remove().err();
                    self.voice_have = english::model().is_some();
                }
            } else {
                if chip(ui, t!("Скачать точную модель", "Download the accurate model"), false, &pal) {
                    self.voice_error = None;
                    let ctx = ui.ctx().clone();
                    self.voice = Some(english::download(move || ctx.request_repaint()));
                }
                ui.label(dim(&tf!("{} МБ, меньше ошибок", "{} MB, fewer mistakes", (english::SIZE + 500_000) / 1_000_000)));
            }
        });
        if let Some(e) = &self.voice_error {
            ui.label(RichText::new(tf!("Точная модель: {e}", "Accurate model: {e}")).size(13.0).color(AMBER));
        }
    }

    fn languages(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let dim = |t: &str| RichText::new(t).size(13.0).color(pal.text_dim);
        ui.add_space(4.0);
        egui::Frame::none().fill(pal.surface).stroke(Stroke::new(1.0_f32, pal.stroke)).rounding(16.0).inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t!("Как добавить язык", "How to add a language")).size(14.0).color(pal.text));
            ui.add_space(2.0);
            ui.label(dim(t!("1.  Найдите язык и нажмите кнопку загрузки. Интернет нужен только на это время.", "1.  Find a language and click the download button. You only need the internet for this step.")));
            ui.label(dim(t!("2.  После загрузки язык сам станет языком перевода. Сменить его можно щелчком по названию.", "2.  Once downloaded, it becomes the translation language. Click another name to switch.")));
            ui.label(dim(&tf!("3.  Нажмите {}, скажите фразу и нажмите ещё раз: перевод окажется в буфере обмена.", "3.  Press {}, say something and press it again: the translation is in the clipboard.", self.set.hotkey_tr.shown())));
            ui.add_space(6.0);
            ui.label(dim(t!("Нет интернета? Скопируйте папку языка, например en-de, с другого компьютера с Диктовкой в папку языков и вернитесь в это окно.", "No internet? Copy a language folder, such as en-de, from another computer with Diktovka into the languages folder, then return to this window.")));
            ui.add_space(4.0);
            if ui.add(egui::Button::new(RichText::new(t!("Открыть папку языков", "Open the languages folder")).size(13.0).color(pal.text)).rounding(10.0)).clicked() {
                let opened = translate::dir().and_then(|d| std::fs::create_dir_all(&d).and_then(|_| sys::open_dir(&d)).map_err(|e| e.to_string()));
                if let Err(e) = opened {
                    self.lang_error = Some(tf!("Папка не открылась: {e}", "The folder did not open: {e}"));
                }
            }
        });
        if let Some(e) = &self.lang_error {
            ui.add_space(8.0);
            ui.label(RichText::new(e).size(13.0).color(AMBER));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 34.0), Sense::hover());
            ui::paint_icon(ui.painter(), r.center(), Icon::Search, 14.0, pal.text_dim);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(t!("Найти язык", "Find a language")).margin(Margin::symmetric(10.0, 8.0)).desired_width(240.0));
        });
        ui.add_space(6.0);

        // Скачанные сверху, в том числе добавленные вручную, которых нет в каталоге.
        let speech = self.set.lang.clone();
        let mut rows: Vec<(String, u64, bool)> = self.langs.iter().map(|c| (c.clone(), 0, true)).collect();
        rows.extend(CATALOG.iter().filter(|l| !self.langs.iter().any(|c| c == l.0)).map(|l| (l.0.to_string(), l.3, false)));
        rows[self.langs.len()..].sort_by(|a, b| translate::name(&a.0).cmp(translate::name(&b.0)));
        let want = self.filter.trim().to_lowercase();
        rows.retain(|(c, ..)| *c != speech && (translate::name(c).to_lowercase().contains(&want) || *c == want));
        if rows.is_empty() {
            ui.label(dim(t!("Такого языка в списке нет", "No such language in the list")));
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        for (code, size, have) in rows {
            let on = have && self.set.target == code;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), if have { Sense::click() } else { Sense::hover() });
            let hover = ui.rect_contains_pointer(rect);
            if on || (hover && have) {
                ui.painter().rect_filled(rect, 10.0, if on { pal.accent.gamma_multiply(0.16) } else { pal.hover });
            }
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(10.0, 3.0))).layout(Layout::right_to_left(Align::Center)));
            row.push_id(&code, |ui| {
                let job = self.job.clone().filter(|j| j.code == code);
                if let Some(j) = job {
                    job_bar(ui, &j, &pal);
                } else if have {
                    if code != translate::EN {
                        if icon_button(ui, Icon::Delete, t!("Удалить с компьютера", "Delete from this computer"), true, &pal).clicked() {
                            match translate::remove(&code) {
                                Ok(()) => self.lang_error = None,
                                Err(e) => self.lang_error = Some(tf!("Язык не удалился: {e}", "The language was not deleted: {e}")),
                            }
                            self.langs = translate::installed();
                            if on {
                                self.set.target = translate::EN.into();
                            }
                        }
                    } else {
                        ui.label(dim(t!("встроен", "built in")));
                    }
                    if on {
                        ui.label(RichText::new(t!("язык перевода", "translation language")).size(13.0).color(pal.accent));
                    }
                } else {
                    if icon_button(ui, Icon::Download, t!("Скачать", "Download"), self.job.is_none(), &pal).clicked() {
                        self.lang_error = None;
                        let ctx = ui.ctx().clone();
                        self.job = Some(translate::download(&code, move || ctx.request_repaint()));
                    }
                    ui.label(dim(&tf!("{} МБ", "{} MB", (size + 500_000) / 1_000_000)));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(translate::name(&code)).size(14.5).color(pal.text));
                });
            });
            if resp.clicked() {
                self.set.target = code;
            }
        }
        ui.add_space(14.0);
        ui.label(dim(t!("Модели перевода сделаны Mozilla для Firefox. С русского на другие языки текст идёт через английский, поэтому перевод на английский точнее остальных.", "The translation models were made by Mozilla for Firefox. Russian reaches other languages through English, so translation into English is the most accurate.")));
    }

    /// Над списком и настройками: вышла новая версия.
    fn news_bar(&mut self, ui: &mut egui::Ui) {
        let Some(v) = self.news.clone() else { return };
        let pal = self.pal;
        egui::Frame::none().fill(pal.accent.gamma_multiply(0.14)).rounding(16.0).inner_margin(Margin { left: 16.0, right: 6.0, top: 4.0, bottom: 4.0 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(36.0);
                ui.label(RichText::new(tf!("Вышла версия {v}", "Version {v} is out")).size(14.0).color(pal.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, t!("Напомнить завтра", "Remind me tomorrow"), true, &pal).clicked() {
                        update::later();
                        self.news = None;
                    }
                    if chip(ui, t!("Обновить", "Update"), true, &pal) {
                        self.open_update(&ui.ctx().clone());
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    fn update_page(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let Some((state, can)) = self.update.as_ref().map(|u| (u.state(), u.can)) else { return };
        let title = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(8.0);
            ui.label(RichText::new(t).size(17.0).color(pal.text));
            ui.add_space(4.0);
        };
        let dim = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).size(13.5).color(pal.text_dim));
        let page = |ui: &mut egui::Ui, on: bool, text: &str, error: &mut Option<String>| {
            if chip(ui, text, on, &pal) {
                *error = sys::open_dir(update::PAGE.as_ref()).err().map(|e| e.to_string());
            }
        };
        match state {
            State::Checking => {
                title(ui, t!("Проверяю обновления", "Checking for updates"));
                ui.spinner();
            }
            State::Latest => {
                title(ui, t!("У вас последняя версия", "You have the latest version"));
                dim(ui, &tf!("Диктовка {}", "Diktovka {}", update::NOW));
            }
            State::Offer(r) => {
                title(ui, &tf!("Вышла Диктовка {}", "Diktovka {} is out", r.version));
                let how = if can { t!("Программа закроется и сама откроется снова. Настройки, тексты и языки сохранятся.", "The app will close and open again by itself. Settings, texts and languages are kept.") } else { t!("Эту копию можно обновить только вручную.", "This copy can only be updated manually.") };
                dim(ui, &format!("{} {how}", tf!("У вас {}.", "You have {}.", update::NOW)));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if can {
                        if chip(ui, t!("Обновить", "Update"), true, &pal) && let Some(u) = &mut self.update {
                            u.install(ui.ctx(), r.clone());
                        }
                    } else {
                        page(ui, true, t!("Открыть страницу", "Open the page"), &mut self.error);
                    }
                    if chip(ui, t!("Напомнить завтра", "Remind me tomorrow"), false, &pal) {
                        update::later();
                        self.back();
                    }
                    if chip(ui, t!("Пропустить версию", "Skip this version"), false, &pal) {
                        update::skip(&r.version);
                        self.back();
                    }
                });
                ui.add_space(10.0);
                egui::Frame::none().fill(pal.surface).stroke(Stroke::new(1.0_f32, pal.stroke)).rounding(16.0).inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (head, t) in update::plain(&r.notes) {
                        ui.label(RichText::new(t).size(if head { 14.5 } else { 13.5 }).color(if head { pal.accent } else { pal.text }));
                    }
                });
            }
            State::Loading(p) => {
                title(ui, if p < 1.0 { t!("Скачиваю обновление", "Downloading the update") } else { t!("Устанавливаю", "Installing") });
                ui.add(egui::ProgressBar::new(p).show_percentage());
                ui.add_space(10.0);
                if p < 1.0 && chip(ui, t!("Отменить", "Cancel"), false, &pal) {
                    self.back();
                }
            }
            State::Restart => title(ui, t!("Перезапускаю Диктовку", "Restarting Diktovka")),
            State::Failed(e) => {
                title(ui, t!("Не получилось обновить", "The update failed"));
                dim(ui, &e);
                ui.add_space(10.0);
                page(ui, true, t!("Скачать вручную", "Download manually"), &mut self.error);
            }
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let title = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(18.0);
            ui.label(RichText::new(t).size(14.0).color(pal.text_dim));
            ui.add_space(4.0);
        };
        title(ui, t!("Горячая клавиша", "Shortcut"));
        self.hotkey(ui, false);
        ui.add_space(8.0);
        ui::switch(ui, &mut self.set.hold, t!("Записывать, пока клавиша нажата", "Record while the key is held down"), &pal);
        if self.set.hold {
            ui.label(RichText::new(t!("Отпустите, чтобы закончить. Короткое нажатие работает как обычно: запись идёт до следующего.", "Release to stop. A quick press works as usual: recording goes on until the next press.")).size(13.0).color(pal.text_dim));
        }

        title(ui, t!("Микрофон", "Microphone"));
        let shown = if self.set.mic.is_empty() { sys::mic_default().to_string() } else { self.set.mic.clone() };
        egui::ComboBox::from_id_salt("mic").selected_text(shown).width(320.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.set.mic, String::new(), sys::mic_default());
            for n in &self.mics {
                ui.selectable_value(&mut self.set.mic, n.clone(), n);
            }
        });
        if !self.set.mic.is_empty() && !self.mics.contains(&self.set.mic) {
            ui.label(RichText::new(sys::mic_fallback()).size(13.0).color(pal.text_dim));
        }

        title(ui, t!("Язык речи", "Speech language"));
        ui.horizontal(|ui| {
            for (code, name) in LANGS {
                if chip(ui, name, self.set.lang == code, &pal) {
                    self.set.lang = code.into();
                }
            }
        });
        if self.set.lang == translate::EN || self.voice.is_some() {
            self.english(ui);
        }

        title(ui, t!("Диктовка с переводом", "Dictation with translation"));
        self.hotkey(ui, true);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let ok = translate::ready(&self.set.lang, &self.set.target).is_ok();
            let shown = if ok { translate::name(&self.set.target) } else { t!("Выберите язык", "Choose a language") };
            egui::ComboBox::from_id_salt("target").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                for c in self.langs.iter().filter(|c| **c != self.set.lang) {
                    ui.selectable_value(&mut self.set.target, c.clone(), translate::name(c));
                }
            });
            if chip(ui, t!("Другие языки…", "Other languages…"), false, &pal) {
                self.view = View::Langs;
                self.lang_error = None;
            }
        });

        title(ui, "Язык интерфейса  ·  Interface language");
        ui.horizontal(|ui| {
            for (code, name) in LANGS {
                if chip(ui, name, i18n::resolve(&self.set.ui) == code, &pal) {
                    self.set.ui = code.into();
                    self.problem = None;
                    i18n::set(code);
                    ui.ctx().send_viewport_cmd(ViewportCommand::Title(t!("Диктовка", "Diktovka").into()));
                }
            }
        });

        title(ui, t!("Сколько последних текстов хранить", "How many recent texts to keep"));
        ui.horizontal(|ui| {
            for n in LIMITS {
                if chip(ui, &n.to_string(), self.set.limit == n, &pal) {
                    self.set.limit = n;
                }
            }
        });
        if self.entries.len() > self.set.limit {
            ui.label(RichText::new(tf!("Сейчас в списке {}. Лишние старые удалятся при следующей диктовке", "The list now has {}. The oldest extra texts will be deleted after your next dictation", self.entries.len())).size(13.0).color(pal.text_dim));
        }

        ui.add_space(22.0);
        if ui::switch(ui, &mut self.set.copy, t!("Сразу копировать текст в буфер обмена", "Copy the text to the clipboard right away"), &pal) && !self.set.copy {
            self.set.paste = false;
        }
        ui.add_space(8.0);
        if sys::can_paste() {
            if ui::switch(ui, &mut self.set.paste, t!("Сразу вставлять текст туда, где стоит курсор", "Paste the text at the cursor right away"), &pal) && self.set.paste {
                self.set.copy = true;
                sys::ask_paste();
            }
            if let Some(p) = sys::paste_problem().filter(|_| self.set.paste) {
                ui.label(RichText::new(p).size(13.0).color(AMBER));
            }
        } else {
            ui.label(RichText::new(t!("Вставлять текст в другие окна в Wayland пока нельзя: нажмите Ctrl+V сами.", "Pasting into other windows is not available on Wayland yet: press Ctrl+V yourself.")).size(13.0).color(pal.text_dim));
        }
        ui.add_space(8.0);
        ui::switch(ui, &mut self.set.live, t!("Показывать текст во время речи", "Show the text while you speak"), &pal);
        ui.add_space(8.0);
        let mut on = self.autostart;
        if ui::switch(ui, &mut on, sys::autostart_label(), &pal) {
            match sys::set_autostart(on) {
                Ok(()) => self.autostart = on,
                Err(e) => self.error = Some(tf!("Автозапуск не изменился: {e}", "Autostart was not changed: {e}")),
            }
        }
        ui.add_space(8.0);
        ui::switch(ui, &mut self.set.updates, t!("Раз в день проверять обновления", "Check for updates once a day"), &pal);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let text = self.news.as_ref().map_or(t!("Проверить обновления", "Check for updates").to_string(), |v| tf!("Обновить до {v}", "Update to {v}"));
            if chip(ui, &text, self.news.is_some(), &pal) {
                self.open_update(&ui.ctx().clone());
            }
            ui.label(RichText::new(tf!("у вас {}", "you have {}", update::NOW)).size(13.0).color(pal.text_dim));
        });
        ui.add_space(22.0);
        ui.label(RichText::new(t!("Речь распознаётся на этом компьютере и никуда не отправляется.\nЗвук не сохраняется, хранятся только тексты. Интернет нужен, чтобы проверять обновления и скачивать языки перевода и точную модель английского.", "Speech is recognised on this computer and never sent anywhere.\nAudio is not stored, only the texts are. The internet is needed to check for updates and download translation languages and the accurate English model.")).size(13.0).color(pal.text_dim));
    }
}

impl eframe::App for Window {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(c) = &mut self.capture {
            c.input(raw);
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(h) = sys::handle(frame) {
            self.inbox.window.store(h, Ordering::Relaxed);
            if self.frames < 3 {
                self.frames += 1;
                self.glass = sys::glass(h);
                ctx.request_repaint();
            }
        }
        if let Some(c) = &mut self.capture {
            c.tick(ctx);
        }
        if self.inbox.changed.swap(false, Ordering::Relaxed) {
            self.entries = history::load();
        }
        let need = self.scripts | scripts(&self.entries);
        if need != self.scripts {
            self.scripts = need;
            theme::setup_fonts(ctx, need);
        }
        self.check_job(ctx);
        // Папку языка могли скопировать, пока окно было в стороне.
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused && self.view != View::List && self.job.is_none() {
            self.langs = translate::installed();
        }
        self.focused = focused;
        if self.inbox.settings.swap(false, Ordering::Relaxed) {
            self.open_settings();
        }
        if self.inbox.update.swap(false, Ordering::Relaxed) {
            self.open_update(ctx);
        }
        if self.update.as_ref().is_some_and(|u| matches!(u.state(), State::Restart)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some((_, at)) = self.copied {
            if at.elapsed().as_secs_f32() > 1.5 {
                self.copied = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        self.pick(ctx);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.memory(|m| m.any_popup_open()) {
            if self.picking.take().is_some() {
                self.problem = None;
            } else if self.view != View::List {
                self.back();
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            self.undo();
        }

        let pal = self.pal;
        let fr = egui::Frame::none().fill(if self.glass { pal.canvas } else { pal.canvas.to_opaque() }).inner_margin(Margin { left: 14.0, right: 14.0, top: 8.0, bottom: 0.0 });
        egui::CentralPanel::default().frame(fr).show(ctx, |ui| {
            self.header(ui);
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).size(13.0).color(Color32::from_rgb(239, 68, 68)));
            }
            ui.add_space(4.0);
            if matches!(self.view, View::List | View::Settings) {
                self.news_bar(ui);
            }
            let mut acts = vec![];
            egui::ScrollArea::vertical().auto_shrink(false).id_salt(self.view).show(ui, |ui| {
                if self.view != View::List {
                    let before = self.set.clone();
                    egui::Frame::none().inner_margin(Margin::symmetric(8.0, 0.0)).show(ui, |ui| match self.view {
                        View::Langs => self.languages(ui),
                        View::Update => self.update_page(ui),
                        _ => self.settings(ui),
                    });
                    if self.set != before {
                        self.save();
                    }
                } else if self.entries.is_empty() {
                    self.empty(ui);
                } else {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    for e in &self.entries {
                        ui.push_id(e.id, |ui| self.card(ui, e, &mut acts));
                    }
                }
                ui.add_space(70.0);
            });
            for a in acts {
                match a {
                    Act::Delete(id) => self.remove(Some(id)),
                    Act::Expand(id) => {
                        if !self.expanded.remove(&id) {
                            self.expanded.insert(id);
                        }
                    }
                    Act::Copy(id, tr) => {
                        if let Some(e) = self.entries.iter().find(|e| e.id == id) {
                            match sys::set_clipboard(e.tr.as_ref().filter(|_| tr).map_or(&e.text, |t| &t.text)) {
                                Ok(()) => self.copied = Some(((id, tr), Instant::now())),
                                Err(e) => self.error = Some(e),
                            }
                        }
                    }
                }
            }
        });
        self.undo_bar(ctx);
    }
}
