use std::borrow::Cow;

use anyhow::Result;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, AssetSource, Hsla, SharedString, Window, rgb};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../assets"]
#[include = "brand.png"]
#[include = "logo.png"]
#[include = "logo.svg"]
#[include = "fonts/*.ttf"]
#[include = "icons/*.svg"]
#[include = "teachers/*.png"]
#[include = "teachers/*.jpg"]
struct EmbeddedAppAssets;

/// Composite AssetSource: serves GPUI Kit's bundled Lucide SVG icons for standard
/// component icons, and Dhamma Echo's custom icons, brand, fonts, and teacher portraits.
pub struct DhammaAssets;

impl AssetSource for DhammaAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        if let Ok(Some(kit_asset)) = gpui_kit::assets::Assets.load(path) {
            return Ok(Some(kit_asset));
        }
        if let Some(file) = EmbeddedAppAssets::get(path) {
            return Ok(Some(file.data));
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = EmbeddedAppAssets::iter()
            .filter(|name| name.starts_with(path))
            .map(|name| SharedString::from(name.into_owned()))
            .collect();
        if let Ok(mut kit_items) = gpui_kit::assets::Assets.list(path) {
            items.append(&mut kit_items);
        }
        Ok(items)
    }
}

/// Register bundled Source Serif 4 font with GPUI's text system.
pub fn register_bundled_fonts(cx: &App) {
    if let Some(font_file) = EmbeddedAppAssets::get("fonts/source-serif-4-latin.ttf") {
        let _ = cx.text_system().add_fonts(vec![font_file.data]);
    }
}

pub const DISPLAY_FONT: &str = "Source Serif 4";

/// Returns the embedded asset path for a teacher's portrait if present.
pub fn teacher_portrait_path(id: i64) -> Option<String> {
    let png = format!("teachers/{id}.png");
    if EmbeddedAppAssets::get(&png).is_some() {
        return Some(png);
    }
    let jpg = format!("teachers/{id}.jpg");
    if EmbeddedAppAssets::get(&jpg).is_some() {
        return Some(jpg);
    }
    None
}

/// Returns true if an embedded portrait exists for the given teacher ID.
pub fn has_teacher_portrait(id: i64) -> bool {
    teacher_portrait_path(id).is_some()
}

/// Extra Bagan Manuscript accent tokens not represented in generic ThemeColor.
#[derive(Debug, Clone, Copy)]
pub struct BaganTokens {
    pub paper: Hsla,
    pub surface: Hsla,
    pub surface_soft: Hsla,
    pub ink: Hsla,
    pub ink_muted: Hsla,
    pub ink_subtle: Hsla,
    pub lacquer: Hsla,
    pub lacquer_strong: Hsla,
    pub lacquer_soft: Hsla,
    pub on_lacquer: Hsla,
    pub gold: Hsla,
    pub gold_soft: Hsla,
    pub sage: Hsla,
    pub sage_soft: Hsla,
    pub rule: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
}

impl BaganTokens {
    pub fn light() -> Self {
        Self {
            paper: rgb(0xFAF8F3).into(),
            surface: rgb(0xFFFFFF).into(),
            surface_soft: rgb(0xF2EFE7).into(),
            ink: rgb(0x1A1918).into(),
            ink_muted: rgb(0x635E57).into(),
            ink_subtle: rgb(0x8A8378).into(),
            lacquer: rgb(0xB24A2B).into(),
            lacquer_strong: rgb(0x8F371D).into(),
            lacquer_soft: rgb(0xF5E4DC).into(),
            on_lacquer: rgb(0xFAF8F3).into(),
            gold: rgb(0x9A742B).into(),
            gold_soft: rgb(0xF4ECDB).into(),
            sage: rgb(0x4E6E58).into(),
            sage_soft: rgb(0xE4EFE7).into(),
            rule: rgb(0xE3DDD2).into(),
            danger: rgb(0xA63329).into(),
            danger_soft: rgb(0xF8E2DF).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            paper: rgb(0x141210).into(),
            surface: rgb(0x1D1A17).into(),
            surface_soft: rgb(0x26221E).into(),
            ink: rgb(0xF3EFE8).into(),
            ink_muted: rgb(0xA69E92).into(),
            ink_subtle: rgb(0x7A7368).into(),
            lacquer: rgb(0xE38A6B).into(),
            lacquer_strong: rgb(0xF0A58B).into(),
            lacquer_soft: rgb(0x3A241C).into(),
            on_lacquer: rgb(0x141210).into(),
            gold: rgb(0xD4B06A).into(),
            gold_soft: rgb(0x332B1B).into(),
            sage: rgb(0x86B394).into(),
            sage_soft: rgb(0x1F3025).into(),
            rule: rgb(0x332E28).into(),
            danger: rgb(0xF28B82).into(),
            danger_soft: rgb(0x3B1E1C).into(),
        }
    }

    pub fn for_mode(is_dark: bool) -> Self {
        if is_dark { Self::dark() } else { Self::light() }
    }

    pub fn seal_tint(is_dark: bool, id: i64) -> (Hsla, Hsla) {
        let light_seals: [(u32, u32); 6] = [
            (0xF5E4DC, 0xB24A2B),
            (0xF4ECDB, 0x8C6522),
            (0xE4EFE7, 0x43634D),
            (0xEAE6F0, 0x5C4D73),
            (0xE6ECF0, 0x3E5C70),
            (0xF2E8E2, 0x7A4B3A),
        ];
        let dark_seals: [(u32, u32); 6] = [
            (0x3A241C, 0xE38A6B),
            (0x332B1B, 0xD4B06A),
            (0x1F3025, 0x86B394),
            (0x2A2433, 0xB7A6D6),
            (0x1F2A31, 0x8FB4CC),
            (0x2E221D, 0xD1A08A),
        ];
        let idx = (id.unsigned_abs() as usize) % 6;
        let (bg, fg) = if is_dark {
            dark_seals[idx]
        } else {
            light_seals[idx]
        };
        (rgb(bg).into(), rgb(fg).into())
    }
}

/// Apply the Bagan Manuscript ("Monastic Lacquer & Raw Cotton") tokens onto GPUI Kit's global Theme.
pub fn apply_bagan_theme(is_dark: bool, window: Option<&mut Window>, cx: &mut App) {
    let mode = if is_dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, window, cx);
    let t = BaganTokens::for_mode(is_dark);

    Theme::update(cx, |theme| {
        theme.colors.background = t.paper;
        theme.colors.foreground = t.ink;
        theme.colors.muted = t.surface_soft;
        theme.colors.muted_foreground = t.ink_muted;
        theme.colors.border = t.rule;
        theme.colors.input = t.rule;
        theme.colors.ring = t.lacquer;
        theme.colors.selection = t.lacquer_soft;

        theme.colors.primary = t.lacquer;
        theme.colors.primary_hover = t.lacquer_strong;
        theme.colors.primary_active = t.lacquer_strong;
        theme.colors.primary_foreground = t.on_lacquer;

        theme.colors.button_primary = t.lacquer;
        theme.colors.button_primary_hover = t.lacquer_strong;
        theme.colors.button_primary_active = t.lacquer_strong;
        theme.colors.button_primary_foreground = t.on_lacquer;

        theme.colors.secondary = t.surface;
        theme.colors.secondary_hover = t.surface_soft;
        theme.colors.secondary_active = t.surface_soft;
        theme.colors.secondary_foreground = t.ink;

        theme.colors.accent = t.lacquer_soft;
        theme.colors.accent_foreground = t.lacquer;

        theme.colors.sidebar = t.surface_soft;
        theme.colors.sidebar_foreground = t.ink;
        theme.colors.sidebar_border = t.rule;
        theme.colors.sidebar_accent = t.lacquer_soft;
        theme.colors.sidebar_accent_foreground = t.lacquer;
        theme.colors.sidebar_primary = t.lacquer;
        theme.colors.sidebar_primary_foreground = t.on_lacquer;

        theme.colors.title_bar = t.paper;
        theme.colors.title_bar_border = t.rule;

        theme.colors.list = t.surface;
        theme.colors.list_even = t.paper;
        theme.colors.list_hover = t.surface_soft;
        theme.colors.list_active = t.lacquer_soft;
        theme.colors.list_active_border = t.lacquer;

        theme.colors.popover = t.surface;
        theme.colors.popover_foreground = t.ink;

        theme.colors.danger = t.danger;
        theme.colors.danger_foreground = t.on_lacquer;
    });
    Theme::sync_base(cx);
}
