//! Общие детали интерфейса в стиле Rilux: значки, кнопки, переключатели.

use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, vec2};

use crate::theme::Palette;

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Mic,
    Copy,
    Done,
    Delete,
    Settings,
    Back,
    Close,
    Undo,
    Warning,
    Download,
    Search,
}

impl Icon {
    /// Глиф в Segoe Fluent Icons / MDL2 Assets.
    fn glyph(self) -> char {
        match self {
            Icon::Mic => '\u{E720}',
            Icon::Copy => '\u{E8C8}',
            Icon::Done => '\u{E73E}',
            Icon::Delete => '\u{E74D}',
            Icon::Settings => '\u{E713}',
            Icon::Back => '\u{E72B}',
            Icon::Close => '\u{E711}',
            Icon::Undo => '\u{E7A7}',
            Icon::Warning => '\u{E7BA}',
            Icon::Download => '\u{E896}',
            Icon::Search => '\u{E721}',
        }
    }
}

pub fn paint_icon(p: &egui::Painter, c: Pos2, icon: Icon, size: f32, color: Color32) {
    // Шрифт значков есть только в Windows; в остальных системах рисуем их сами.
    if p.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("icons"))).unwrap_or(false) {
        p.text(c, Align2::CENTER_CENTER, icon.glyph(), FontId::new(size, FontFamily::Name("icons".into())), color);
    } else {
        paint_vector(p, c, icon, size, color);
    }
}

fn paint_vector(p: &egui::Painter, c: Pos2, icon: Icon, size: f32, color: Color32) {
    let u = size / 16.0;
    let at = |x: f32, y: f32| c + vec2(x, y) * u;
    let st = Stroke::new((1.35 * u).max(1.1), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), st));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(pts.iter().map(|&(x, y)| at(x, y)).collect(), st));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(Rect::from_two_pos(at(x0, y0), at(x1, y1)), r * u, st);
    };
    let arc = |r: f32, y: f32, from: f32, to: f32| {
        let pts: Vec<(f32, f32)> = (0..=16).map(|i| from + (to - from) * i as f32 / 16.0).map(|a| (a.cos() * r, a.sin() * r + y)).collect();
        line(&pts);
    };
    match icon {
        Icon::Mic => {
            rect(-2.6, -7.2, 2.6, 2.0, 2.6);
            arc(5.0, -0.6, 0.0, std::f32::consts::PI);
            line(&[(0.0, 4.4), (0.0, 7.2)]);
            line(&[(-2.6, 7.2), (2.6, 7.2)]);
        }
        Icon::Copy => {
            rect(-3.0, -3.5, 6.0, 6.8, 1.8);
            line(&[(-5.8, 3.6), (-5.8, -5.0), (-4.6, -6.4), (3.0, -6.4)]);
        }
        Icon::Done => line(&[(-6.0, 0.4), (-2.0, 4.4), (6.2, -4.2)]),
        Icon::Delete => {
            line(&[(-6.5, -4.0), (6.5, -4.0)]);
            line(&[(-2.2, -4.0), (-2.2, -6.5), (2.2, -6.5), (2.2, -4.0)]);
            line(&[(-4.8, -4.0), (-4.0, 6.5), (4.0, 6.5), (4.8, -4.0)]);
            line(&[(-1.5, -1.0), (-1.5, 3.8)]);
            line(&[(1.5, -1.0), (1.5, 3.8)]);
        }
        Icon::Settings => {
            let pts: Vec<(f32, f32)> = (0..32)
                .map(|i| {
                    let a = (i as f32 + 0.5) * std::f32::consts::TAU / 32.0;
                    let r = if i % 4 < 2 { 7.2 } else { 5.4 };
                    (a.cos() * r, a.sin() * r)
                })
                .collect();
            closed(&pts);
            p.circle_stroke(c, 2.4 * u, st);
        }
        Icon::Back => {
            line(&[(-6.8, 0.0), (7.0, 0.0)]);
            line(&[(-1.0, -5.8), (-6.8, 0.0), (-1.0, 5.8)]);
        }
        Icon::Close => {
            line(&[(-5.0, -5.0), (5.0, 5.0)]);
            line(&[(5.0, -5.0), (-5.0, 5.0)]);
        }
        Icon::Undo => {
            line(&[(-2.5, -6.5), (-6.0, -3.0), (-2.5, 0.5)]);
            line(&[(-6.0, -3.0), (2.0, -3.0), (5.0, -1.8), (6.3, 1.0), (5.0, 3.8), (2.0, 5.0), (-3.0, 5.0)]);
        }
        Icon::Warning => {
            closed(&[(0.0, -6.5), (7.5, 6.0), (-7.5, 6.0)]);
            line(&[(0.0, -2.0), (0.0, 1.8)]);
            p.circle_filled(at(0.0, 3.9), 0.9 * u, color);
        }
        Icon::Download => {
            line(&[(0.0, -7.0), (0.0, 3.4)]);
            line(&[(-4.6, -1.2), (0.0, 3.4), (4.6, -1.2)]);
            line(&[(-6.0, 6.8), (6.0, 6.8)]);
        }
        Icon::Search => {
            p.circle_stroke(at(-1.5, -1.5), 5.0 * u, st);
            line(&[(2.2, 2.2), (6.5, 6.5)]);
        }
    }
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, pal: &Palette) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), sense);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && enabled, 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(rect.shrink(2.0), 9.0, pal.hover.gamma_multiply(h));
    }
    let color = if !enabled { pal.text_dim.gamma_multiply(0.45) } else if icon == Icon::Done { pal.accent } else { pal.text };
    let size = if resp.is_pointer_button_down_on() && enabled { 15.0 } else { 16.0 };
    paint_icon(ui.painter(), rect.center(), icon, size, color);
    resp.on_hover_text(tip)
}

/// Главное действие: значок на цветном фоне.
pub fn icon_primary(ui: &mut Ui, icon: Icon, tip: &str, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 36.0), Sense::click());
    let k = if resp.hovered() { 0.3 } else { 0.17 };
    ui.painter().rect(rect.shrink(2.0), 12.0, pal.accent.gamma_multiply(k), Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.55)));
    paint_icon(ui.painter(), rect.center(), icon, 16.0, pal.accent);
    resp.on_hover_text(tip)
}

/// Вариант из нескольких: выбранный — на цветном фоне.
pub fn chip(ui: &mut Ui, text: &str, on: bool, pal: &Palette) -> bool {
    let (fill, edge) = if on { (pal.accent.gamma_multiply(0.2), pal.accent.gamma_multiply(0.65)) } else { (pal.surface, pal.stroke) };
    let color = if on { pal.text } else { pal.text_dim };
    ui.add(egui::Button::new(RichText::new(text).size(14.0).color(color)).fill(fill).stroke(Stroke::new(1.0_f32, edge)).rounding(12.0)).clicked()
}

pub fn switch(ui: &mut Ui, on: &mut bool, text: &str, pal: &Palette) -> bool {
    let r = ui
        .horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::hover());
            let t = ui.ctx().animate_bool_with_time(ui.id().with(text), *on, 0.12);
            ui.painter().rect_filled(rect, 10.0, if *on { pal.accent } else { pal.text_dim.gamma_multiply(0.5) });
            ui.painter().circle_filled(rect.left_center() + vec2(10.0 + 16.0 * t, 0.0), 7.0, Color32::WHITE);
            ui.label(RichText::new(text).size(14.0).color(pal.text));
        })
        .response
        .interact(Sense::click());
    if r.clicked() {
        *on = !*on;
    }
    r.clicked()
}

/// «1 слово, 2 слова, 5 слов».
fn plural(n: usize, one: &str, few: &str, many: &str) -> String {
    let w = match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    };
    format!("{n} {w}")
}

/// Число со словом на языке интерфейса: три русские формы и две английские.
pub fn count(n: usize, [one, few, many]: [&str; 3], [single, plural_en]: [&str; 2]) -> String {
    if crate::i18n::en() { format!("{n} {}", if n == 1 { single } else { plural_en }) } else { plural(n, one, few, many) }
}

pub fn clock(secs: f32) -> String {
    let s = secs as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn plurals() {
        let f = |n| super::plural(n, "слово", "слова", "слов");
        assert_eq!([f(1), f(3), f(11), f(21), f(112), f(0)], ["1 слово", "3 слова", "11 слов", "21 слово", "112 слов", "0 слов"]);
    }
}
