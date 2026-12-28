//! Стеклянный стиль, системные шрифты и иконка окна.

use eframe::egui::{
    self, epaint::Shadow, vec2, Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke,
    Visuals,
};

/// Тёмное стекло: полупрозрачный фон, светлая кромка, зелёный акцент.
#[derive(Clone, Copy)]
pub struct Palette {
    /// Фон окна поверх размытия.
    pub canvas: Color32,
    /// Карточки и поля на стекле.
    pub surface: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub hover: Color32,
    pub accent: Color32,
    pub shadow: Color32,
    /// Отдельные плавающие детали: значок записи, полоса отмены.
    pub panel: Color32,
}

pub const GLASS: Palette = Palette {
    canvas: Color32::from_rgba_premultiplied(11, 14, 13, 206),
    surface: Color32::from_rgba_premultiplied(14, 15, 14, 14),
    stroke: Color32::from_rgba_premultiplied(34, 36, 35, 34),
    text: Color32::from_rgb(238, 241, 239),
    text_dim: Color32::from_rgb(154, 162, 157),
    hover: Color32::from_rgba_premultiplied(24, 26, 25, 24),
    accent: Color32::from_rgb(63, 220, 88),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 130),
    panel: Color32::from_rgba_premultiplied(19, 24, 22, 218),
};

pub fn install(ctx: &egui::Context) {
    let p = GLASS;
    let mut v = Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.extreme_bg_color = Color32::from_rgb(26, 32, 30);
    v.window_fill = Color32::from_rgb(24, 29, 27);
    v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 62, 59));
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(12.0);
    v.popup_shadow = Shadow { offset: vec2(0.0, 6.0), blur: 18.0, spread: 0.0, color: p.shadow };
    v.selection.bg_fill = p.accent.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0_f32, p.text);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = Rounding::same(10.0);
        w.weak_bg_fill = p.surface;
        w.bg_fill = p.surface;
        w.bg_stroke = Stroke::new(1.0_f32, p.stroke);
        w.fg_stroke = Stroke::new(1.2_f32, p.text);
        w.expansion = 0.0;
    }
    v.widgets.hovered.weak_bg_fill = p.hover;
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.menu_margin = egui::Margin::same(6.0);
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;
        for t in [egui::TextStyle::Body, egui::TextStyle::Button] {
            if let Some(f) = s.text_styles.get_mut(&t) {
                f.size = 14.0;
            }
        }
    });
}

/// Письменности, которых нет в основном шрифте: язык, файл в Windows и символы.
/// Японский раньше китайского: иероглифы с каной должны выглядеть по-японски.
const SCRIPTS: [(&str, &str, &[std::ops::RangeInclusive<char>]); 6] = [
    ("ja", "YuGothR.ttc", &['\u{3040}'..='\u{30ff}']),
    ("ko", "malgun.ttf", &['\u{1100}'..='\u{11ff}', '\u{ac00}'..='\u{d7af}']),
    ("zh", "msyh.ttc", &['\u{3000}'..='\u{303f}', '\u{4e00}'..='\u{9fff}', '\u{ff00}'..='\u{ffef}']),
    ("hi", "Nirmala.ttc", &['\u{0900}'..='\u{0dff}']),
    ("th", "LeelawUI.ttf", &['\u{0e00}'..='\u{0e7f}']),
    ("ar", "segoeui.ttf", &['\u{0590}'..='\u{077f}']),
];

/// Какие дополнительные шрифты нужны тексту: они большие, поэтому загружаются по надобности.
pub fn scripts(text: &str) -> u32 {
    let mut bits = 0;
    for c in text.chars().filter(|c| *c >= '\u{0590}') {
        for (i, s) in SCRIPTS.iter().enumerate() {
            if s.2.iter().any(|r| r.contains(&c)) {
                bits |= 1 << i;
            }
        }
    }
    bits
}

/// Файл шрифта и номер начертания в нём.
type Font = Option<(Vec<u8>, u32)>;

#[cfg(windows)]
mod files {
    use super::Font;

    fn read(name: &str) -> Font {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        std::fs::read(std::path::Path::new(&windir).join("Fonts").join(name)).ok().map(|b| (b, 0))
    }

    pub fn main() -> Font {
        read("segoeui.ttf")
    }

    pub fn icons() -> Font {
        read("SegoeIcons.ttf").or_else(|| read("segmdl2.ttf"))
    }

    /// В Windows 10 часть этих шрифтов лежит с другим расширением.
    pub fn script(_: &str, file: &str) -> Font {
        read(file).or_else(|| read(&file.replace(".ttc", ".ttf")))
    }
}

#[cfg(target_os = "macos")]
mod files {
    use super::Font;

    pub fn main() -> Font {
        std::fs::read("/System/Library/Fonts/SFNS.ttf").ok().map(|b| (b, 0))
    }

    /// В одном файле есть все нужные письменности.
    pub fn script(_: &str, _: &str) -> Font {
        std::fs::read("/System/Library/Fonts/Supplemental/Arial Unicode.ttf").ok().map(|b| (b, 0))
    }
}

#[cfg(target_os = "linux")]
mod files {
    use super::Font;

    fn find(what: &str) -> Font {
        let out = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", what]).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let (file, index) = text.split_once('\n')?;
        // В старших битах номера fontconfig передаёт вариант начертания.
        Some((std::fs::read(file).ok()?, index.trim().parse::<u32>().ok()? & 0xffff))
    }

    pub fn main() -> Font {
        find("sans-serif:lang=ru:fontformat=TrueType")
    }

    pub fn script(lang: &str, _: &str) -> Font {
        find(&format!("sans-serif:lang={lang}"))
    }
}

/// Системные шрифты интерфейса; в Windows ещё и шрифт значков Segoe.
pub fn setup_fonts(ctx: &egui::Context, scripts: u32) {
    let mut fonts = FontDefinitions::default();
    let mut add = |id: &str, font: Font, first: bool| {
        let Some((bytes, index)) = font.filter(|f| readable(f)) else { return };
        fonts.font_data.insert(id.into(), FontData { index, ..FontData::from_owned(bytes) });
        let list = fonts.families.entry(FontFamily::Proportional).or_default();
        list.insert(if first { 0 } else { list.len() }, id.into());
    };
    add("ui", files::main(), true);
    for (i, (id, file, _)) in SCRIPTS.iter().enumerate() {
        if scripts & 1 << i != 0 {
            add(id, files::script(id, file), false);
        }
    }
    #[cfg(windows)]
    if let Some((bytes, _)) = files::icons() {
        fonts.font_data.insert("icons".into(), FontData::from_owned(bytes));
        fonts.families.insert(FontFamily::Name("icons".into()), vec!["icons".into()]);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("icons"), true));
    }
    ctx.set_fonts(fonts);
}

/// egui падает на шрифте, который не может прочесть, поэтому проверяем заранее.
fn readable((bytes, index): &(Vec<u8>, u32)) -> bool {
    ab_glyph::FontRef::try_from_slice_and_index(bytes, *index).is_ok()
}

/// Иконка окна (та же картинка, что встроена в exe).
pub fn app_icon() -> egui::IconData {
    const N: usize = 64;
    egui::IconData { rgba: crate::icon_pixels::render(N), width: N as u32, height: N as u32 }
}
