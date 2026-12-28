//! The look of shadcn/ui, in one place: the neutral theme in dark mode, with the sizes of its "nova" style. No widget
//! writes a color, a radius or a text size of its own.

use std::{collections::BTreeMap, sync::Arc};

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Margin, RichText, Shadow,
    Stroke, Style, TextStyle, Theme, Vec2, epaint::text::VariationCoords, style::WidgetVisuals,
};

/// The tokens of shadcn/ui, turned from OKLCH into sRGB.
pub mod color {
    use egui::Color32;

    pub const BACKGROUND: Color32 = Color32::from_gray(0x0A);
    pub const FOREGROUND: Color32 = Color32::from_gray(0xFA);
    pub const CARD: Color32 = Color32::from_gray(0x17);
    pub const POPOVER: Color32 = Color32::from_gray(0x17);
    pub const PRIMARY: Color32 = Color32::from_gray(0xE5);
    pub const PRIMARY_FOREGROUND: Color32 = Color32::from_gray(0x17);
    pub const SECONDARY: Color32 = Color32::from_gray(0x26);
    pub const SECONDARY_FOREGROUND: Color32 = Color32::from_gray(0xFA);
    pub const MUTED: Color32 = Color32::from_gray(0x26);
    pub const MUTED_FOREGROUND: Color32 = Color32::from_gray(0xA1);
    pub const ACCENT: Color32 = Color32::from_gray(0x26);
    pub const DESTRUCTIVE: Color32 = Color32::from_rgb(0xFF, 0x64, 0x67);
    pub const BORDER: Color32 = white(10.0);
    pub const INPUT: Color32 = white(15.0);
    pub const SLIDER_THUMB: Color32 = Color32::WHITE;
    pub const RING: Color32 = Color32::from_gray(0x73);

    /// The golden jewel of the brand mark, and nothing else.
    pub const JEWEL: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x6B);

    /// White at `percent` of opacity.
    const fn white(percent: f32) -> Color32 {
        let alpha = (percent * 2.55 + 0.5) as u8;
        Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
    }

    /// What `bg-input/30` writes in shadcn/ui.
    pub fn at(color: Color32, percent: f32) -> Color32 {
        color.gamma_multiply(percent / 100.0)
    }
}

/// The radius scale, from `--radius: 0.625rem`.
pub mod radius {
    pub const MD: u8 = 8;
    pub const LG: u8 = 10;
    pub const XL: u8 = 14;
    pub const FULL: u8 = 255;
}

/// Heights of controls.
pub mod height {
    pub const SM: f32 = 28.0;
    pub const DEFAULT: f32 = 32.0;
}

/// Margin around the content of the panel.
pub const MARGIN: f32 = 16.0;
pub const GAP: f32 = 8.0;

/// A text size with its line height.
#[derive(Debug, Clone, Copy)]
pub struct Size {
    pub font: f32,
    pub line: f32,
}

pub const XS: Size = Size { font: 12.0, line: 16.0 };
/// 0.8rem, the text of a small button.
pub const BUTTON_SM: Size = Size { font: 12.8, line: 20.0 };
pub const SM: Size = Size { font: 14.0, line: 20.0 };
pub const BASE: Size = Size { font: 16.0, line: 24.0 };

#[derive(Debug, Clone, Copy)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    /// Geist Mono, for figures and commands.
    Mono,
}

const GEIST: &[u8] = include_bytes!("../../../assets/fonts/Geist.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/GeistMono.ttf");
const LUCIDE: &[u8] = include_bytes!("../../../assets/fonts/lucide-subset.ttf");

pub fn install(context: &Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Dark);
    context.all_styles_mut(|style| {
        set_spacing(style);
        set_colors(style);
    });
}

pub fn font(size: Size, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FontFamily::Proportional,
        Weight::Medium => FontFamily::Name("medium".into()),
        Weight::Semibold => FontFamily::Name("semibold".into()),
        Weight::Mono => FontFamily::Monospace,
    };

    FontId::new(size.font, family)
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("lucide".into()))
}

pub fn text(text: impl Into<String>, size: Size, weight: Weight) -> RichText {
    RichText::new(text).font(font(size, weight)).line_height(Some(size.line)).color(color::FOREGROUND)
}

/// `text-xs text-muted-foreground`
pub fn muted(content: impl Into<String>) -> RichText {
    text(content, XS, Weight::Regular).color(color::MUTED_FOREGROUND)
}

fn set_spacing(style: &mut Style) {
    style.text_styles = BTreeMap::from([
        (TextStyle::Small, font(XS, Weight::Regular)),
        (TextStyle::Body, font(SM, Weight::Regular)),
        (TextStyle::Button, font(SM, Weight::Medium)),
        (TextStyle::Heading, font(BASE, Weight::Semibold)),
        (TextStyle::Monospace, font(XS, Weight::Mono)),
    ]);
    style.drag_value_text_style = TextStyle::Monospace;
    style.animation_time = 0.15;
    style.interaction.tooltip_delay = 0.35;
    style.interaction.selectable_labels = false;

    style.spacing.item_spacing = Vec2::splat(GAP);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.spacing.interact_size = Vec2::new(height::DEFAULT, height::DEFAULT);
    style.spacing.menu_margin = Margin::same(4);
    style.spacing.tooltip_width = 320.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating_width = 6.0;
    style.spacing.scroll.foreground_color = false;
}

fn set_colors(style: &mut Style) {
    let visuals = &mut style.visuals;

    visuals.panel_fill = color::BACKGROUND;
    visuals.window_fill = color::POPOVER;
    visuals.window_stroke = Stroke::new(1.0, color::BORDER);
    visuals.window_corner_radius = CornerRadius::same(radius::LG);
    visuals.menu_corner_radius = CornerRadius::same(radius::LG);
    visuals.popup_shadow = Shadow { offset: [0, 4], blur: 6, spread: 0, color: Color32::from_black_alpha(26) };
    visuals.extreme_bg_color = Color32::TRANSPARENT;
    visuals.weak_text_color = Some(color::MUTED_FOREGROUND);
    visuals.error_fg_color = color::DESTRUCTIVE;
    visuals.selection.bg_fill = color::at(color::PRIMARY, 30.0);
    visuals.selection.stroke = Stroke::new(1.0, color::RING);
    visuals.disabled_alpha = 0.5;

    visuals.widgets.noninteractive = widget(color::BACKGROUND, color::BORDER);
    visuals.widgets.inactive = widget(color::at(color::INPUT, 30.0), color::INPUT);
    visuals.widgets.hovered = widget(color::at(color::INPUT, 50.0), color::INPUT);
    visuals.widgets.active = widget(color::at(color::INPUT, 50.0), color::RING);
    visuals.widgets.open = widget(color::at(color::INPUT, 50.0), color::INPUT);
}

fn widget(fill: Color32, border: Color32) -> WidgetVisuals {
    WidgetVisuals {
        // Only the scroll bar is filled with that one.
        bg_fill: border,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: CornerRadius::same(radius::LG),
        fg_stroke: Stroke::new(1.0, color::FOREGROUND),
        expansion: 0.0,
    }
}

/// Geist in the three weights of shadcn/ui, Geist Mono, and the few Lucide icons in use. The fonts of egui stay behind
/// for what Geist lacks, since a window title can hold anything.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let faces = [
        ("geist", GEIST, 400.0, FontFamily::Proportional),
        ("medium", GEIST, 500.0, FontFamily::Name("medium".into())),
        ("semibold", GEIST, 600.0, FontFamily::Name("semibold".into())),
        ("geist-mono", GEIST_MONO, 400.0, FontFamily::Monospace),
    ];
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    for (name, file, weight, family) in faces {
        let tweak = FontTweak { coords: VariationCoords::new([(b"wght", weight)]), ..FontTweak::default() };
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(file).tweak(tweak)));

        let mut chain = vec![name.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts.families.insert(family, chain);
    }

    fonts.font_data.insert("lucide".to_owned(), Arc::new(FontData::from_static(LUCIDE)));
    fonts.families.insert(FontFamily::Name("lucide".into()), vec!["lucide".to_owned()]);

    fonts
}
