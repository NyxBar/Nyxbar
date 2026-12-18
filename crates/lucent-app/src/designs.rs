//! Design modes: one click sets the whole look (theme, arrangement, tiles, indicators…). Every value stays free to
//! change afterwards in Settings; the mode only remembers which set was applied last.

use lucent_core::storage::settings::Settings;

use crate::widgets::{Item, Span};

pub const IDS: [&str; 18] = ["arena", "rgb", "stealth", "winglass", "night", "pearl", "nyxbar", "win11-dark", "win11-light", "win10", "dock", "tiles", "pill", "minimal", "neon", "paper", "graphite", "adaptive"];

/// The modes the Design tab offers: the first six under « Прості налаштування ».
pub fn shown(s: &lucent_core::storage::settings::Settings) -> &'static [&'static str] {
    if s.simple_settings { &IDS[..6] } else { &IDS }
}

/// The modes that stand in for the Windows taskbar.
pub fn is_windows(id: &str) -> bool {
    matches!(id, "win11-dark" | "win11-light" | "win10")
}

/// The modes that come with widgets of their own (`stock_layout`); every other mode shares the user's.
pub fn has_layout(id: &str) -> bool {
    is_windows(id) || matches!(id, "winglass" | "night" | "pearl" | "arena" | "rgb" | "stealth")
}

/// (Ukrainian, Russian, English).
pub fn name(id: &str) -> [&'static str; 3] {
    match id {
        "win11-dark" => ["Windows 11, темна", "Windows 11, тёмная", "Windows 11, dark"],
        "win11-light" => ["Windows 11, світла", "Windows 11, светлая", "Windows 11, light"],
        "win10" => ["Windows 10", "Windows 10", "Windows 10"],
        "arena" => ["Арена", "Арена", "Arena"],
        "rgb" => ["RGB", "RGB", "RGB"],
        "stealth" => ["Стелс", "Стелс", "Stealth"],
        "winglass" => ["WinGlass", "WinGlass", "WinGlass"],
        "night" => ["Північ", "Полночь", "Midnight"],
        "pearl" => ["Перлина", "Жемчуг", "Pearl"],
        "dock" => ["Док", "Док", "Dock"],
        "tiles" => ["Скляні плитки", "Стеклянные плитки", "Glass tiles"],
        "pill" => ["Капсула", "Капсула", "Pill"],
        "minimal" => ["Мінімум", "Минимум", "Minimal"],
        "neon" => ["Неон", "Неон", "Neon"],
        "paper" => ["Світла", "Светлая", "Paper"],
        "graphite" => ["Графіт", "Графит", "Graphite"],
        "adaptive" => ["Адаптивна", "Адаптивная", "Adaptive"],
        _ => ["Nyxbar", "Nyxbar", "Nyxbar"],
    }
}

struct Look {
    theme: &'static str,
    accent: &'static str,
    size: &'static str,
    /// « Pleine largeur », adaptive, arrangement.
    full: bool,
    adaptive: bool,
    align: &'static str,
    radius: f64,
    offset: f64,
    shape: &'static str,
    fill: &'static str,
    indicator: &'static str,
    tiles: &'static str,
    icons: f64,
    magnify: bool,
    bulge: bool,
    outline: bool,
    windows_logo: bool,
    font: &'static str,
    /// Tiles up to the rim (`dense_tiles`), Start as a plain tile (`start_plain`), widgets before Start (`start_slot`).
    dense: bool,
    plain: bool,
    slot: u32,
    /// The rainbow rim, and the logo the mode puts on Start (« » keeps the user's).
    rgb: bool,
    logo: &'static str,
}

const GLASS: Look = Look {
    theme: "liquid-glass",
    accent: "#0A84FF",
    size: "medium",
    full: false,
    adaptive: false,
    align: "packed",
    radius: 22.0,
    offset: 10.0,
    shape: "auto",
    fill: "theme",
    indicator: "glow",
    tiles: "none",
    icons: 1.0,
    magnify: true,
    bulge: true,
    outline: true,
    windows_logo: false,
    font: "Inter",
    dense: false,
    plain: false,
    slot: 0,
    rgb: false,
    logo: "",
};

/// The Windows 11 taskbar: 48 px, square, 24 px icons, a 4 px hover tile, a short line under the running apps.
const WINDOWS: Look = Look {
    theme: "win11-dark",
    accent: "#4CC2FF",
    full: true,
    align: "center",
    radius: 8.0,
    offset: 0.0,
    shape: "square",
    fill: "none",
    indicator: "line",
    icons: 0.8,
    magnify: false,
    bulge: false,
    windows_logo: true,
    font: "Segoe UI",
    ..GLASS
};

/// The gamer glass: as dark as glass gets.
const VOID: Look = Look { theme: "void-glass", radius: 16.0, indicator: "dot", bulge: false, dense: true, plain: true, slot: 2, ..GLASS };

const NIGHT: Look = Look { theme: "night-glass", radius: 16.0, indicator: "dot", bulge: false, dense: true, plain: true, slot: 2, ..GLASS };

fn look(id: &str) -> Look {
    match id {
        "win11-dark" => WINDOWS,
        "win11-light" => Look { theme: "win11-light", accent: "#005FB8", ..WINDOWS },
        "win10" => Look { theme: "win10", accent: "#76B9ED", size: "compact", align: "left", indicator: "wide", icons: 1.0, ..WINDOWS },
        // The gamer modes: dark glass, the hardware in figures, games and chats beside the apps.
        "arena" => Look { accent: "#FF2D4B", logo: "eye", slot: 0, ..VOID },
        "rgb" => Look { accent: "#22E1FF", rgb: true, logo: "crosshair", slot: 2, ..VOID },
        "stealth" => Look { accent: "#39FF6A", logo: "bolt", radius: 10.0, shape: "soft", indicator: "line", slot: 0, ..VOID },
        // The bar of WinGlass, as Lucent was first called: crystal glass, hairline tiles, Segoe UI, a plain Start tile.
        "winglass" => Look { radius: 24.0, plain: true, font: "Segoe UI", ..GLASS },
        // A dense strip of full-height tiles, figures first.
        "night" => NIGHT,
        "pearl" => Look { theme: "pearl-glass", ..NIGHT },
        "dock" => Look { size: "large", radius: 26.0, fill: "none", indicator: "dot", ..GLASS },
        "tiles" => Look { size: "large", radius: 24.0, tiles: "glass", icons: 0.82, indicator: "dot", ..GLASS },
        "pill" => Look { theme: "graphite", radius: 34.0, shape: "pill", fill: "solid", indicator: "dot", ..GLASS },
        "minimal" => Look { theme: "transparent", fill: "none", indicator: "dot", outline: false, bulge: false, ..GLASS },
        "neon" => Look { theme: "black", accent: "#B14CFF", fill: "outline", shape: "soft", tiles: "accent", icons: 0.82, ..GLASS },
        "paper" => Look { theme: "frost", accent: "#0A84FF", shape: "soft", indicator: "line", bulge: false, ..GLASS },
        "graphite" => Look { theme: "graphite", accent: "#FF9F0A", shape: "soft", fill: "solid", indicator: "line", magnify: false, radius: 14.0, ..GLASS },
        "adaptive" => Look { theme: "matte-glass", adaptive: true, ..GLASS },
        _ => GLASS,
    }
}

/// Put design `id` on `s`. What belongs to the user (widgets, language, automations, wallpaper) is left alone.
pub fn apply(s: &mut Settings, id: &str) {
    if !IDS.contains(&id) {
        return;
    }
    let l = look(id);
    if has_layout(&s.design) || has_layout(id) {
        s.start_slot = l.slot;
    }
    if is_windows(&s.design) && !is_windows(id) {
        // Back to a floating bar: windows use the whole screen again.
        s.window_overlap = "float".into();
    }
    if s.legacy_mode {
        // The kept look would come back over this one later.
        s.legacy_mode = false;
        s.legacy_backup.clear();
    }
    s.design = id.into();
    s.theme = l.theme.into();
    s.accent = l.accent.into();
    s.size = l.size.into();
    s.full_width = l.full;
    s.adaptive_bar = l.adaptive;
    s.bar_align = l.align.into();
    s.dock_radius = l.radius;
    s.dock_offset = l.offset;
    s.button_shape = l.shape.into();
    s.button_fill = l.fill.into();
    s.indicator_style = l.indicator.into();
    s.icon_tiles = l.tiles.into();
    s.icon_scale = l.icons;
    s.icon_magnify = l.magnify;
    s.glass_bulge = l.bulge;
    s.bar_outline = l.outline;
    s.dense_tiles = l.dense;
    s.start_plain = l.plain;
    s.rgb_rim = l.rgb;
    if !l.logo.is_empty() {
        s.logo = l.logo.into();
    }
    s.start_button_windows_logo = l.windows_logo;
    s.font = l.font.into();
    s.bar_text = String::new();
    s.clear_mode = false;
    s.glass_tint = "clear".into();
    s.glass_frost_level = 0.2;
    s.glass_refraction = 1.0;
    s.start_button_round = false;
    if l.windows_logo {
        s.start_button_image_path = None;
        s.start_button_width = 1.0;
        s.position = "bottom".into();
        s.dock_snap = true;
        s.auto_hide_dock = false;
        // Maximized windows stop above the taskbar, as they do with the real one.
        s.window_overlap = "reserve".into();
    }
}

/// The widgets a mode starts with; None: the user's own.
pub fn stock_layout(id: &str) -> Option<Vec<Item>> {
    let items: &[(&str, Span)] = match id {
        _ if is_windows(id) => return Some(windows_layout()),
        "arena" => &[("apps", Span::Auto), ("games", Span::Two), ("gpu", Span::One), ("cpu-temp", Span::One), ("hidden-tray", Span::Auto), ("control-center", Span::One), ("clock", Span::One)],
        "rgb" => &[("media", Span::Two), ("games", Span::Two), ("apps", Span::Auto), ("pulse", Span::Two), ("gpu", Span::One), ("chats", Span::Two), ("hidden-tray", Span::Auto), ("control-center", Span::One), ("clock-weather", Span::One)],
        "stealth" => &[("apps", Span::Auto), ("media", Span::Two), ("network", Span::Two), ("gpu", Span::One), ("cpu-temp", Span::One), ("hidden-tray", Span::Auto), ("control-center", Span::One), ("clock", Span::One)],
        "winglass" => &[("apps", Span::Auto), ("media", Span::Two), ("claude", Span::Two), ("calendar", Span::Two), ("weather", Span::Two), ("hidden-tray", Span::Auto), ("control-center", Span::One), ("clock", Span::One)],
        "night" | "pearl" => &[("media", Span::Two), ("pomodoro", Span::Two), ("apps", Span::Auto), ("screen-time", Span::Two), ("ai-limits", Span::Two), ("hidden-tray", Span::Auto), ("control-center", Span::One), ("clock-weather", Span::One)],
        _ => return None,
    };
    Some(items.iter().map(|&(w, span)| Item { instance: format!("{id}-{w}"), widget: w.into(), span }).collect())
}

/// What the Windows taskbar shows: search, the apps, then the tray, the input language, the quick settings, the clock
/// and the notifications.
pub fn windows_layout() -> Vec<Item> {
    [("win-search", "search", Span::Two), ("win-apps", "apps", Span::Auto), ("win-tray", "hidden-tray", Span::Auto), ("win-keyboard", "keyboard", Span::One), ("win-control", "control-center", Span::One), ("win-clock", "clock", Span::One), ("win-notifications", "notifications", Span::One)]
        .into_iter()
        .map(|(instance, widget, span)| Item { instance: instance.into(), widget: widget.into(), span })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_is_a_valid_set_of_settings() {
        for id in IDS {
            let mut s = Settings { language: "uk".into(), wallpaper_on: true, ..Settings::default() };
            apply(&mut s, id);
            assert_eq!(s.design, id);
            // Loading corrects any value it does not know: none may change.
            let json = serde_json::to_string(&s).unwrap();
            let (back, _) = Settings::parse(&json);
            assert_eq!(serde_json::to_string(&back).unwrap(), json, "{id}");
            assert!(s.wallpaper_on && s.language == "uk", "what is not the look stays");
            assert_eq!(is_windows(id), s.spread(), "{id}");
            assert!(lucent_render::FONTS.contains(&s.font.as_str()));
        }
        let before = Settings::default();
        let mut s = before.clone();
        apply(&mut s, "nope");
        assert_eq!(s.theme, before.theme);
    }

    #[test]
    fn the_layouts_only_name_known_widgets() {
        for id in IDS {
            let items = stock_layout(id);
            assert_eq!(items.is_some(), has_layout(id), "{id}");
            let Some(items) = items else { continue };
            let json = crate::widgets::layout_json(&items);
            assert_eq!(crate::widgets::layout(Some(&json), &[]), items, "{id}");
            let mut s = Settings::default();
            apply(&mut s, id);
            assert!((s.start_slot as usize) < items.len() && (s.start_slot == 0 || items[s.start_slot as usize].widget == "apps"), "{id}");
        }
    }
}
