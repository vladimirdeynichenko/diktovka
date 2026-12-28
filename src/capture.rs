//! Кадры собственного окна для проверок и описания (экран при этом не снимается).
//! `DIKTOVKA_CAPTURE="кадр.png|wait=1;click=100,40;grab;shot"`: `grab` сохраняет «кадр-N.png»
//! и продолжает, `shot` сохраняет кадр и закрывает окно, `film=12` 12 секунд подряд сохраняет
//! «кадр-миллисекунды.png» для видео в описании и тоже закрывает окно.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Modifiers, PointerButton, ViewportCommand, pos2};

pub struct Capture {
    out: PathBuf,
    steps: VecDeque<String>,
    until: Instant,
    inject: VecDeque<Event>,
    pending: Option<bool>,
    grabs: usize,
    /// Начало и длительность съёмки подряд.
    film: Option<(Instant, f32)>,
    asked: Instant,
}

impl Capture {
    pub fn from_env() -> Option<Self> {
        let spec = std::env::var("DIKTOVKA_CAPTURE").ok()?;
        let (out, steps) = spec.split_once('|')?;
        Some(Capture { out: out.into(), steps: steps.split(';').map(String::from).collect(), until: Instant::now(), inject: VecDeque::new(), pending: None, grabs: 0, film: None, asked: Instant::now() })
    }

    pub fn input(&mut self, raw: &mut egui::RawInput) {
        // Настоящая мышь проверке не мешает.
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        if let Some(e) = self.inject.pop_front() {
            if let Event::Key { modifiers, .. } = &e {
                raw.modifiers = *modifiers;
            }
            raw.events.push(e);
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(16));
        let shot = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let (Some(img), Some(last)) = (shot, self.pending) {
            self.pending = None;
            let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let out = if let Some((t, _)) = self.film {
                self.out.with_extension(format!("{:05}.png", (self.asked - t).as_millis()))
            } else if last { self.out.clone() } else { self.out.with_extension(format!("{}.png", self.grabs)) };
            if let Some(i) = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, raw) {
                let _ = i.save(out);
            }
            if last {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if self.pending.is_some() || !self.inject.is_empty() || Instant::now() < self.until {
            return;
        }
        if let Some((t, secs)) = self.film {
            let last = t.elapsed().as_secs_f32() >= secs;
            self.asked = Instant::now();
            self.pending = Some(last);
            ctx.send_viewport_cmd(ViewportCommand::Screenshot);
            return;
        }
        let Some(step) = self.steps.pop_front() else { return };
        let (k, v) = step.split_once('=').unwrap_or((&step, ""));
        match k {
            "wait" => self.until = Instant::now() + Duration::from_secs_f32(v.parse().unwrap_or(1.0)),
            "click" | "move" => {
                let Some((x, y)) = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) else { return };
                let pos = pos2(x, y);
                let b = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                self.inject.extend([Event::PointerMoved(pos), Event::PointerMoved(pos)]);
                if k == "click" {
                    self.inject.extend([b(true), b(false)]);
                }
            }
            "film" => self.film = Some((Instant::now(), v.parse().unwrap_or(5.0))),
            "scroll" => self.inject.push_back(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, v.parse().unwrap_or(-300.0)), modifiers: Modifiers::NONE }),
            "text" => self.inject.push_back(Event::Text(v.into())),
            "undo" => self.inject.push_back(Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND | Modifiers::CTRL }),
            "grab" | "shot" => {
                self.grabs += 1;
                self.pending = Some(k == "shot");
                ctx.send_viewport_cmd(ViewportCommand::Screenshot);
            }
            _ => eprintln!("неизвестный шаг: {step}"),
        }
    }
}
