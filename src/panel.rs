//! Значок записи (`diktovka --record`) в правом нижнем углу: круг с микрофоном,
//! который заполняется красным вслед за голосом. Итог уходит в буфер обмена.
//! Микрофон включается раньше, чем появляется окно, чтобы не терять первые слова.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Mesh, Pos2, Rect, Shape, Stroke, ViewportCommand, pos2, vec2};

use crate::capture::Capture;
use crate::mic::{self, Sound};
use crate::resample::Resampler;
use crate::settings::Settings;
use crate::theme::{self, Palette};
use crate::ui::{self, Icon};
use crate::history::Translation;
use crate::{history, proc, speech, sys, translate};

/// Окно значка: круг и поля под тень и кнопку отмены.
const BOX: f32 = 108.0;
const R: f32 = 34.0;
/// Место слева под текст: сообщение об ошибке или живой текст, если он включён.
const TEXT_W: f32 = 380.0;
/// Забытая запись сама остановится через час.
const MAX_SECS: f32 = 3600.0;
/// Сколько ещё слушать после команды «стоп»: последнее слово часто договаривают вместе с нажатием.
const TAIL: Duration = Duration::from_millis(250);
const RED: Color32 = Color32::from_rgb(240, 62, 62);

#[derive(Clone, PartialEq)]
enum Phase {
    Talk,
    Work,
    Done(String),
    Fail(String),
}

struct Shared {
    phase: Phase,
    since: Instant,
    text: String,
    /// Громкость последнего кусочка звука, 0…1.
    level: f32,
}

impl Shared {
    fn set(&mut self, p: Phase) {
        self.phase = p;
        self.since = Instant::now();
    }
}

type State = Arc<Mutex<Shared>>;

/// `translate` — перевести на язык из настроек.
pub fn run(translate: bool) -> Result<(), String> {
    let Some((stop, running)) = sys::Signal::new(proc::STOP) else { return Err(t!("не удалось начать запись", "could not start recording").into()) };
    if running {
        // Клавишу нажали дважды подряд: первая запись ещё только открывается — заканчиваем её.
        sys::signal(proc::STOP);
        return Ok(());
    }
    let place = sys::active_monitor();
    let set = Settings::load();
    let target = translate.then(|| set.target.clone());
    let ready = target.as_ref().map_or(Ok(()), |t| translate::ready(&set.lang, t));
    let state: State = Arc::new(Mutex::new(Shared { phase: Phase::Talk, since: Instant::now(), text: String::new(), level: 0.0 }));
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = channel();

    let mut stream = None;
    let started = match (ready, std::env::var_os("DIKTOVKA_WAV")) {
        (Err(e), _) => Err(e),
        (_, Some(p)) => mic::wav(p.as_ref()).map(|(pcm, rate)| {
            std::thread::spawn(move || {
                for part in pcm.chunks(rate as usize / 50) {
                    if tx.send(Sound::Part(part.to_vec())).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::thread::sleep(Duration::from_secs(600));
            });
            rate
        }),
        (_, None) => mic::open(&set.mic, tx).map(|(s, rate)| {
            stream = Some(s);
            rate
        }),
    };
    let finish = Arc::new(AtomicBool::new(false));
    let worker = match started {
        Ok(rate) => {
            let (st, c, f, s, to) = (state.clone(), cancel.clone(), finish.clone(), set.clone(), target.clone());
            Some(std::thread::spawn(move || {
                let end = work(&st, rx, rate, &s, to, &c, &f).unwrap_or_else(Phase::Fail);
                st.lock().unwrap().set(end);
            }))
        }
        Err(e) => {
            state.lock().unwrap().set(Phase::Fail(e));
            None
        }
    };

    let vp = egui::ViewportBuilder::default()
        .with_title(t!("Диктовка — запись", "Diktovka — recording"))
        .with_icon(Arc::new(theme::app_icon()))
        .with_inner_size([BOX, BOX])
        .with_transparent(true)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_active(false);
    // Без vsync: драйвер в ожидании кадра занимает целое ядро. Частоту задаёт request_repaint_after.
    let mut native = eframe::NativeOptions { viewport: vp, vsync: false, ..Default::default() };
    sys::panel_options(&mut native);
    let (st, can, fin) = (state, cancel.clone(), finish.clone());
    let res = eframe::run_native(
        "Diktovka record",
        native,
        Box::new(move |cc| {
            theme::setup_fonts(&cc.egui_ctx, 0);
            theme::install(&cc.egui_ctx);
            Ok(Box::new(Panel {
                state: st,
                stop: Some(stop),
                finish: fin,
                cancel: can,
                stream,
                place,
                show_text: set.live,
                badge: target.map(|t| t.split('-').next().unwrap_or_default().to_uppercase()),
                fill: 0.0,
                hover: false,
                pal: theme::GLASS,
                frames: 0,
                capture: Capture::from_env(),
            }))
        }),
    );
    // Окно могли закрыть раньше, чем текст готов: заканчиваем запись и дожидаемся текста.
    finish.store(true, Ordering::Relaxed);
    if !cancel.load(Ordering::Relaxed) {
        if let Some(w) = worker {
            let _ = w.join();
        }
    }
    res.map_err(|e| tf!("не удалось открыть окно: {e}", "could not open the window: {e}"))
}

fn work(st: &State, rx: Receiver<Sound>, rate: u32, set: &Settings, target: Option<String>, cancel: &AtomicBool, finish: &AtomicBool) -> Result<Phase, String> {
    let models = speech::load(&set.lang)?;
    let mut live = speech::Live::new(&models, &set.lang)?;
    let mut rs = Resampler::new(rate);
    let mut pcm: Vec<f32> = Vec::new();
    let mut lost = false;
    let mut end: Option<Instant> = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Phase::Talk);
        }
        if finish.load(Ordering::Relaxed) && end.is_none() {
            end = Some(Instant::now() + TAIL);
        }
        if lost || end.is_some_and(|t| Instant::now() >= t) || pcm.len() as f32 / 16_000.0 >= MAX_SECS {
            break;
        }
        let mut part = Vec::new();
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Sound::Part(p)) => part = p,
            Ok(Sound::Lost) | Err(RecvTimeoutError::Disconnected) => lost = true,
            Err(RecvTimeoutError::Timeout) => {}
        }
        while let Ok(s) = rx.try_recv() {
            match s {
                Sound::Part(p) => part.extend(p),
                Sound::Lost => lost = true,
            }
        }
        if part.is_empty() {
            continue;
        }
        let x = rs.push(&part);
        if end.is_none() {
            live.push(&x);
        }
        let level = (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt();
        pcm.extend(x);
        let mut s = st.lock().unwrap();
        // Громкость воспринимается логарифмически: −52 дБ — тишина, −14 дБ — громкая речь.
        s.level = ((20.0 * level.max(1e-5).log10() + 52.0) / 38.0).clamp(0.0, 1.0);
        s.text = live.text();
    }
    st.lock().unwrap().set(Phase::Work);
    pcm.extend(rs.finish());
    let secs = pcm.len() as f32 / 16_000.0;
    let text = speech::finish(&models, &set.lang, &mut live, &pcm)?;
    if text.is_empty() {
        let peak = pcm.iter().fold(0f32, |a, v| a.max(v.abs()));
        return Err(match (lost, peak < 0.01) {
            (true, _) => t!("Микрофон отключился", "The microphone was disconnected"),
            (_, true) => t!("Микрофон молчит. Проверьте, какой выбран в настройках", "The microphone is silent. Check which one is selected in Settings"),
            _ => t!("Речь не услышана", "No speech was heard"),
        }
        .into());
    }
    // Сначала список: что бы ни случилось дальше, текст не пропадёт.
    let saved = history::add(&text, secs, set.limit);
    let mut out = text;
    let mut trouble = None;
    if let Some(lang) = target {
        match translate::translate(&out, &set.lang, &lang) {
            Ok(t) => {
                if let Ok(id) = saved {
                    let _ = history::set_translation(id, Translation { lang, text: t.clone() });
                }
                out = t;
            }
            Err(e) => trouble = Some(e),
        }
    }
    let copied = if set.copy { sys::set_clipboard(&out) } else { Ok(()) };
    st.lock().unwrap().text = out;
    if let (Some(e), Ok(())) = (trouble, &copied) {
        return Err(if set.copy {
            tf!("Скопирован текст без перевода: {e}", "Copied without translation: {e}")
        } else {
            tf!("Текст сохранён без перевода: {e}", "Saved without translation: {e}")
        });
    }
    let pasted = if set.paste && copied.is_ok() { sys::paste() } else { Ok(()) };
    match (saved, copied.and(pasted)) {
        (_, Err(e)) => Err(e),
        (Err(e), _) if !set.copy => Err(tf!("Текст не сохранился: {e}", "The text was not saved: {e}")),
        _ if set.copy => Ok(Phase::Done(t!("Скопировано", "Copied").into())),
        _ => Ok(Phase::Done(t!("Сохранено в список", "Saved to the list").into())),
    }
}

struct Panel {
    state: State,
    stop: Option<sys::Signal>,
    finish: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    stream: Option<cpal::Stream>,
    place: sys::Place,
    show_text: bool,
    /// Код языка перевода рядом со значком.
    badge: Option<String>,
    /// Уровень заливки, плавно идёт за громкостью.
    fill: f32,
    hover: bool,
    pal: Palette,
    frames: u32,
    capture: Option<Capture>,
}

impl eframe::App for Panel {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(c) = &mut self.capture {
            c.input(raw);
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(c) = &mut self.capture {
            c.tick(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(33));
        if self.stop.as_ref().is_some_and(|s| s.take()) {
            self.finish.store(true, Ordering::Relaxed);
        }
        let (phase, since, text, level) = {
            let s = self.state.lock().unwrap();
            (s.phase.clone(), s.since.elapsed().as_secs_f32(), s.text.clone(), s.level)
        };
        if phase != Phase::Talk {
            // Микрофон больше не нужен, а следующее нажатие клавиши начнёт новую запись.
            self.stream = None;
            self.stop = None;
        }
        let keep = match phase {
            Phase::Talk | Phase::Work => f32::INFINITY,
            Phase::Done(_) => 1.3,
            Phase::Fail(_) => 5.0,
        };
        let replaced = self.stop.is_none() && phase != Phase::Work && sys::exists(proc::STOP);
        if self.capture.is_none() && (since > keep || replaced) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        let bubble = match &phase {
            Phase::Fail(m) => Some(m.clone()),
            _ if self.show_text && !text.is_empty() => Some(text),
            _ => None,
        };
        let size = (if bubble.is_some() { BOX + TEXT_W } else { BOX }, BOX);
        // winit меняет стиль окна при показе, поэтому в первые кадры ставим его заново.
        let grown = (ctx.screen_rect().width() - size.0).abs() > 1.0;
        if self.frames < 6 || grown {
            self.frames += 1;
            if let Some(h) = sys::handle(frame) {
                sys::place_panel(h, self.place, ctx.pixels_per_point(), size);
            }
        }

        let screen = ctx.screen_rect();
        let c = pos2(screen.right() - BOX / 2.0, screen.bottom() - BOX / 2.0);
        let close = c + vec2(R * 0.78, -R * 0.78);
        let (mouse, click) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_clicked()));
        let on_close = mouse.is_some_and(|p| p.distance(close) < 13.0);
        let on_disc = !on_close && mouse.is_some_and(|p| p.distance(c) < R);
        self.hover = on_close || on_disc;
        if self.hover {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if click && phase == Phase::Talk && on_disc {
            self.finish.store(true, Ordering::Relaxed);
        } else if click && phase == Phase::Talk && on_close {
            self.cancel.store(true, Ordering::Relaxed);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if click && matches!(phase, Phase::Done(_) | Phase::Fail(_)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        // Вверх — быстро, вниз — мягко: заливка не дёргается между слогами.
        let (dt, t) = ctx.input(|i| (i.stable_dt.min(0.1), i.time as f32));
        let goal = if phase == Phase::Talk { 0.14 + 0.8 * level } else { 0.0 };
        let speed = if goal > self.fill { 14.0 } else { 4.5 };
        self.fill += (goal - self.fill) * (1.0 - (-dt * speed).exp());

        let pal = self.pal;
        let p = ctx.layer_painter(egui::LayerId::background());
        let show = ctx.animate_bool_with_time("show".into(), true, 0.18);
        let r = R * (0.8 + 0.2 * show);
        glass_disc(&p, c, r, if phase == Phase::Talk { self.fill } else { 0.0 });
        match &phase {
            Phase::Talk => {
                liquid(&p, c, r - 2.5, self.fill - 0.03, t * 2.1 + 1.7, RED.gamma_multiply(0.35));
                liquid(&p, c, r - 2.5, self.fill, -t * 2.9, RED.gamma_multiply(0.88));
                shine(&p, c, r - 2.5);
                mic_icon(&p, c, Color32::WHITE);
                if let Some(code) = &self.badge {
                    let g = p.layout_no_wrap(code.clone(), FontId::proportional(11.0), pal.text);
                    let tag = Rect::from_center_size(c + vec2(0.0, R + 1.0), g.size() + vec2(12.0, 3.0));
                    p.rect(tag, tag.height() / 2.0, pal.panel.to_opaque(), Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.7)));
                    p.galley(tag.min + vec2(6.0, 1.5), g, pal.text);
                }
                if self.hover {
                    p.circle(close, 11.0, if on_close { RED } else { pal.panel.to_opaque() }, Stroke::new(1.0_f32, pal.stroke));
                    ui::paint_icon(&p, close, Icon::Close, 10.0, Color32::WHITE);
                }
            }
            Phase::Work => {
                shine(&p, c, r - 2.5);
                mic_icon(&p, c, pal.text_dim);
                arc(&p, c, r - 5.0, t * 6.0, 1.7, pal.accent);
            }
            Phase::Done(_) => {
                shine(&p, c, r - 2.5);
                let k = (since / 0.25).min(1.0);
                arc(&p, c, r - 5.0, -std::f32::consts::FRAC_PI_2, std::f32::consts::TAU * k, pal.accent);
                ui::paint_icon(&p, c, Icon::Done, 24.0, pal.accent.gamma_multiply(k));
            }
            Phase::Fail(_) => {
                shine(&p, c, r - 2.5);
                arc(&p, c, r - 5.0, 0.0, std::f32::consts::TAU, RED);
                ui::paint_icon(&p, c, Icon::Warning, 22.0, RED);
            }
        }
        if let Some(text) = bubble {
            if !grown {
                self.bubble(&p, &text, c);
            }
        }
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

impl Panel {
    /// Текст слева от значка: до трёх последних строк.
    fn bubble(&self, p: &egui::Painter, text: &str, c: Pos2) {
        let pal = self.pal;
        let g = p.layout(text.replace("\n\n", "\n"), FontId::proportional(14.5), pal.text, TEXT_W - 44.0);
        let row = g.rows.first().map_or(18.0, |r| r.height());
        let h = g.size().y.min(row * 3.0);
        let right = c.x - R - 12.0;
        let rect = Rect::from_min_max(pos2(right - g.size().x - 28.0, c.y - h / 2.0 - 10.0), pos2(right, c.y + h / 2.0 + 10.0));
        p.add(egui::epaint::Shadow { offset: vec2(0.0, 3.0), blur: 14.0, spread: 0.0, color: Color32::from_black_alpha(110) }.as_shape(rect, 18.0));
        p.rect(rect, 18.0, pal.panel, Stroke::new(1.0_f32, Color32::from_white_alpha(40)));
        let inner = rect.shrink2(vec2(14.0, 10.0));
        // Снизу запас: хвостики букв «у» и «р» выходят за строку.
        let clip = Rect::from_min_max(inner.min, inner.max + vec2(0.0, 6.0));
        p.with_clip_rect(clip).galley(Align2::LEFT_BOTTOM.anchor_size(inner.left_bottom(), g.size()).min, g, pal.text);
    }
}

/// Круг тёмного стекла: мягкая тень, светлая кромка и красное свечение по громкости.
fn glass_disc(p: &egui::Painter, c: Pos2, r: f32, glow: f32) {
    let rect = Rect::from_center_size(c, vec2(r, r) * 2.0);
    let shadow = |y, blur, color| p.add(egui::epaint::Shadow { offset: vec2(0.0, y), blur, spread: 0.0, color }.as_shape(rect, r));
    shadow(3.0, 16.0, Color32::from_black_alpha(110));
    if glow > 0.0 {
        shadow(0.0, 18.0, RED.gamma_multiply(0.45 * glow));
    }
    p.circle_filled(c, r, theme::GLASS.panel);
    p.circle_stroke(c, r - 0.5, Stroke::new(1.0_f32, Color32::from_white_alpha(52)));
}

/// Блик в верхней половине стекла.
fn shine(p: &egui::Painter, c: Pos2, r: f32) {
    let mut m = Mesh::default();
    let n = 32;
    for i in 0..=n {
        let x = -r + 2.0 * r * i as f32 / n as f32;
        let half = (r * r - x * x).max(0.0).sqrt();
        m.colored_vertex(c + vec2(x, -half), Color32::from_white_alpha((13.0 * half / r) as u8));
        m.colored_vertex(c + vec2(x, 0.0), Color32::TRANSPARENT);
        if i > 0 {
            let v = i as u32 * 2;
            m.add_triangle(v - 2, v - 1, v);
            m.add_triangle(v - 1, v, v + 1);
        }
    }
    p.add(Shape::mesh(m));
}

fn arc(p: &egui::Painter, c: Pos2, r: f32, from: f32, len: f32, color: Color32) {
    let pts = (0..=64).map(|i| from + len * i as f32 / 64.0).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
    p.add(Shape::line(pts, Stroke::new(3.0_f32, color)));
}

/// Волнистая заливка круга снизу до доли `k` его высоты.
fn liquid(p: &egui::Painter, c: Pos2, r: f32, k: f32, phase: f32, color: Color32) {
    let top = |x: f32| r - 2.0 * r * k + (x * 0.11 + phase).sin() * 1.8 + (x * 0.19 - phase * 1.3).sin() * 0.8;
    // Контур начинается с нижней точки: из неё виден весь край, поэтому заливка ровная и со сглаживанием.
    let mut left = vec![];
    let mut right = vec![];
    for i in 0..=60 {
        let a = std::f32::consts::PI * i as f32 / 60.0; // снизу вверх
        let (x, y) = (a.sin() * r, a.cos() * r);
        if y > top(x) {
            right.push(c + vec2(x, y));
        }
        if i > 0 && y > top(-x) {
            left.push(c + vec2(-x, y));
        }
    }
    let (Some(a), Some(b)) = (right.last().copied(), left.last().copied()) else { return };
    let mut pts = right;
    for i in 1..24 {
        let x = a.x + (b.x - a.x) * i as f32 / 24.0 - c.x;
        let half = (r * r - x * x).max(0.0).sqrt();
        pts.push(c + vec2(x, top(x).clamp(-half, half)));
    }
    left.reverse();
    pts.extend(left);
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn mic_icon(p: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.9_f32, color);
    let c = c - vec2(0.0, 1.5);
    p.rect_stroke(Rect::from_center_size(c - vec2(0.0, 5.0), vec2(10.0, 18.0)), 5.0, st);
    let arc: Vec<Pos2> = (0..=20).map(|i| std::f32::consts::PI * i as f32 / 20.0).map(|a| c + vec2(a.cos() * 10.0, a.sin() * 10.0)).collect();
    p.add(Shape::line(arc, st));
    p.line_segment([c + vec2(0.0, 10.0), c + vec2(0.0, 15.0)], st);
    p.line_segment([c + vec2(-5.0, 15.5), c + vec2(5.0, 15.5)], st);
}
