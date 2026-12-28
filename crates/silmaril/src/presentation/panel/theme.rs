//! The look, in one place. Silver is the original and what was left alone; gold is the result and what was changed.

use std::{collections::BTreeMap, sync::Arc};

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Margin, Shadow, Stroke,
    Style, TextStyle, Theme, Vec2, epaint::text::VariationCoords, style::WidgetVisuals,
};

pub const NIGHT: Color32 = Color32::from_rgb(0x1A, 0x20, 0x31);
pub const WELL: Color32 = Color32::from_rgb(0x12, 0x17, 0x25);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x2E, 0x44);
pub const LINE: Color32 = Color32::from_rgb(0x3A, 0x45, 0x61);
pub const TEXT: Color32 = Color32::from_rgb(0xEE, 0xEB, 0xE1);
pub const QUIET: Color32 = Color32::from_rgb(0xA3, 0xAE, 0xC4);
pub const SILVER: Color32 = Color32::from_rgb(0xCF, 0xE0, 0xFF);
pub const GOLD: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x6B);
pub const ROSE: Color32 = Color32::from_rgb(0xF2, 0x9A, 0x8B);

pub const MARGIN: f32 = 18.0;
pub const ROW: f32 = 28.0;
pub const VALUE_WIDTH: f32 = 64.0;
pub const RESET_WIDTH: f32 = 22.0;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/YsabeauOffice.ttf");
const STRONG: &str = "strong";

pub fn install(context: &Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Dark);
    context.all_styles_mut(|style| {
        set_spacing(style);
        set_colors(style);
    });
}

pub fn wordmark() -> FontId {
    FontId::new(27.0, FontFamily::Name(STRONG.into()))
}

pub fn heading() -> FontId {
    FontId::new(19.0, FontFamily::Name(STRONG.into()))
}

pub fn strong() -> FontId {
    FontId::new(16.0, FontFamily::Name(STRONG.into()))
}

/// Gold once the value is no longer the default one.
pub fn accent(is_default: bool) -> Color32 {
    if is_default { SILVER } else { GOLD }
}

fn set_spacing(style: &mut Style) {
    style.text_styles = text_styles();
    style.drag_value_text_style = TextStyle::Body;
    style.animation_time = 0.12;
    style.interaction.tooltip_delay = 0.35;
    style.interaction.selectable_labels = false;

    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 5.0);
    style.spacing.interact_size = Vec2::new(32.0, ROW);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.tooltip_width = 320.0;
    style.spacing.combo_height = 320.0;
}

fn set_colors(style: &mut Style) {
    let visuals = &mut style.visuals;

    visuals.panel_fill = NIGHT;
    visuals.window_fill = RAISED;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
    visuals.extreme_bg_color = WELL;
    visuals.faint_bg_color = RAISED;
    visuals.weak_text_color = Some(QUIET);
    visuals.hyperlink_color = SILVER;
    visuals.error_fg_color = ROSE;
    visuals.selection.bg_fill = LINE;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);

    visuals.widgets.noninteractive = widget(NIGHT, LINE);
    visuals.widgets.inactive = widget(RAISED, RAISED);
    visuals.widgets.hovered = widget(LINE, LINE);
    visuals.widgets.active = widget(LINE, SILVER);
    visuals.widgets.open = widget(RAISED, SILVER);
}

fn text_styles() -> BTreeMap<TextStyle, FontId> {
    let text = |size| FontId::new(size, FontFamily::Proportional);

    BTreeMap::from([
        (TextStyle::Small, text(14.0)),
        (TextStyle::Body, text(16.0)),
        (TextStyle::Button, text(16.0)),
        (TextStyle::Heading, heading()),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ])
}

fn widget(fill: Color32, border: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: CornerRadius::same(4),
        fg_stroke: Stroke::new(1.0, TEXT),
        expansion: 0.0,
    }
}

/// Ysabeau Office, whose figures all have the same width, in two weights. The fonts of egui stay behind for symbols.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let weights = [("text", FontFamily::Proportional, 500.0), (STRONG, FontFamily::Name(STRONG.into()), 700.0)];

    for (name, family, weight) in weights {
        let tweak = FontTweak { coords: VariationCoords::new([(b"wght", weight)]), ..FontTweak::default() };
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(FONT).tweak(tweak)));

        let mut chain = vec![name.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts.families.insert(family, chain);
    }

    fonts
}
