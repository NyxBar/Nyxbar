//! SettingsModal: Lucent's settings in a glass Panel of its own, opened from the dock menu, the Start menu
//! (« Paramètres Lucent ») or `--open-settings`. A sidebar (smart search over every setting, in the current language
//! and English, then the ten tabs) beside a scrolled pane of sections. Every change is saved at once and reaches every
//! dock live (main.rs `apply_settings`): theme, size, language with its right-to-left flip, glass, modules.
//!
//! Text fields commit on Enter, Tab or a click elsewhere; Escape drops the edit first, a second Escape closes. Keys
//! go straight to the DPAPI store (`Act::Secret`) and are never shown back.
//!
//! Every row comes from one table (`table`): drawn, searched and jumped to from the same entries.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use lucent_core::graphics;
use lucent_core::i18n::{Lang, Text, tr as native, ui as tr, ui_dyn, ui_fill};
use lucent_core::providers::prayer_times;
use lucent_core::storage::settings::{MAX_BAR_EXTRA, MAX_BAR_HEIGHT, MAX_TRAY_ICON_SIZE, MIN_BAR_HEIGHT, MIN_TRAY_ICON_SIZE, Settings, WorldClock};
use lucent_render::{Gpu, Quad, Rgba};
use windows::Win32::Foundation::RECT;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use crate::panel::{Frame, Panel, Style};
use crate::picker;
use crate::ui::paint::Align;
use crate::ui::theme::{self, with_alpha};
use crate::widgets::data::{list, num, text};
use crate::widgets::format;
use crate::widgets::caret::Caret;
use crate::widgets::ui::{KeyIn, Ui, glyph, inside};
use crate::widgets::{Act, Data, Item, Need};

const W: f32 = 1000.0;
const H: f32 = 680.0;
const RADIUS: f32 = 26.0;
const EDGE: f32 = 18.0;
const SIDE: f32 = 232.0;
/// Padding inside a section card.
const INSET: f32 = 16.0;
const CARD_R: f32 = 16.0;
const PILL_H: f32 = 28.0;
const FIELD_H: f32 = 32.0;
/// `Ui::scroll` ids: the pane, the search results.
const PANE: u64 = 10;
const RESULTS: u64 = 11;
/// A search jump outlines its row this long.
const FLASH: Duration = Duration::from_millis(1400);
/// City / mosque search starts this long after the last key.
const DEBOUNCE: Duration = Duration::from_millis(300);

/// The project Nyxbar is built on (MIT).
pub const GITHUB_URL: &str = "https://github.com/Ayoub-Yone/Lucent-Obsidian";
/// Discord's own app icon (its installer's app.ico), an icon key like the tab icons.
pub const DISCORD_ICON: &str = "settings:discord";
const CREDITS_URL: &str = "https://github.com/Ayoub-Yone/Lucent-Obsidian/blob/main/CREDITS.md";
const THANKS_URL: &str = "https://github.com/Ayoub-Yone/Lucent-Obsidian#thanks";
/// GitHub users who reported bugs (the README's « Thanks » list).
const BUG_REPORTERS: &[&str] = &["antocaffa", "Danat3", "danielc1304", "DejaVuDarren", "dxrksin", "F1nty-tech", "gethetheh", "IMMENSE-BUILDER", "Itsdawid14", "knmaomao", "Mete682", "mitoisgrowing", "ppholl", "SifouByte", "tideter", "TotallyNotSeif", "worldwide22", "xoteqh", "zoyadzaka"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    General,
    /// Design modes, themes, tiles and the top panel.
    Design,
    Wallpaper,
    Appearance,
    /// Everything that follows the music (bulge, ambiance, lyrics, transport, volume).
    Music,
    /// Game mode and the performance switches that matter while playing.
    Gaming,
    Widgets,
    Modules,
    Calendar,
    Accounts,
    Integrations,
    Automations,
    Advanced,
    About,
}

/// The sidebar (`NAV` in SettingsModal.tsx), the report tab replaced by About (version, updates, report, credits).
const NAV: [(&str, &[Tab]); 5] = [
    ("settings.group.general", &[Tab::General]),
    ("settings.group.appearance", &[Tab::Design, Tab::Wallpaper, Tab::Appearance, Tab::Music, Tab::Gaming]),
    ("settings.group.widgets", &[Tab::Widgets, Tab::Modules, Tab::Calendar]),
    ("settings.group.integrations", &[Tab::Accounts, Tab::Integrations]),
    ("settings.group.system", &[Tab::Automations, Tab::Advanced, Tab::About]),
];

/// « Прості налаштування »: the tabs left in the sidebar.
const SIMPLE_TABS: [Tab; 7] = [Tab::General, Tab::Design, Tab::Wallpaper, Tab::Gaming, Tab::Widgets, Tab::Accounts, Tab::About];

/// The tab's icon (`assets/settings/<tab>.png`, cut from the user's render by scripts/gen_settings_icons.py), by
/// its icon-array key.
const NAV_ICONS: [(Tab, &str, &[u8]); 14] = [
    (Tab::Design, "settings:design", include_bytes!("../assets/settings/design.png")),
    (Tab::Wallpaper, "settings:wallpaper", include_bytes!("../assets/settings/wallpaper.png")),
    (Tab::General, "settings:general", include_bytes!("../assets/settings/general.png")),
    (Tab::Appearance, "settings:appearance", include_bytes!("../assets/settings/appearance.png")),
    (Tab::Music, "settings:music", include_bytes!("../assets/settings/music.png")),
    (Tab::Gaming, "settings:gaming", include_bytes!("../assets/settings/gaming.png")),
    (Tab::Widgets, "settings:widgets", include_bytes!("../assets/settings/widgets.png")),
    (Tab::Modules, "settings:modules", include_bytes!("../assets/settings/modules.png")),
    (Tab::Calendar, "settings:calendar", include_bytes!("../assets/settings/calendar.png")),
    (Tab::Accounts, "settings:accounts", include_bytes!("../assets/settings/accounts.png")),
    (Tab::Integrations, "settings:integrations", include_bytes!("../assets/settings/integrations.png")),
    (Tab::Automations, "settings:automations", include_bytes!("../assets/settings/automations.png")),
    (Tab::Advanced, "settings:advanced", include_bytes!("../assets/settings/advanced.png")),
    (Tab::About, "settings:about", include_bytes!("../assets/settings/about.png")),
];

fn nav_key(tab: Tab) -> &'static str {
    NAV_ICONS.iter().find(|i| i.0 == tab).map_or("", |i| i.1)
}

/// The PNG behind a `settings:<tab>` icon key (decoded on the icon thread).
pub fn nav_png(key: &str) -> Option<&'static [u8]> {
    if key == DISCORD_ICON {
        return Some(include_bytes!("../assets/settings/discord.png"));
    }
    NAV_ICONS.iter().find(|i| i.1 == key).map(|i| i.2)
}

/// The colour of the tab's icon tile, drawn for the frame its picture takes to load.
fn nav_tint(tab: Tab) -> [f32; 4] {
    let (r, g, b) = match tab {
        Tab::General => (0x8E, 0x8E, 0x93),
        Tab::Design => (0x5B, 0x5B, 0xF0),
        Tab::Wallpaper => (0x14, 0x9C, 0xA8),
        Tab::Appearance => (0x2C, 0x2C, 0x2E),
        Tab::Music => (0xFA, 0x2D, 0x48),
        Tab::Gaming => (0x30, 0xB4, 0x50),
        Tab::Widgets => (0x0A, 0x84, 0xFF),
        Tab::Modules => (0xAF, 0x52, 0xDE),
        Tab::Calendar => (0xFF, 0x45, 0x3A),
        Tab::Accounts => (0xFF, 0x9F, 0x0A),
        Tab::Integrations => (0x30, 0xB0, 0x50),
        Tab::Automations => (0xFF, 0x6B, 0x22),
        Tab::Advanced => (0x63, 0x66, 0x70),
        Tab::About => (0x5E, 0x9C, 0xF0),
    };
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

impl Tab {
    /// A tab by its SettingsModal id (`--open-settings appearance`).
    pub fn parse(id: &str) -> Option<Tab> {
        Some(match id {
            "general" => Tab::General,
            "design" => Tab::Design,
            "wallpaper" => Tab::Wallpaper,
            "appearance" => Tab::Appearance,
            "music" | "musique" => Tab::Music,
            "gaming" | "jeu" => Tab::Gaming,
            "widgets" => Tab::Widgets,
            "modules" => Tab::Modules,
            "calendar" => Tab::Calendar,
            "accounts" => Tab::Accounts,
            "integrations" => Tab::Integrations,
            "automations" => Tab::Automations,
            "advanced" => Tab::Advanced,
            "about" | "report" => Tab::About,
            _ => return None,
        })
    }
}

pub fn tab_label(lang: Lang, tab: Tab) -> &'static str {
    let key = match tab {
        Tab::About => return native(lang, Text::About),
        Tab::Design => return tri(lang, ["Дизайн", "Дизайн", "Design"]),
        Tab::Wallpaper => return tri(lang, ["Шпалери", "Обои", "Wallpaper"]),
        Tab::Music => return lucent_core::i18n::bi(lang, "Musique", "Music"),
        Tab::Gaming => return lucent_core::i18n::bi(lang, "Mode gaming", "Gaming"),
        Tab::General => "settings.tab.general",
        Tab::Appearance => "settings.tab.appearance",
        Tab::Widgets => "settings.tab.widgets",
        Tab::Modules => "settings.tab.modules",
        Tab::Calendar => "settings.tab.calendar",
        Tab::Accounts => "settings.tab.accounts",
        Tab::Integrations => "settings.tab.integrations",
        Tab::Automations => "settings.tab.automations",
        Tab::Advanced => "settings.tab.advanced",
    };
    tr(lang, key)
}

// ---------------------------------------------------------------- the table

#[derive(Clone, Copy, Debug)]
enum Label {
    Key(&'static str),
    Native(Text),
    /// Nyxbar' own rows: Ukrainian, Russian, English (every other language).
    Tri([&'static str; 3]),
    /// Inline bilingual text (French, English) for new built-in rows.
    Bi(&'static str, &'static str),
    /// Proper names (accounts, brands).
    Raw(&'static str),
    /// « Clock {n} ».
    Clock(usize),
    /// The per-screen bars section and its switch (`screens_text`).
    Screens,
    PerScreen,
    /// Hidden icons panel size (`tray_size_text`).
    TrayIconSize,
    /// The control takes the whole row.
    None,
}

/// Ukrainian, Russian, or English for every other language.
fn tri(lang: Lang, t: [&'static str; 3]) -> &'static str {
    match lang {
        Lang::Uk => t[0],
        Lang::Ru => t[1],
        _ => t[2],
    }
}

/// A hint: a dictionary key, or Nyxbar' own text as « uk|ru|en ».
fn note(lang: Lang, h: &'static str) -> &'static str {
    let mut parts = h.splitn(3, '|');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(uk), Some(ru), Some(en)) => tri(lang, [uk, ru, en]),
        _ => tr(lang, h),
    }
}

impl Label {
    fn text(self, lang: Lang) -> String {
        match self {
            Label::Key(k) => tr(lang, k).to_string(),
            Label::Native(t) => native(lang, t).to_string(),
            Label::Bi(fr, en) => lucent_core::i18n::bi(lang, fr, en).to_string(),
            Label::Tri(t) => tri(lang, t).to_string(),
            Label::Raw(s) => s.to_string(),
            Label::Clock(n) => ui_fill(lang, "settings.clockN", &[("n", &(n + 1).to_string())]),
            Label::Screens => screens_text(lang, 0).to_string(),
            Label::PerScreen => screens_text(lang, 1).to_string(),
            Label::TrayIconSize => tray_size_text(lang, 0).to_string(),
            Label::None => String::new(),
        }
    }
}

/// Hidden icons panel size: 0 label, 1 small, 2 medium, 3 large.
fn tray_size_text(lang: Lang, which: usize) -> &'static str {
    let t: [&str; 4] = match lang {
        Lang::Fr => ["Taille des icônes cachées", "Petit", "Moyen", "Grand"],
        Lang::Es => ["Tamaño de iconos ocultos", "Pequeño", "Mediano", "Grande"],
        Lang::De => ["Größe versteckter Symbole", "Klein", "Mittel", "Groß"],
        Lang::Tr => ["Gizli simge boyutu", "Küçük", "Orta", "Büyük"],
        Lang::Ar => ["حجم الأيقونات المخفية", "صغير", "متوسط", "كبير"],
        Lang::Ja => ["隠れたアイコンのサイズ", "小", "中", "大"],
        Lang::Pt => ["Tamanho dos ícones ocultos", "Pequeno", "Médio", "Grande"],
        Lang::It => ["Dimensione icone nascoste", "Piccolo", "Medio", "Grande"],
        Lang::Ru => ["Размер скрытых иконок", "Маленький", "Средний", "Большой"],
        Lang::Uk => ["Розмір прихованих іконок", "Малий", "Середній", "Великий"],
        Lang::Ko => ["숨겨진 아이콘 크기", "작게", "보통", "크게"],
        Lang::Zh => ["隐藏图标大小", "小", "中", "大"],
        Lang::Nl => ["Grootte verborgen pictogrammen", "Klein", "Normaal", "Groot"],
        Lang::Fa => ["اندازهٔ آیکون‌های مخفی", "کوچک", "متوسط", "بزرگ"],
        Lang::Pl => ["Rozmiar ukrytych ikon", "Mały", "Średni", "Duży"],
        _ => ["Hidden icons size", "Small", "Medium", "Large"],
    };
    t[which]
}

/// Per-screen bars: 0 the section, 1 the switch, 2 « All bars », 3 « Screen » (followed by its number).
fn screens_text(lang: Lang, which: usize) -> &'static str {
    let t: [&str; 4] = match lang {
        Lang::Fr => ["Barres par écran", "Une barre différente sur chaque écran", "Toutes les barres", "Écran"],
        Lang::Es => ["Barras por pantalla", "Una barra distinta en cada pantalla", "Todas las barras", "Pantalla"],
        Lang::De => ["Leisten je Bildschirm", "Eine eigene Leiste auf jedem Bildschirm", "Alle Leisten", "Bildschirm"],
        Lang::Tr => ["Ekran başına çubuklar", "Her ekranda farklı bir çubuk", "Tüm çubuklar", "Ekran"],
        Lang::Ar => ["شريط لكل شاشة", "شريط مختلف على كل شاشة", "كل الأشرطة", "الشاشة"],
        Lang::Ja => ["画面ごとのバー", "画面ごとに別のバー", "すべてのバー", "画面"],
        Lang::Pt => ["Barras por ecrã", "Uma barra diferente em cada ecrã", "Todas as barras", "Ecrã"],
        Lang::It => ["Barre per schermo", "Una barra diversa su ogni schermo", "Tutte le barre", "Schermo"],
        Lang::Ru => ["Панели по экранам", "Своя панель на каждом экране", "Все панели", "Экран"],
        Lang::Uk => ["Панелі за екранами", "Окрема панель на кожному екрані", "Усі панелі", "Екран"],
        Lang::Ko => ["화면별 바", "화면마다 다른 바", "모든 바", "화면"],
        Lang::Zh => ["每个屏幕的栏", "每个屏幕使用不同的栏", "所有栏", "屏幕"],
        Lang::Nl => ["Balken per scherm", "Een andere balk op elk scherm", "Alle balken", "Scherm"],
        Lang::Fa => ["نوار برای هر صفحه", "نواری متفاوت روی هر صفحه", "همهٔ نوارها", "صفحه"],
        Lang::Pl => ["Paski na ekran", "Inny pasek na każdym ekranie", "Wszystkie paski", "Ekran"],
        Lang::He => ["סרגל לכל מסך", "סרגל אחר בכל מסך", "כל הסרגלים", "מסך"],
        _ => ["Bars per screen", "A different bar on each screen", "All bars", "Screen"],
    };
    t[which]
}

type GetB = fn(&Settings) -> bool;
type SetB = fn(&mut Settings, bool);
type GetS = fn(&Settings) -> String;
type SetS = fn(&mut Settings, &str);
type GetF = fn(&Settings) -> f64;
type SetF = fn(&mut Settings, f64);
type Name = fn(Lang, &str) -> String;
type Dot = fn(&str) -> Rgba;
type Fmt = fn(Lang, f64) -> String;
type InfoFn = fn(&Ctx) -> String;

#[derive(Clone, Copy)]
struct Field {
    get: GetS,
    set: SetS,
    placeholder: &'static str,
}

/// What a button does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cmd {
    Picker,
    Wizard,
    Restore,
    Quit,
    ResetHistory,
    Url(&'static str),
    DataFolder,
    ExportLayout,
    ImportLayout,
    StartImage,
    UseWindowsLogo,
    ResetStartImage,
    /// A file of the user's for the wallpaper, the folder of their own, and the colours back as they were.
    WallpaperFile,
    WallpaperFolder,
    /// The wallpaper whose motionbgs.com address is in the clipboard.
    WebWallLink,
    WallpaperReset,
    /// Delete a stored secret.
    Forget(&'static str),
    /// Open the provider's official CLI sign-in (`accounts::start_login`).
    SignIn(&'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Custom {
    Modules,
    Recipes,
    Weather,
    Prayer,
    Update,
    Diagnostics,
    Launcher,
    /// The design modes as small pictures of the bar, and the live wallpapers.
    Designs,
    Wallpapers,
    /// The wallpapers of motionbgs.com, and the Start button's marks.
    WebWalls,
    Logos,
    /// « All bars · Screen 1 · Screen 2 »: which bar Appearance edits.
    Screens,
    /// Continuous pixel slider for Hidden Icons size (opens the live flyout on the dock).
    TraySize,
}

#[derive(Clone, Copy)]
enum Ctl {
    Toggle(GetB, SetB),
    /// Segmented pills (wrapped onto lines when they do not fit): stored values, their names, an optional swatch.
    Seg { values: &'static [&'static str], get: GetS, set: SetS, name: Name, dot: Option<Dot> },
    Slider { get: GetF, set: SetF, min: f64, max: f64, step: f64, fmt: Fmt },
    Text(Field),
    Pair(Field, Field),
    /// A DPAPI secret by name.
    Secret(&'static str),
    Actions(&'static [(Label, Cmd)]),
    /// An automation: its switch and « Test ».
    Rule(&'static str, GetB, SetB),
    Info(InfoFn, Option<(Label, Cmd)>),
    Custom(Custom),
}

#[derive(Clone, Copy)]
struct Row {
    tab: Tab,
    sec: usize,
    label: Label,
    hint: Option<&'static str>,
    ctl: Ctl,
    show: GetB,
}

#[derive(Clone, Copy)]
struct Sec {
    tab: Tab,
    title: Label,
    desc: Option<&'static str>,
}

struct Table {
    rows: Vec<Row>,
    secs: Vec<Sec>,
}

/// The Gaming page's first sub-tab: games and apps to start. Its other sections make the second one.
const LAUNCHER_KEY: &str = "settings.launcher";
const GAME_COLS: usize = 6;
const GAME_H: f32 = 98.0;

fn is_launcher(sec: &Sec) -> bool {
    matches!(sec.title, Label::Key(LAUNCHER_KEY))
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(build)
}

/// The row that configures a provider widget: the account's secret row when it has one (Accounts), else its field
/// or section (Integrations, Calendar). None for an id the table does not know.
pub fn setup_row(provider: &str) -> Option<usize> {
    // (secret name, or label / section marker)
    let (secret, mark): (&str, &str) = match provider {
        "claude" => ("claude_session_key", ""),
        "chatgpt" => ("chatgpt_access_token", ""),
        "gemini" => ("gemini_oauth_token", ""),
        "grok" => ("xai_management_key", ""),
        "deepseek" => ("deepseek_api_key", ""),
        "glm" => ("glm_api_key", ""),
        "stripe" => ("stripe_api_key", ""),
        "polar" => ("polar_access_token", ""),
        "dodo" => ("dodo_api_key", ""),
        "datafast" => ("datafast_api_key", ""),
        "shopify" => ("shopify_token", ""),
        "lemonsqueezy" => ("lemonsqueezy_api_key", ""),
        "paddle" => ("paddle_api_key", ""),
        "gumroad" => ("gumroad_access_token", ""),
        "plausible" => ("plausible_key", ""),
        "dub" => ("dub_api_key", ""),
        "resend" => ("resend_api_key", ""),
        "linear" => ("linear_api_key", ""),
        "supabase" => ("supabase_access_token", ""),
        "cursor" => ("cursor_session_token", ""),
        "gmail" => ("gmail_oauth_token", ""),
        "x" => ("x_bearer_token", ""),
        "youtube" => ("youtube_api_key", ""),
        "instagram" => ("instagram_access_token", ""),
        "github" => ("github_token", ""),
        "calendar" => ("ics_urls", ""),
        "antigravity" => ("", "Antigravity"),
        "tiktok" => ("", "settings.tiktokHandle"),
        "leetcode" => ("", "settings.leetcodeUser"),
        "api_counter" => ("", "settings.endpointUrl"),
        "weather" => ("", "weather.searchCity"),
        "prayer" => ("", "prayer.name"),
        _ => return None,
    };
    let t = table();
    if !secret.is_empty() {
        if let Some(i) = t.rows.iter().position(|r| matches!(r.ctl, Ctl::Secret(s) if s == secret)) {
            return Some(i);
        }
    }
    if !mark.is_empty() {
        if let Some(i) = t.rows.iter().position(|r| matches!(r.label, Label::Key(k) if k == mark)) {
            return Some(i);
        }
        // A section title (Antigravity's sign-in row, the Prayer block): its first row.
        let sec = t.secs.iter().position(|s| matches!(s.title, Label::Key(k) if k == mark) || matches!(s.title, Label::Raw(n) if n == mark))?;
        return t.rows.iter().position(|r| r.sec == sec);
    }
    None
}

/// The tab a row of the table lives on.
pub fn row_tab(i: usize) -> Option<Tab> {
    table().rows.get(i).map(|r| r.tab)
}

struct B {
    t: Table,
    tab: Tab,
}

impl B {
    fn sec(&mut self, title: Label, desc: Option<&'static str>) {
        self.t.secs.push(Sec { tab: self.tab, title, desc });
    }

    fn row(&mut self, label: Label, hint: Option<&'static str>, ctl: Ctl) -> &mut Row {
        let sec = self.t.secs.len() - 1;
        self.t.rows.push(Row { tab: self.tab, sec, label, hint, ctl, show: |_| true });
        self.t.rows.last_mut().expect("just pushed")
    }
}

fn seg(values: &'static [&'static str], get: GetS, set: SetS, name: Name) -> Ctl {
    Ctl::Seg { values, get, set, name, dot: None }
}

const DOCK_SIZE_PRESETS: &[&str] = &["xs", "compact", "medium", "large"];

fn set_dock_size_preset(settings: &mut Settings, preset: &str) {
    let extra = settings.dock_extra_height();
    settings.size = preset.into();
    settings.set_dock_extra_height(extra);
}

fn set_dock_height_from_dial(settings: &mut Settings, height: f64) {
    if let Some(preset) = DOCK_SIZE_PRESETS.iter().copied().find(|id| f64::from(theme::size(id).height) == height) {
        set_dock_size_preset(settings, preset);
    } else {
        settings.set_dock_content_height(height);
    }
}

/// Write a Hidden Icons icon size in logical pixels: snaps to `"small"`, `"medium"` (the bar's default) or `"large"`
/// when it lands on one of those presets, otherwise stores the rounded integer pixel value.
fn set_tray_icon_px(settings: &mut Settings, size: &theme::Size, px: f32) {
    let px = px.round().clamp(MIN_TRAY_ICON_SIZE as f32, MAX_TRAY_ICON_SIZE as f32);
    let default_px = crate::widgets::tray::default_icon_px(size).round();
    settings.tray_icon_size = if (px - default_px).abs() < 0.5 {
        "medium".into()
    } else if (px - crate::widgets::tray::TRAY_SMALL_PX).abs() < 0.5 {
        "small".into()
    } else if (px - crate::widgets::tray::TRAY_LARGE_PX).abs() < 0.5 {
        "large".into()
    } else {
        (px as u32).to_string()
    };
}

/// A key's text, or `fallback` when the dictionaries have no such key.
fn dk(lang: Lang, key: &str, fallback: &str) -> String {
    ui_dyn(lang, key).unwrap_or(fallback).to_string()
}

fn parse(v: &str) -> Option<f64> {
    v.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())
}

fn show_num(v: f64) -> String {
    if v == v.trunc() { format!("{v:.0}") } else { v.to_string() }
}

fn px(lang: Lang, v: f64) -> String {
    format!("{} px", format::int(lang, v))
}

/// Any colour of the spectrum as the accent: hue in degrees -> vivid `#RRGGBB` (HSV, saturation 0.85, value 1).
fn hue_hex(h: f64) -> String {
    let c = [5.0, 3.0, 1.0].map(|n: f64| {
        let k = (n + h.rem_euclid(360.0) / 60.0) % 6.0;
        let f = 1.0 - 0.85 * (k.min(4.0 - k).min(1.0)).max(0.0);
        (f * 255.0).round() as u8
    });
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// The accent's hue in degrees (210, system blue, for a colour without one).
fn accent_hue(s: &Settings) -> f64 {
    let Some([r, g, b, _]) = theme::hex(&s.accent) else { return 210.0 };
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = (max - min) as f64;
    if d < 1e-4 {
        return 210.0;
    }
    let (r, g, b) = (r as f64, g as f64, b as f64);
    let h = if max as f64 == r { ((g - b) / d).rem_euclid(6.0) } else if max as f64 == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0).round()
}

fn deg(_: Lang, v: f64) -> String {
    format!("{}°", v.round())
}

fn pct(lang: Lang, v: f64) -> String {
    format::percent(lang, v * 100.0)
}

const LANG_CODES: [&str; 17] = ["fr", "en", "es", "de", "tr", "ar", "ja", "pt", "it", "ru", "uk", "ko", "zh", "nl", "fa", "pl", "he"];

/// Each language in its own name (`LANGUAGES` in translations.ts).
fn lang_name(code: &str) -> &'static str {
    match code {
        "fr" => "Français",
        "en" => "English",
        "es" => "Español",
        "de" => "Deutsch",
        "tr" => "Türkçe",
        "ar" => "العربية",
        "ja" => "日本語",
        "pt" => "Português",
        "it" => "Italiano",
        "ru" => "Русский",
        "uk" => "Українська",
        "ko" => "한국어",
        "zh" => "简体中文",
        "nl" => "Nederlands",
        "fa" => "فارسی",
        "pl" => "Polski",
        "he" => "עברית",
        _ => "",
    }
}

const THEMES: [&str; 13] = ["liquid-glass", "matte-glass", "beige", "obsidian", "cobalt", "purple", "teal", "frost", "rose", "orange", "cerulean", "black", "transparent"];
/// The colours from before the stones, named like the new ones.
/// Nyxbar' own colours (`theme::NYXBAR_THEMES`) and the Windows ones, shown on the Design tab.
const NEW_THEMES: [&str; 22] = ["void-glass", "night-glass", "pearl-glass", "win11-dark", "win11-light", "win10", "graphite", "ink", "ocean", "forest", "emerald", "wine", "plum", "violet", "cocoa", "cherry", "sky", "mint", "lavender", "sakura", "sand", "lemon"];

fn new_theme_name(id: &str) -> [&'static str; 3] {
    match id {
        "void-glass" => ["Безодня", "Бездна", "Void glass"],
        "night-glass" => ["Нічне скло", "Ночное стекло", "Night glass"],
        "pearl-glass" => ["Перлинне скло", "Жемчужное стекло", "Pearl glass"],
        "win11-dark" => ["Windows 11 темна", "Windows 11 тёмная", "Windows 11 dark"],
        "win11-light" => ["Windows 11 світла", "Windows 11 светлая", "Windows 11 light"],
        "win10" => ["Windows 10", "Windows 10", "Windows 10"],
        "graphite" => ["Графіт", "Графит", "Graphite"],
        "ink" => ["Чорнило", "Чернила", "Ink"],
        "ocean" => ["Океан", "Океан", "Ocean"],
        "forest" => ["Ліс", "Лес", "Forest"],
        "emerald" => ["Смарагд", "Изумруд", "Emerald"],
        "wine" => ["Вино", "Вино", "Wine"],
        "plum" => ["Слива", "Слива", "Plum"],
        "violet" => ["Фіалка", "Фиалка", "Violet"],
        "cocoa" => ["Какао", "Какао", "Cocoa"],
        "cherry" => ["Вишня", "Вишня", "Cherry"],
        "sky" => ["Небо", "Небо", "Sky"],
        "mint" => ["М'ята", "Мята", "Mint"],
        "lavender" => ["Лаванда", "Лаванда", "Lavender"],
        "sakura" => ["Сакура", "Сакура", "Sakura"],
        "sand" => ["Пісок", "Песок", "Sand"],
        "lemon" => ["Лимон", "Лимон", "Lemon"],
        _ => ["", "", ""],
    }
}

/// The bar's colour as hue (0..360), saturation and lightness (0..1): the custom theme's own numbers, else measured on
/// the theme in use.
fn bar_hsl(s: &Settings) -> [f64; 3] {
    theme::custom_hsl(&s.theme).unwrap_or_else(|| {
        let c = theme::theme(&s.theme, "#0A84FF").surface;
        let (r, g, b) = (c[0] as f64, c[1] as f64, c[2] as f64);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (l, d) = ((max + min) / 2.0, max - min);
        if d < 0.02 {
            return [210.0, 0.0, l];
        }
        let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        [h * 60.0, (d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4)).min(1.0), l]
    })
}

fn set_bar_hsl(s: &mut Settings, part: usize, v: f64) {
    let mut c = bar_hsl(s);
    c[part] = v;
    s.theme = theme::custom_id(c);
}

const OLD_THEMES: [&str; 9] = ["old-beige", "old-obsidian", "old-cobalt", "old-purple", "old-teal", "old-frost", "old-rose", "old-orange", "old-cerulean"];
const TINTS: [&str; 8] = ["clear", "azure", "violet", "mint", "smoke", "rose", "amber", "ocean"];
/// shortcut: a few system accent swatches instead of the WebView's free colour input; a custom colour saved by the
/// Tauri app is kept (no swatch selected) until one is picked.
const ACCENTS: [&str; 8] = ["#0A84FF", "#5E5CE6", "#BF5AF2", "#FF375F", "#FF9F0A", "#FFD60A", "#30D158", "#64D2FF"];

/// Text colours of the bar; the first is the theme's own.
const BAR_TEXTS: [&str; 8] = ["", "#FFFFFF", "#111113", "#FFD60A", "#FF9F0A", "#FF6482", "#64D2FF", "#66D4A0"];

/// The Design tab: what the whole bar looks like, then each part of it on its own.
fn design_rows(b: &mut B) {
    use Label::Tri;
    b.tab = Tab::Design;
    b.sec(Tri(["Режим дизайну", "Режим дизайна", "Design mode"]), Some("Один клік змінює весь вигляд панелі. Ігрові режими «Арена», «RGB» і «Стелс» ставлять віджети для гри: відеокарту, температуру, пам'ять, ігри й чати. Твій набір повертається з будь-яким режимом без своїх віджетів.|Один клик меняет весь вид панели. Игровые режимы «Арена», «RGB» и «Стелс» ставят виджеты для игры: видеокарту, температуру, память, игры и чаты. Твой набор возвращается с любым режимом без своих виджетов.|One click changes the whole bar. The gamer modes Arena, RGB and Stealth bring widgets for play: graphics card, temperatures, memory, games and chats. Yours come back with any mode that has none of its own."));
    b.row(Label::None, None, Ctl::Custom(Custom::Designs));

    b.sec(Tri(["Логотип", "Логотип", "Logo"]), Some("Знак на кнопці «Пуск». Серце тут не випадково: nyxbar латиною означає «любов».|Знак на кнопке «Пуск». Сердце тут не случайно: nyxbar на латыни значит «любовь».|The mark on the Start button. The heart is no accident: nyxbar is Latin for love."));
    b.row(Label::None, None, Ctl::Custom(Custom::Logos));
    b.row(Tri(["Живий логотип", "Живой логотип", "Living logo"]), Some("Б'ється, як серце: що більше зайнятий процесор, то частіше. Від батареї завмирає.|Бьётся, как сердце: чем больше занят процессор, тем чаще. От батареи замирает.|Beats like a heart, faster the busier the processor is. Rests on battery."), Ctl::Toggle(|s| s.logo_alive, |s, v| s.logo_alive = v));
    b.row(Label::None, None, Ctl::Actions(&[(Tri(["Своя картинка або GIF…", "Своя картинка или GIF…", "Your own picture or GIF…"]), Cmd::StartImage)]));

    b.sec(Tri(["Колір панелі", "Цвет панели", "Bar colour"]), None);
    b.row(
        Tri(["Теми Nyxbar", "Темы Nyxbar", "Nyxbar themes"]),
        Some("Скляні та кам'яні теми є на вкладці Liquid Glass.|Стеклянные и каменные темы есть на вкладке Liquid Glass.|The glass and stone themes are on the Liquid Glass tab."),
        Ctl::Seg {
            values: &NEW_THEMES,
            get: |s| s.theme.clone(),
            set: |s, v| s.theme = v.into(),
            name: |l, v| tri(l, new_theme_name(v)).into(),
            dot: Some(|v| theme::theme(v, "#0A84FF").surface),
        },
    );
    let own: GetB = |s| s.theme.starts_with(theme::CUSTOM);
    b.row(
        Tri(["Свій колір панелі", "Свой цвет панели", "Your own bar colour"]),
        None,
        Ctl::Toggle(own, |s, on| {
            if on {
                let [h, sat, l] = bar_hsl(s);
                s.theme = theme::custom_id([h, sat.max(0.35), l.clamp(0.1, 0.9)]);
            } else {
                s.theme = "liquid-glass".into();
            }
        }),
    );
    b.row(Tri(["Відтінок", "Оттенок", "Hue"]), None, Ctl::Slider { get: |s| bar_hsl(s)[0].round(), set: |s, v| set_bar_hsl(s, 0, v), min: 0.0, max: 359.0, step: 1.0, fmt: deg }).show = own;
    b.row(Tri(["Насиченість", "Насыщенность", "Saturation"]), None, Ctl::Slider { get: |s| bar_hsl(s)[1], set: |s, v| set_bar_hsl(s, 1, v), min: 0.0, max: 1.0, step: 0.02, fmt: pct }).show = own;
    b.row(Tri(["Яскравість", "Яркость", "Lightness"]), None, Ctl::Slider { get: |s| bar_hsl(s)[2], set: |s, v| set_bar_hsl(s, 2, v), min: 0.04, max: 0.96, step: 0.02, fmt: pct }).show = own;

    b.sec(Tri(["Розкладка", "Раскладка", "Arrangement"]), None);
    b.row(
        Tri(["Панель", "Панель", "Bar"]),
        None,
        seg(&["floating", "full", "adaptive"], |s| (if s.adaptive_bar { "adaptive" } else if s.full_width { "full" } else { "floating" }).into(), |s, v| (s.full_width, s.adaptive_bar) = (v == "full", v == "adaptive"), |l, v| {
            tr(l, match v {
                "full" => "settings.barFull",
                "adaptive" => "settings.barAdaptive",
                _ => "settings.barFloating",
            })
            .into()
        }),
    );
    b.row(
        Tri(["Вміст панелі на всю ширину", "Содержимое панели во всю ширину", "Content of a full-width bar"]),
        Some("«По центру» як у Windows 11, «Ліворуч» як у Windows 10.|«По центру» как в Windows 11, «Слева» как в Windows 10.|« Centred » as in Windows 11, « Left » as in Windows 10."),
        seg(&["packed", "center", "left"], |s| s.bar_align.clone(), |s, v| s.bar_align = v.into(), |l, v| {
            tri(l, match v {
                "center" => ["По центру", "По центру", "Centred"],
                "left" => ["Ліворуч", "Слева", "Left"],
                _ => ["Разом", "Вместе", "Together"],
            })
            .into()
        }),
    )
    .show = |s| s.full_bar();

    b.sec(Tri(["Кнопки та іконки", "Кнопки и иконки", "Buttons and icons"]), None);
    b.row(
        Tri(["Форма кнопок", "Форма кнопок", "Button shape"]),
        None,
        seg(&["auto", "square", "soft", "pill"], |s| s.button_shape.clone(), |s, v| s.button_shape = v.into(), |l, v| {
            tri(l, match v {
                "square" => ["Прямі кути", "Прямые углы", "Square"],
                "soft" => ["Закруглені", "Скруглённые", "Rounded"],
                "pill" => ["Капсула", "Капсула", "Pill"],
                _ => ["Як панель", "Как панель", "Follow the bar"],
            })
            .into()
        }),
    );
    b.row(
        Tri(["Фон кнопок", "Фон кнопок", "Button fill"]),
        None,
        seg(&["theme", "none", "solid", "outline", "accent"], |s| s.button_fill.clone(), |s, v| s.button_fill = v.into(), |l, v| {
            tri(l, match v {
                "none" => ["Лише під курсором", "Только под курсором", "Under the cursor only"],
                "solid" => ["Суцільний", "Сплошной", "Solid"],
                "outline" => ["Контур", "Контур", "Outline"],
                "accent" => ["Акцент", "Акцент", "Accent"],
                _ => ["З теми", "Из темы", "From the theme"],
            })
            .into()
        }),
    );
    b.row(
        Tri(["Позначка запущеної програми", "Метка запущенной программы", "Running app mark"]),
        None,
        seg(&["glow", "line", "wide", "dot", "none"], |s| s.indicator_style.clone(), |s, v| s.indicator_style = v.into(), |l, v| {
            tri(l, match v {
                "line" => ["Риска (Windows 11)", "Черта (Windows 11)", "Line (Windows 11)"],
                "wide" => ["На всю кнопку (Windows 10)", "На всю кнопку (Windows 10)", "Full width (Windows 10)"],
                "dot" => ["Крапка", "Точка", "Dot"],
                "none" => ["Немає", "Нет", "None"],
                _ => ["Сяйво", "Сияние", "Glow"],
            })
            .into()
        }),
    );
    b.row(
        Tri(["Плитки під іконками", "Плитки под иконками", "Tiles behind icons"]),
        None,
        seg(&["none", "glass", "solid", "accent"], |s| s.icon_tiles.clone(), |s, v| s.icon_tiles = v.into(), |l, v| {
            tri(l, match v {
                "glass" => ["Скло", "Стекло", "Glass"],
                "solid" => ["Суцільні", "Сплошные", "Solid"],
                "accent" => ["Акцент", "Акцент", "Accent"],
                _ => ["Немає", "Нет", "None"],
            })
            .into()
        }),
    );
    b.row(Tri(["Підсвітка краю", "Подсветка края", "Rim light"]), Some("«Від екрана»: край панелі світиться кольорами гри чи фільму на екрані. «RGB»: веселка. Від батареї вимикається.|«От экрана»: край панели светится цветами игры или фильма на экране. «RGB»: радуга. От батареи выключается.|«From screen»: the bar's edge glows with the colours of the game or film on screen. «RGB»: a rainbow. Off on battery."), seg(
            &["off", "rgb", "screen"],
            |s| (if s.screen_glow { "screen" } else if s.rgb_rim { "rgb" } else { "off" }).to_string(),
            |s, v| {
                s.screen_glow = v == "screen";
                s.rgb_rim = v == "rgb";
            },
            |lang, v| tri(lang, match v {
                "screen" => ["Від екрана", "От экрана", "From screen"],
                "rgb" => ["RGB", "RGB", "RGB"],
                _ => ["Вимк.", "Выкл.", "Off"],
            }).into(),
        ));
    b.row(Tri(["Щільні плитки", "Плотные плитки", "Dense tiles"]), Some("Віджети на всю висоту панелі, майже без проміжків.|Виджеты на всю высоту панели, почти без промежутков.|Widgets as tall as the bar, hardly a gap between them."), Ctl::Toggle(|s| s.dense_tiles, |s, v| s.dense_tiles = v));
    b.row(Tri(["Проста кнопка «Пуск»", "Простая кнопка «Пуск»", "Plain Start button"]), Some("Плитка, як у віджетів, замість скляного каменя.|Плитка, как у виджетов, вместо стеклянного камня.|A tile like the widgets' instead of the glass stone."), Ctl::Toggle(|s| s.start_plain, |s, v| s.start_plain = v));
    b.row(Tri(["Розмір іконок", "Размер иконок", "Icon size"]), None, Ctl::Slider { get: |s| s.icon_scale, set: |s, v| s.icon_scale = v, min: 0.6, max: 1.2, step: 0.02, fmt: pct });

    b.sec(Tri(["Верхня панель", "Верхняя панель", "Top panel"]), Some("Друга панель біля верхнього краю головного екрана: музика, годинник, система.|Вторая панель у верхнего края главного экрана: музыка, часы, система.|A second panel on the upper edge of the main screen: music, clock, system."));
    b.row(
        Tri(["Показувати", "Показывать", "Show"]),
        Some("«Ховається»: виїжджає, коли підвести курсор до верхнього краю. Якщо сама панель стоїть зверху, ця вимкнена.|«Прячется»: выезжает, когда подвести курсор к верхнему краю. Если сама панель стоит сверху, эта выключена.|« Hides »: slides in when the cursor touches the upper edge. Off while the bar itself is at the top."),
        seg(&["off", "auto", "always"], |s| s.top_bar.clone(), |s, v| s.top_bar = v.into(), |l, v| {
            tri(l, match v {
                "auto" => ["Ховається", "Прячется", "Hides"],
                "always" => ["Завжди", "Всегда", "Always"],
                _ => ["Вимкнено", "Выключено", "Turned off"],
            })
            .into()
        }),
    );
    let top: GetB = |s| s.top_bar != "off";
    b.row(
        Tri(["Вигляд", "Вид", "Look"]),
        None,
        seg(&["floating", "full"], |s| s.top_bar_shape.clone(), |s, v| s.top_bar_shape = v.into(), |l, v| tri(l, if v == "full" { ["На всю ширину", "Во всю ширину", "Full width"] } else { ["Капсула", "Капсула", "Capsule"] }).into()),
    )
    .show = top;
    b.row(Tri(["Музика", "Музыка", "Music"]), None, Ctl::Toggle(|s| s.top_bar_media, |s, v| s.top_bar_media = v)).show = top;
    b.row(Tri(["Процесор і пам'ять", "Процессор и память", "Processor and memory"]), None, Ctl::Toggle(|s| s.top_bar_system, |s, v| s.top_bar_system = v)).show = top;
    b.row(Tri(["Звук, мережа, батарея", "Звук, сеть, батарея", "Sound, network, battery"]), None, Ctl::Toggle(|s| s.top_bar_status, |s, v| s.top_bar_status = v)).show = top;
}

/// The Wallpaper tab.
fn wallpaper_rows(b: &mut B) {
    use Label::Tri;
    b.tab = Tab::Wallpaper;
    let on: GetB = |s| s.wallpaper_on;
    b.sec(Tri(["Живі шпалери", "Живые обои", "Live wallpaper"]), None);
    b.row(Tri(["Увімкнути", "Включить", "Turn on"]), Some("Малюються під значками робочого столу. Коли вимкнеш, повернуться звичайні шпалери Windows.|Рисуются под значками рабочего стола. Когда выключишь, вернутся обычные обои Windows.|Drawn under the desktop icons. Windows' own wallpaper comes back when this is off."), Ctl::Toggle(on, |s, v| s.wallpaper_on = v));
    b.row(
        Tri(["З сайту motionbgs.com", "С сайта motionbgs.com", "From motionbgs.com"]),
        Some("Клацни: Nyxbar завантажить відео з сайту в теку шпалер і поставить його. Права на відео лишаються в їхніх авторів, у програму ці файли не вкладено.|Нажми: Nyxbar скачает видео с сайта в папку обоев и поставит его. Права на видео остаются у их авторов, в программу эти файлы не вложены.|Click one: Nyxbar downloads the video from the site into the wallpaper folder and puts it on. The videos stay their authors' own; none of these files ship with Nyxbar."),
        Ctl::Custom(Custom::WebWalls),
    );
    b.row(
        Tri(["Будь-які інші з цього сайту", "Любые другие с этого сайта", "Any other from that site"]),
        Some("Скопіюй адресу сторінки шпалер у браузері й натисни «Вставити посилання».|Скопируй адрес страницы обоев в браузере и нажми «Вставить ссылку».|Copy the address of a wallpaper's page in the browser, then press « Paste the link »."),
        Ctl::Actions(&[(Tri(["Відкрити сайт", "Открыть сайт", "Open the site"]), Cmd::Url("https://motionbgs.com/")), (Tri(["Вставити посилання", "Вставить ссылку", "Paste the link"]), Cmd::WebWallLink)]),
    );
    b.row(Tri(["Сцени", "Сцены", "Scenes"]), Some("Клацни, щоб поставити. «Пульс» і «Спектр» рухаються під музику, «Комета», «Ставок», «Феєрверк» і «Точки» реагують на мишу.|Нажми, чтобы поставить. «Пульс» и «Спектр» двигаются под музыку, «Комета», «Пруд», «Фейерверк» и «Точки» реагируют на мышь.|Click one to use it. Pulse and Spectrum move with the music; Comet, Pond, Fireworks and Dots follow the mouse."), Ctl::Custom(Custom::Wallpapers));
    b.sec(Tri(["Свої шпалери", "Свои обои", "Your own"]), Some("Відео MP4 і WebM, GIF, картинки, сцени .wgsl. Усе, що покладеш у теку шпалер, з'явиться в списку вище.|Видео MP4 и WebM, GIF, картинки, сцены .wgsl. Всё, что положишь в папку обоев, появится в списке выше.|MP4 and WebM videos, GIFs, pictures, .wgsl scenes. Whatever you put in the wallpaper folder shows up in the list above."));
    b.row(Label::None, None, Ctl::Actions(&[(Tri(["Вибрати файл…", "Выбрать файл…", "Choose a file…"]), Cmd::WallpaperFile), (Tri(["Відкрити теку шпалер", "Открыть папку обоев", "Open the wallpaper folder"]), Cmd::WallpaperFolder)]));
    b.row(
        Tri(["Знайти в інтернеті", "Найти в интернете", "Find on the web"]),
        Some("Відкриється пошук живих шпалер у браузері. Збережи файл і вибери його кнопкою вище.|Откроется поиск живых обоев в браузере. Сохрани файл и выбери его кнопкой выше.|Opens a search for live wallpapers in the browser. Save a file, then choose it with the button above."),
        Ctl::Actions(&[
            (Tri(["Pinterest", "Pinterest", "Pinterest"]), Cmd::Url("https://www.pinterest.com/search/pins/?q=anime%20live%20wallpaper%20desktop")),
            (Tri(["Pexels", "Pexels", "Pexels"]), Cmd::Url("https://www.pexels.com/search/videos/loop%20background/")),
            (Tri(["Pixabay", "Pixabay", "Pixabay"]), Cmd::Url("https://pixabay.com/videos/search/anime%20loop/")),
        ]),
    );
    let file: GetB = |s| s.wallpaper_scene == "file";
    b.row(
        Tri(["Як вписати", "Как вписать", "Fit"]),
        None,
        seg(&["cover", "contain", "stretch"], |s| s.wallpaper_fit.clone(), |s, v| s.wallpaper_fit = v.into(), |l, v| {
            tri(l, match v {
                "contain" => ["Повністю", "Полностью", "Whole picture"],
                "stretch" => ["Розтягнути", "Растянуть", "Stretched"],
                _ => ["Заповнити", "Заполнить", "Fill"],
            })
            .into()
        }),
    )
    .show = file;
    b.row(Tri(["Оживити картинку", "Оживить картинку", "Bring a picture to life"]), Some("Нерухома картинка повільно пливе по колу, без стику.|Неподвижная картинка медленно плывёт по кругу, без стыка.|A still picture drifts slowly round, with no seam."), Ctl::Toggle(|s| s.wallpaper_drift, |s, v| s.wallpaper_drift = v)).show = file;
    b.row(
        Tri(["Поверх картинки", "Поверх картинки", "In front of it"]),
        Some("Для картинок і GIF.|Для картинок и GIF.|For pictures and GIFs."),
        seg(&["none", "petals", "snow", "rain", "sparks", "leaves"], |s| s.wallpaper_effect.clone(), |s, v| s.wallpaper_effect = v.into(), |l, v| {
            tri(l, match v {
                "petals" => ["Пелюстки", "Лепестки", "Petals"],
                "snow" => ["Сніг", "Снег", "Snow"],
                "rain" => ["Дощ", "Дождь", "Rain"],
                "sparks" => ["Іскри", "Искры", "Sparks"],
                "leaves" => ["Листя", "Листья", "Leaves"],
                _ => ["Нічого", "Ничего", "Nothing"],
            })
            .into()
        }),
    )
    .show = file;
    b.row(Tri(["Згладити стик відео", "Сгладить стык видео", "Smooth a video's loop"]), Some("Кінець плавно переходить у початок. Вмикай, якщо відео помітно стрибає; готовим циклічним шпалерам це не потрібно. GIF згладжується сам.|Конец плавно переходит в начало. Включай, если видео заметно прыгает; готовым цикличным обоям это не нужно. GIF сглаживается сам.|The end melts into the beginning. Turn it on when a video visibly jumps; ready-made loops do not need it. GIFs are smoothed on their own."), Ctl::Toggle(|s| s.wallpaper_blend, |s, v| s.wallpaper_blend = v)).show = file;
    b.row(Tri(["Гучність відео", "Громкость видео", "Video volume"]), None, Ctl::Slider { get: |s| s.wallpaper_volume, set: |s, v| s.wallpaper_volume = v, min: 0.0, max: 1.0, step: 0.05, fmt: pct }).show = file;

    b.sec(Tri(["Колір і рух", "Цвет и движение", "Colour and motion"]), Some("Колір діє на сцени та картинки. Для відео працює лише швидкість.|Цвет действует на сцены и картинки. Для видео работает только скорость.|Colours apply to scenes and pictures; a video only follows the speed."));
    b.row(Tri(["Швидкість", "Скорость", "Speed"]), None, Ctl::Slider { get: |s| s.wallpaper_speed, set: |s, v| s.wallpaper_speed = v, min: 0.0, max: 3.0, step: 0.1, fmt: |l, v| format!("×{}", format::max_decimal(l, v, 1)) });
    b.row(Tri(["Зсув відтінку", "Сдвиг оттенка", "Hue shift"]), None, Ctl::Slider { get: |s| s.wallpaper_hue, set: |s, v| s.wallpaper_hue = v, min: -180.0, max: 180.0, step: 5.0, fmt: deg });
    b.row(Tri(["Насиченість", "Насыщенность", "Saturation"]), None, Ctl::Slider { get: |s| s.wallpaper_saturation, set: |s, v| s.wallpaper_saturation = v, min: 0.0, max: 2.0, step: 0.05, fmt: pct });
    b.row(Tri(["Яскравість", "Яркость", "Brightness"]), None, Ctl::Slider { get: |s| s.wallpaper_brightness, set: |s, v| s.wallpaper_brightness = v, min: 0.2, max: 1.5, step: 0.05, fmt: pct });
    b.row(Label::None, None, Ctl::Actions(&[(Tri(["Скинути колір і швидкість", "Сбросить цвет и скорость", "Reset colour and speed"]), Cmd::WallpaperReset)]));
    b.row(Tri(["Реагувати на мишу", "Реагировать на мышь", "Follow the mouse"]), None, Ctl::Toggle(|s| s.wallpaper_mouse, |s, v| s.wallpaper_mouse = v));
    b.row(
        Tri(["Міняти сцену", "Менять сцену", "Change scene"]),
        None,
        seg(&["0", "5", "15", "30", "60"], |s| s.wallpaper_rotate.to_string(), |s, v| s.wallpaper_rotate = v.parse().unwrap_or(0), |l, v| if v == "0" { tri(l, ["Ніколи", "Никогда", "Never"]).into() } else { format!("{v} {}", tri(l, ["хв", "мин", "min"])) }),
    );

    b.sec(Tri(["Навантаження", "Нагрузка", "Performance"]), None);
    b.row(Tri(["Кадрів на секунду", "Кадров в секунду", "Frames per second"]), None, seg(&["15", "24", "30", "60"], |s| s.wallpaper_fps.to_string(), |s, v| s.wallpaper_fps = v.parse().unwrap_or(30), |_, v| v.into()));
    b.row(
        Tri(["Чіткість сцен", "Чёткость сцен", "Scene detail"]),
        Some("Менше навантажує відеокарту. Для ноутбука вистачить 50–75 %.|Меньше нагружает видеокарту. Для ноутбука хватит 50–75 %.|Lower is lighter on the graphics card: 50–75% is plenty for a laptop."),
        seg(&["0.5", "0.75", "1"], |s| (if s.wallpaper_quality < 0.6 { "0.5" } else if s.wallpaper_quality < 0.9 { "0.75" } else { "1" }).into(), |s, v| s.wallpaper_quality = v.parse().unwrap_or(0.75), |l, v| format::percent(l, v.parse::<f64>().unwrap_or(1.0) * 100.0)),
    );
    b.row(
        Tri(["Зупиняти", "Останавливать", "Pause"]),
        None,
        seg(&["fullscreen", "maximized", "never"], |s| s.wallpaper_pause.clone(), |s, v| s.wallpaper_pause = v.into(), |l, v| {
            tri(l, match v {
                "maximized" => ["Під розгорнутим вікном", "Под развёрнутым окном", "Behind a maximized window"],
                "never" => ["Ніколи", "Никогда", "Never"],
                _ => ["У повноекранних іграх", "В полноэкранных играх", "In fullscreen games"],
            })
            .into()
        }),
    );
    b.row(Tri(["Пауза на батареї", "Пауза на батарее", "Pause on battery"]), None, Ctl::Toggle(|s| s.wallpaper_battery_pause, |s, v| s.wallpaper_battery_pause = v));
    b.row(Tri(["На всіх екранах", "На всех экранах", "On every screen"]), None, Ctl::Toggle(|s| s.wallpaper_all_screens, |s, v| s.wallpaper_all_screens = v));
}

/// « Mode Legacy » on: keep the current look, then put the original Lucent one (WinGlass / Lucent 2.x defaults: Segoe UI,
/// clear liquid glass at 0.2 frost, refraction 1, bulge, medium bar, no Clear mode). Off: the kept look comes back.
pub(crate) fn set_legacy(s: &mut Settings, on: bool) {
    if on == s.legacy_mode {
        return;
    }
    if on {
        s.legacy_backup = serde_json::json!({
            "font": s.font, "theme": s.theme, "size": s.size, "frost": s.glass_frost_level, "refraction": s.glass_refraction,
            "tint": s.glass_tint, "bulge": s.glass_bulge, "clear": s.clear_mode,
        })
        .to_string();
        s.font = "Segoe UI".into();
        s.theme = "liquid-glass".into();
        s.size = "medium".into();
        s.glass_frost_level = 0.2;
        s.glass_refraction = 1.0;
        s.glass_tint = "clear".into();
        s.glass_bulge = true;
        s.clear_mode = false;
    } else if let Ok(b) = serde_json::from_str::<serde_json::Value>(&s.legacy_backup) {
        let t = |k: &str| b.get(k).and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(str::to_string);
        if let Some(v) = t("font") { s.font = v; }
        if let Some(v) = t("theme") { s.theme = v; }
        if let Some(v) = t("size") { s.size = v; }
        if let Some(v) = t("tint") { s.glass_tint = v; }
        if let Some(v) = b.get("frost").and_then(|v| v.as_f64()) { s.glass_frost_level = v.clamp(0.0, 1.0); }
        if let Some(v) = b.get("refraction").and_then(|v| v.as_f64()) { s.glass_refraction = v.clamp(0.5, 2.0); }
        if let Some(v) = b.get("bulge").and_then(|v| v.as_bool()) { s.glass_bulge = v; }
        if let Some(v) = b.get("clear").and_then(|v| v.as_bool()) { s.clear_mode = v; }
    }
    s.legacy_mode = on;
}

/// `GLASS_STYLES` (ThemeEngine.ts): theme, frost, refraction, tint.
/// `aura` (Optimized only): frosted glass, the colours behind diffused, almost no lens (a frosted nav-bar look).
const STYLE_IDS: [&str; 7] = ["calibrated", "optical", "frost", "smoked", "lagoon", "blush", "aura"];
const STYLES: [(&str, f64, f64, &str); 7] = [
    ("liquid-glass", 0.2, 1.0, "clear"),
    ("liquid-glass", 0.0, 1.4, "clear"),
    ("liquid-glass", 0.85, 0.8, "clear"),
    ("matte-glass", 0.55, 1.0, "smoke"),
    ("liquid-glass", 0.3, 1.2, "ocean"),
    ("liquid-glass", 0.35, 1.1, "rose"),
    ("liquid-glass", 0.5, 0.7, "clear"),
];

/// The style whose four values the settings match (none once fine-tuned).
pub(crate) fn style_of(s: &Settings) -> Option<&'static str> {
    let near = |a: f64, b: f64| (a - b).abs() < 0.005;
    STYLE_IDS.iter().zip(STYLES).find(|(_, (t, f, r, tint))| s.theme == *t && near(s.glass_frost_level, *f) && near(s.glass_refraction, *r) && s.glass_tint == *tint).map(|(id, _)| *id)
}

pub(crate) fn apply_style(s: &mut Settings, id: &str) {
    if let Some(i) = STYLE_IDS.iter().position(|x| *x == id) {
        let (t, f, r, tint) = STYLES[i];
        s.theme = t.into();
        s.glass_frost_level = f;
        s.glass_refraction = r;
        s.glass_tint = tint.into();
    }
}

fn tint_dot(v: &str) -> Rgba {
    theme::tint_palette(v).map_or([0.92, 0.94, 0.97, 1.0], |p| [p[0][0], p[0][1], p[0][2], 1.0])
}

/// JAKIM e-Solat zones by state (« SGR01 » + its districts), checked against e-Solat on 2026-12-12.
const JAKIM_STATES: &[&str] = &["JHR", "KDH", "KTN", "MLK", "NGS", "PHG", "PLS", "PNG", "PRK", "SBH", "SGR", "SWK", "TRG", "WLY"];
const JAKIM_JHR: &[&str] = &["JHR01", "JHR02", "JHR03", "JHR04"];
const JAKIM_KDH: &[&str] = &["KDH01", "KDH02", "KDH03", "KDH04", "KDH05", "KDH06", "KDH07"];
const JAKIM_KTN: &[&str] = &["KTN01", "KTN02"];
const JAKIM_MLK: &[&str] = &["MLK01"];
const JAKIM_NGS: &[&str] = &["NGS01", "NGS02", "NGS03"];
const JAKIM_PHG: &[&str] = &["PHG01", "PHG02", "PHG03", "PHG04", "PHG05", "PHG06", "PHG07"];
const JAKIM_PLS: &[&str] = &["PLS01"];
const JAKIM_PNG: &[&str] = &["PNG01"];
const JAKIM_PRK: &[&str] = &["PRK01", "PRK02", "PRK03", "PRK04", "PRK05", "PRK06", "PRK07"];
const JAKIM_SBH: &[&str] = &["SBH01", "SBH02", "SBH03", "SBH04", "SBH05", "SBH06", "SBH07", "SBH08", "SBH09"];
const JAKIM_SGR: &[&str] = &["SGR01", "SGR02", "SGR03"];
const JAKIM_SWK: &[&str] = &["SWK01", "SWK02", "SWK03", "SWK04", "SWK05", "SWK06", "SWK07", "SWK08", "SWK09"];
const JAKIM_TRG: &[&str] = &["TRG01", "TRG02", "TRG03", "TRG04"];
const JAKIM_WLY: &[&str] = &["WLY01", "WLY02"];

fn jakim_state_name(code: &str) -> &'static str {
    match code {
        "JHR" => "Johor",
        "KDH" => "Kedah",
        "KTN" => "Kelantan",
        "MLK" => "Melaka",
        "NGS" => "Negeri Sembilan",
        "PHG" => "Pahang",
        "PLS" => "Perlis",
        "PNG" => "Pulau Pinang",
        "PRK" => "Perak",
        "SBH" => "Sabah",
        "SGR" => "Selangor",
        "SWK" => "Sarawak",
        "TRG" => "Terengganu",
        "WLY" => "Wilayah Persekutuan",
        _ => "",
    }
}

/// « SGR01 · Gombak, Petaling… »: the zone code and its districts.
fn jakim_zone_name(code: &str) -> &'static str {
    match code {
        "JHR01" => "JHR01 · Pulau Aur, Pemanggil",
        "JHR02" => "JHR02 · Johor Bahru, Kota Tinggi, Mersing, Kulai",
        "JHR03" => "JHR03 · Kluang, Pontian",
        "JHR04" => "JHR04 · Batu Pahat, Muar, Segamat, Tangkak",
        "KDH01" => "KDH01 · Kota Setar, Kubang Pasu, Pokok Sena",
        "KDH02" => "KDH02 · Kuala Muda, Yan, Pendang",
        "KDH03" => "KDH03 · Padang Terap, Sik",
        "KDH04" => "KDH04 · Baling",
        "KDH05" => "KDH05 · Bandar Baharu, Kulim",
        "KDH06" => "KDH06 · Langkawi",
        "KDH07" => "KDH07 · Puncak Gunung Jerai",
        "KTN01" => "KTN01 · Kota Bharu, Bachok, Machang, Pasir Mas, Tumpat, Kuala Krai",
        "KTN02" => "KTN02 · Gua Musang, Jeli, Lojing",
        "MLK01" => "MLK01 · Melaka",
        "NGS01" => "NGS01 · Tampin, Jempol",
        "NGS02" => "NGS02 · Jelebu, Kuala Pilah, Rembau",
        "NGS03" => "NGS03 · Port Dickson, Seremban",
        "PHG01" => "PHG01 · Pulau Tioman",
        "PHG02" => "PHG02 · Kuantan, Pekan, Muadzam Shah",
        "PHG03" => "PHG03 · Jerantut, Temerloh, Maran, Bera",
        "PHG04" => "PHG04 · Bentong, Lipis, Raub",
        "PHG05" => "PHG05 · Genting Sempah, Janda Baik, Bukit Tinggi",
        "PHG06" => "PHG06 · Cameron Highlands, Genting Highlands, Bukit Fraser",
        "PHG07" => "PHG07 · Rompin",
        "PLS01" => "PLS01 · Kangar, Padang Besar, Arau",
        "PNG01" => "PNG01 · Pulau Pinang",
        "PRK01" => "PRK01 · Tapah, Slim River, Tanjung Malim",
        "PRK02" => "PRK02 · Kuala Kangsar, Sg. Siput, Ipoh, Batu Gajah, Kampar",
        "PRK03" => "PRK03 · Lenggong, Pengkalan Hulu, Grik",
        "PRK04" => "PRK04 · Temengor, Belum",
        "PRK05" => "PRK05 · Teluk Intan, Bagan Datuk, Seri Iskandar, Lumut, Sitiawan",
        "PRK06" => "PRK06 · Selama, Taiping, Bagan Serai, Parit Buntar",
        "PRK07" => "PRK07 · Bukit Larut",
        "SBH01" => "SBH01 · Sandakan (Timur), Sukau",
        "SBH02" => "SBH02 · Beluran, Telupid, Sandakan (Barat)",
        "SBH03" => "SBH03 · Lahad Datu, Kunak, Semporna, Tawau (Timur)",
        "SBH04" => "SBH04 · Tawau, Balong, Merotai, Kalabakan",
        "SBH05" => "SBH05 · Kudat, Kota Marudu, Pitas, Pulau Banggi",
        "SBH06" => "SBH06 · Gunung Kinabalu",
        "SBH07" => "SBH07 · Kota Kinabalu, Ranau, Kota Belud, Tuaran, Papar",
        "SBH08" => "SBH08 · Keningau, Tambunan, Nabawan, Pensiangan",
        "SBH09" => "SBH09 · Beaufort, Kuala Penyu, Sipitang, Tenom",
        "SGR01" => "SGR01 · Gombak, Petaling, Sepang, Hulu Langat, Hulu Selangor, Shah Alam",
        "SGR02" => "SGR02 · Kuala Selangor, Sabak Bernam",
        "SGR03" => "SGR03 · Klang, Kuala Langat",
        "SWK01" => "SWK01 · Limbang, Lawas, Sundar, Trusan",
        "SWK02" => "SWK02 · Miri, Niah, Bekenu, Sibuti, Marudi",
        "SWK03" => "SWK03 · Bintulu, Belaga, Tatau, Sebauh",
        "SWK04" => "SWK04 · Sibu, Mukah, Dalat, Song, Kanowit, Kapit",
        "SWK05" => "SWK05 · Sarikei, Matu, Julau, Daro, Bintangor",
        "SWK06" => "SWK06 · Sri Aman, Lubok Antu, Betong, Saratok",
        "SWK07" => "SWK07 · Serian, Simunjan, Samarahan, Sebuyau",
        "SWK08" => "SWK08 · Kuching, Bau, Lundu, Sematan",
        "SWK09" => "SWK09 · Kampung Patarikan",
        "TRG01" => "TRG01 · Kuala Terengganu, Marang, Kuala Nerus",
        "TRG02" => "TRG02 · Besut, Setiu",
        "TRG03" => "TRG03 · Hulu Terengganu",
        "TRG04" => "TRG04 · Dungun, Kemaman",
        "WLY01" => "WLY01 · Kuala Lumpur, Putrajaya",
        "WLY02" => "WLY02 · Labuan",
        _ => "",
    }
}

/// Aladhan methods offered for a city (`PRAYER_METHODS`).
fn method_name(id: &str) -> &'static str {
    match id {
        "3" => "MWL",
        "12" => "UOIF (France)",
        "2" => "ISNA",
        "4" => "Umm al-Qura",
        "17" => "JAKIM (Malaysia)",
        _ => "",
    }
}

fn clock_label<const N: usize>(s: &Settings) -> String {
    s.world_clocks.get(N).map(|c| c.label.clone()).unwrap_or_default()
}

fn clock_zone<const N: usize>(s: &Settings) -> String {
    s.world_clocks.get(N).map(|c| c.time_zone.clone()).unwrap_or_default()
}

fn clock_mut<const N: usize>(s: &mut Settings) -> &mut WorldClock {
    while s.world_clocks.len() <= N {
        s.world_clocks.push(WorldClock { label: String::new(), time_zone: String::new() });
    }
    &mut s.world_clocks[N]
}

fn set_clock_label<const N: usize>(s: &mut Settings, v: &str) {
    clock_mut::<N>(s).label = v.trim().into();
}

fn set_clock_zone<const N: usize>(s: &mut Settings, v: &str) {
    clock_mut::<N>(s).time_zone = v.trim().into();
}

type Account = (&'static str, &'static [(&'static str, &'static str)], Option<&'static str>);

/// `AI_ACCOUNTS` / `OTHER_ACCOUNTS`: name, (secret, label) fields, note.
const AI_ACCOUNTS: [Account; 8] = [
    ("Claude", &[("claude_session_key", "account.claude.session"), ("claude_oauth_token", "account.claude.oauth")], Some("account.claude.note")),
    ("ChatGPT", &[("chatgpt_access_token", "account.chatgpt.token"), ("chatgpt_account_id", "account.chatgpt.account")], Some("account.chatgpt.note")),
    ("Gemini", &[("gemini_oauth_token", "account.gemini.token"), ("gemini_project_id", "account.gemini.project")], None),
    ("Antigravity", &[], Some("account.antigravity.note")),
    ("Grok (xAI)", &[("xai_management_key", "account.grok.key"), ("xai_team_id", "account.grok.team")], None),
    ("DeepSeek", &[("deepseek_api_key", "account.apiKey")], None),
    ("GLM (Z.ai)", &[("glm_api_key", "account.glm.key")], None),
    ("Cursor", &[("cursor_session_token", "account.cursor.cookie")], None),
];
/// « Sign in with … » for the AI accounts whose official CLI can sign in (`accounts::AI_PROVIDERS`).
fn sign_in_button(section: &str) -> Option<&'static [(Label, Cmd)]> {
    Some(match section {
        "Claude" => &[(Label::Key("account.signIn.claude"), Cmd::SignIn("claude"))],
        "ChatGPT" => &[(Label::Key("account.signIn.chatgpt"), Cmd::SignIn("chatgpt"))],
        "Gemini" => &[(Label::Key("account.signIn.gemini"), Cmd::SignIn("gemini"))],
        "Antigravity" => &[(Label::Key("account.signIn.antigravity"), Cmd::SignIn("antigravity"))],
        _ => return None,
    })
}

const OTHER_ACCOUNTS: [Account; 18] = [
    ("Stripe", &[("stripe_api_key", "account.stripe.key")], None),
    ("Polar", &[("polar_access_token", "account.polar.token")], None),
    ("Dodo Payments", &[("dodo_api_key", "account.apiKey")], None),
    ("DataFast", &[("datafast_api_key", "account.datafast.key")], None),
    ("Shopify", &[("shopify_token", "account.pairStore")], None),
    ("Lemon Squeezy", &[("lemonsqueezy_api_key", "account.apiKey")], None),
    ("Paddle", &[("paddle_api_key", "account.apiKey")], None),
    ("Gumroad", &[("gumroad_access_token", "account.apiKey")], None),
    ("Plausible", &[("plausible_key", "account.pairSite")], None),
    ("Dub", &[("dub_api_key", "account.apiKey")], None),
    ("Resend", &[("resend_api_key", "account.apiKey")], None),
    ("Linear", &[("linear_api_key", "account.apiKey")], None),
    ("Supabase", &[("supabase_access_token", "account.apiKey")], None),
    ("Gmail", &[("gmail_oauth_token", "account.gmail.oauth"), ("gmail_app_password", "account.gmail.appPassword")], None),
    ("X", &[("x_bearer_token", "account.x.token")], None),
    ("YouTube", &[("youtube_api_key", "account.youtube.key")], None),
    ("Instagram", &[("instagram_access_token", "account.instagram.token")], None),
    ("GitHub", &[("github_token", "account.github.token")], None),
];

/// A starter recipe (`STARTER_RECIPES` in recipes.ts): look + layout in one click.
pub struct Recipe {
    pub id: &'static str,
    theme: &'static str,
    size: &'static str,
    position: &'static str,
    tint: &'static str,
    frost: Option<f64>,
    bulge: Option<bool>,
    auto_hide: bool,
    /// Widget id and size of each tile.
    pub layout: &'static [(&'static str, &'static str)],
}

pub const RECIPES: [Recipe; 3] = [
    Recipe {
        id: "minimal-dock",
        theme: "liquid-glass",
        size: "medium",
        position: "bottom",
        tint: "clear",
        frost: Some(0.2),
        bulge: Some(true),
        auto_hide: true,
        layout: &[("apps", "auto"), ("hidden-tray", "auto"), ("clock", "1x1")],
    },
    Recipe {
        id: "power-dev",
        theme: "obsidian",
        size: "compact",
        position: "top",
        tint: "smoke",
        frost: None,
        bulge: None,
        auto_hide: false,
        layout: &[
            ("search", "2x1"),
            ("apps", "auto"),
            ("desktops", "2x1"),
            ("github", "3x1"),
            ("claude", "2x1"),
            ("cpu", "1x1"),
            ("gpu", "1x1"),
            ("ram", "1x1"),
            ("clipboard", "1x1"),
            ("hidden-tray", "auto"),
            ("clock", "1x1"),
        ],
    },
    Recipe {
        id: "win11-strip",
        theme: "matte-glass",
        size: "compact",
        position: "bottom",
        tint: "clear",
        frost: Some(0.6),
        bulge: Some(false),
        auto_hide: false,
        // No « Réseau » tile: live network speed is not a taskbar's job (Settings › Modules adds it back).
        layout: &[("search", "2x1"), ("apps", "auto"), ("media", "2x1"), ("hidden-tray", "auto"), ("volume", "1x1"), ("battery", "1x1"), ("clock", "1x1")],
    },
];

impl Recipe {
    pub fn name(&self, lang: Lang) -> String {
        dk(lang, &format!("recipes.{}.name", self.id), self.id)
    }

    pub fn desc(&self, lang: Lang) -> String {
        dk(lang, &format!("recipes.{}.desc", self.id), "")
    }

    /// Its look (`applyRecipe`: whitelisted appearance keys only).
    pub fn apply(&self, s: &mut Settings) {
        s.theme = self.theme.into();
        s.size = self.size.into();
        s.position = self.position.into();
        s.glass_tint = self.tint.into();
        if let Some(f) = self.frost {
            s.glass_frost_level = f;
        }
        if let Some(b) = self.bulge {
            s.glass_bulge = b;
        }
        s.clear_mode = false;
        s.auto_hide_dock = self.auto_hide;
    }

    /// Its layout with fresh instance ids; a desktop (no battery) gets no power tile.
    pub fn items(&self) -> Vec<Item> {
        let stamp = chrono::Utc::now().timestamp_millis();
        let battery = lucent_core::win32::power::has_battery();
        self.layout
            .iter()
            .filter(|(w, _)| *w != "battery" || battery)
            .enumerate()
            .map(|(i, (w, span))| Item { instance: format!("{w}-{stamp:x}{i:x}"), widget: (*w).into(), span: picker::span_of(span) })
            .collect()
    }
}

fn data_dir() -> String {
    lucent_core::storage::db::data_dir().to_string_lossy().into_owned()
}

fn calendar_status(c: &Ctx) -> String {
    let p = c.data.provider("calendar");
    match text(p, "status") {
        "ok" | "simulated" => ui_fill(c.lang, "settings.upcomingEvents", &[("count", &list(&p["data"], "events").len().to_string())]),
        "error" => format!("{} · {}", tr(c.lang, "settings.status.error"), text(p, "error")),
        _ if c.secrets.iter().any(|s| s == "ics_urls") => tr(c.lang, "common.loading").into(),
        _ => tr(c.lang, "settings.status.unconfigured").into(),
    }
}

#[allow(clippy::too_many_lines)]
fn build() -> Table {
    use Label::{Clock, Key as K, Native, Raw};
    let mut b = B { t: Table { rows: Vec::new(), secs: Vec::new() }, tab: Tab::General };
    let dock_height = Ctl::Slider {
        get: Settings::dock_content_height,
        set: set_dock_height_from_dial,
        min: MIN_BAR_HEIGHT,
        max: MAX_BAR_HEIGHT,
        step: 1.0,
        fmt: px,
    };
    macro_rules! toggle {
        ($($f:ident).+) => {
            Ctl::Toggle(|s| s.$($f).+, |s, v| s.$($f).+ = v)
        };
    }
    macro_rules! text {
        ($ph:expr, $($f:ident).+) => {
            Ctl::Text(Field { get: |s| s.$($f).+.clone(), set: |s, v| s.$($f).+ = v.trim().into(), placeholder: $ph })
        };
    }
    // A number field, clamped; anything that is not a number leaves the setting as it was.
    macro_rules! number {
        ($ph:expr, $lo:expr, $hi:expr, $t:ty, $($f:ident).+) => {
            Field {
                get: |s| show_num(s.$($f).+ as f64),
                set: |s, v| {
                    if let Some(x) = parse(v) {
                        s.$($f).+ = x.clamp($lo as f64, $hi as f64) as $t;
                    }
                },
                placeholder: $ph,
            }
        };
    }

    // ------------------------------------------------ General
    b.sec(Label::Tri(["Простота", "Простота", "Simplicity"]), None);
    b.row(Label::Tri(["Прості налаштування", "Простые настройки", "Simple settings"]), Some("Лише головні вкладки й шість режимів дизайну. Вимкніть, щоб побачити все.|Только главные вкладки и шесть режимов дизайна. Выключите, чтобы увидеть всё.|Only the main tabs and six design modes. Turn off to see everything."), toggle!(simple_settings));
    b.sec(K("settings.dock"), None);
    b.row(Label::None, None, Ctl::Custom(Custom::Screens));
    // shortcut: left / right columns are not drawn by the native dock yet (a horizontal capsule only); they stay out
    // of the choice until the vertical layout lands.
    b.row(K("settings.position"), Some("settings.dragHint"), seg(&["bottom", "top", "left", "right"], |s| s.position.clone(), |s, v| s.position = v.into(), |l, v| dk(l, &format!("menu.{v}"), v)));
    b.row(
        K("settings.visibility"),
        Some("settings.autoHideDockHint"),
        seg(
            &["always", "auto"],
            |s| {
                // Desktop-only has its own toggle below. Leave Always visible available to click.
                if s.auto_hide_dock { "auto" } else if s.desktop_only { "desktop" } else { "always" }.into()
            },
            |s, v| {
                // An auto-hiding bar keeps no band of the screen: picking it gives the reserve up, and the other way round.
                s.auto_hide_dock = v == "auto";
                if s.auto_hide_dock {
                    s.window_overlap = "float".into();
                } else {
                    s.desktop_only = false;
                }
            },
            |l, v| tr(l, if v == "auto" { "settings.autoHideShort" } else { "settings.alwaysVisible" }).into(),
        ),
    );
    b.row(
        K("settings.autoHideStyle"),
        None,
        seg(&["slide", "scale", "fade"], |s| s.auto_hide_style.clone(), |s, v| s.auto_hide_style = v.into(), |l, v| {
            tr(l, match v {
                "fade" => "settings.autoHideFade",
                "scale" => "settings.autoHideScale",
                _ => "settings.autoHideSlide",
            })
            .into()
        }),
    )
    .show = |s| s.auto_hide_dock || s.desktop_only;
    b.row(K("settings.desktopDoubleClickIcons"), None, toggle!(desktop_double_click_icons));
    b.row(K("settings.dockSnap"), None, toggle!(dock_snap));
    b.row(K("settings.appAttentionFlash"), None, toggle!(app_attention_flash));
    b.row(
        K("settings.attentionStyle"),
        None,
        seg(&["flash", "bounce"], |s| s.app_attention_style.clone(), |s, v| s.app_attention_style = v.into(), |l, v| {
            tr(l, if v == "bounce" { "settings.attentionBounce" } else { "settings.attentionFlash" }).into()
        }),
    )
    .show = |s| s.app_attention_flash;
    b.row(K("settings.desktopOnly"), Some("settings.desktopOnlyHint"), toggle!(desktop_only));
    b.row(
        K("settings.windowOverlap"),
        Some("settings.windowOverlapHint"),
        seg(&["float", "reserve"], |s| s.window_overlap.clone(), |s, v| {
            s.window_overlap = v.into();
            if v == "reserve" {
                s.auto_hide_dock = false;
            }
        }, |l, v| tr(l, if v == "reserve" { "settings.overlapReserve" } else { "settings.overlapFloat" }).into()),
    );
    b.row(
        K("settings.barStyle"),
        Some("settings.barStyleHint"),
        seg(
            &["floating", "full", "adaptive"],
            |s| (if s.adaptive_bar { "adaptive" } else if s.full_width { "full" } else { "floating" }).into(),
            |s, v| (s.full_width, s.adaptive_bar) = (v == "full", v == "adaptive"),
            |l, v| {
                tr(l, match v {
                    "full" => "settings.barFull",
                    "adaptive" => "settings.barAdaptive",
                    _ => "settings.barFloating",
                })
                .into()
            },
        ),
    );
    b.row(K("settings.adaptiveKeepStretched"), Some("settings.adaptiveKeepStretchedHint"), toggle!(adaptive_keep_stretched)).show = |s| s.adaptive_bar;
    b.row(K("settings.hideIdleMedia"), Some("settings.hideIdleMediaHint"), toggle!(hide_idle_media));
    b.row(K("settings.autoBalanceSearch"), Some("settings.autoBalanceSearchHint"), toggle!(auto_balance_search));
    b.row(K("settings.adaptiveSplitStretch"), Some("settings.adaptiveSplitStretchHint"), toggle!(adaptive_split_stretch)).show = |s| s.adaptive_bar;
    b.row(K("settings.dockOffset"), Some("settings.dockOffsetHint"), Ctl::Slider { get: |s| s.dock_offset.min(48.0), set: |s, v| s.dock_offset = v, min: 0.0, max: 48.0, step: 1.0, fmt: px });
    b.row(K("settings.windowGap"), Some("settings.windowGapHint"), Ctl::Slider { get: |s| s.window_gap, set: |s, v| s.window_gap = v, min: 0.0, max: 48.0, step: 1.0, fmt: px }).show =
        |s| s.reserves_space() && s.taskbar_mode != "native";
    b.row(K("settings.dockHeight"), None, dock_height);
    b.row(
        K("settings.dockExtraHeight"),
        None,
        Ctl::Slider { get: Settings::dock_extra_height, set: Settings::set_dock_extra_height, min: 0.0, max: MAX_BAR_EXTRA, step: 1.0, fmt: px },
    );
    b.row(K("settings.allMonitors"), Some("settings.allMonitorsHint"), toggle!(dock_all_monitors));
    b.row(K("settings.glassAllMonitors"), Some("settings.glassAllMonitorsHint"), toggle!(glass_all_monitors)).show = |s| s.dock_all_monitors;
    b.row(K("settings.hideFullscreen"), Some("settings.hideFullscreenHint"), toggle!(hide_on_fullscreen));
    b.row(K("settings.hideMaximized"), None, toggle!(hide_on_maximized));
    b.row(K("settings.keepOtherScreens"), Some("settings.keepOtherScreensHint"), toggle!(keep_other_screens)).show = |s| s.dock_all_monitors && (s.hide_on_fullscreen || s.game_mode);
    b.row(K("settings.macosWindowAnimation"), Some("settings.macosWindowAnimationHint"), toggle!(macos_window_animation));
    b.row(
        K("settings.windowAnimationStyle"),
        None,
        seg(&["genie", "pop", "glide", "windows", "none"], |s| s.window_animation_style.clone(), |s, v| s.window_animation_style = v.into(), |l, v| dk(l, &format!("anim.{v}"), v)),
    )
    .show = |s| s.macos_window_animation;
    b.row(
        K("settings.animSpeed"),
        Some("settings.animSpeedHint"),
        seg(&["fast", "normal", "smooth"], |s| s.window_animation_speed.clone(), |s, v| s.window_animation_speed = v.into(), |l, v| dk(l, &format!("anim.speed.{v}"), v)),
    )
    .show = |s| s.macos_window_animation;

    b.sec(K("settings.taskbar"), Some("settings.taskbarDesc"));
    b.row(K("settings.appPreviewControls"), Some("settings.appPreviewControlsHint"), toggle!(app_preview_controls));
    b.row(
        K("settings.nativeTaskbar"),
        None,
        seg(&["completely_hidden", "auto_hide", "native"], |s| s.taskbar_mode.clone(), |s, v| s.taskbar_mode = v.into(), |l, v| {
            tr(
                l,
                match v {
                    "completely_hidden" => "settings.taskbar.hidden",
                    "auto_hide" => "settings.taskbar.autoHide",
                    _ => "settings.taskbar.keep",
                },
            )
            .into()
        }),
    );

    b.sec(K("settings.group.general"), None);
    b.row(K("settings.language"), Some("settings.languageHint"), seg(&LANG_CODES, |s| Lang::parse(&s.language).code().into(), |s, v| s.language = v.into(), |_, v| lang_name(v).into()));
    b.row(
        K("settings.dateFormat"),
        Some("settings.dateFormatHint"),
        seg(&["auto", "dmy", "mdy", "ymd"], |s| s.date_format.clone(), |s, v| s.date_format = v.into(), |l, v| match v {
            "dmy" => "DD/MM/YYYY".into(),
            "mdy" => "MM/DD/YYYY".into(),
            "ymd" => "YYYY-MM-DD".into(),
            _ => tr(l, "settings.timeAuto").into(),
        }),
    );
    b.row(
        K("settings.timeFormat"),
        Some("settings.timeFormatHint"),
        seg(&["auto", "12h", "24h"], |s| s.time_format.clone(), |s, v| s.time_format = v.into(), |l, v| {
            tr(
                l,
                match v {
                    "12h" => "settings.time12",
                    "24h" => "settings.time24",
                    _ => "settings.timeAuto",
                },
            )
            .into()
        }),
    );
    // shortcut: only the setting is saved here; writing the Run key needs the user's go-ahead and lands in Step 4b.
    b.row(K("settings.launchAtLogin"), None, toggle!(launch_at_login));
    // One lone Win press cannot do both.
    b.row(
        K("settings.winKeyMenu"),
        Some("settings.winKeyMenuHint"),
        Ctl::Toggle(|s| s.win_key_menu, |s, v| {
            s.win_key_menu = v;
            s.win_key_search &= !v;
        }),
    );
    b.row(
        K("settings.winKeySearch"),
        Some("settings.winKeySearchHint"),
        Ctl::Toggle(|s| s.win_key_search, |s, v| {
            s.win_key_search = v;
            s.win_key_menu &= !v;
        }),
    );
    b.row(K("settings.altTab"), Some("settings.altTabHint"), toggle!(alt_tab));
    b.row(K("settings.altTabHover"), None, toggle!(alt_tab_hover)).show = |s| s.alt_tab;
    b.row(K("settings.adminKeys"), Some("settings.adminKeysHint"), toggle!(admin_keys)).show = |s| s.alt_tab || s.win_key_menu;
    b.row(K("settings.searchHotkey"), Some("settings.searchHotkeyHint"), toggle!(search_hotkey));
    b.row(K("settings.winKeyOpensSearch"), Some("settings.winKeyOpensSearchHint"), toggle!(win_key_opens_search));

    design_rows(&mut b);
    wallpaper_rows(&mut b);

    // ------------------------------------------------ Appearance
    b.tab = Tab::Appearance;
    b.sec(Label::Screens, None);
    b.row(Label::PerScreen, None, toggle!(bars_per_screen));
    b.row(Label::None, None, Ctl::Custom(Custom::Screens));
    b.sec(K("settings.glassCard"), None);
    b.row(K("settings.glassStyle"), Some("settings.glassStyleHint"), seg(&STYLE_IDS, |s| style_of(s).unwrap_or_default().into(), apply_style, |l, v| dk(l, &format!("style.{v}"), if v == "aura" { "Aura" } else { v })));
    b.row(
        K("settings.surface"),
        Some("settings.surfaceDesc"),
        Ctl::Seg {
            values: &THEMES,
            get: |s| s.theme.clone(),
            set: |s, v| s.theme = v.into(),
            name: |l, v| dk(l, &format!("theme.{v}.name"), v),
            dot: Some(|v| {
                let c = theme::theme(v, "#0A84FF").surface;
                [c[0], c[1], c[2], 1.0]
            }),
        },
    );
    b.row(
        K("settings.oldThemes"),
        Some("settings.oldThemesHint"),
        Ctl::Seg {
            values: &OLD_THEMES,
            get: |s| s.theme.clone(),
            set: |s, v| s.theme = v.into(),
            name: |l, v| dk(l, &format!("theme.{}.name", v.trim_start_matches("old-")), v),
            dot: Some(|v| theme::theme(v, "#0A84FF").surface),
        },
    );
    b.row(K("settings.legacy"), Some("settings.legacyHint"), Ctl::Toggle(|s| s.legacy_mode, set_legacy));
    b.row(K("settings.font"), None, seg(&lucent_render::FONTS, |s| s.font.clone(), |s, v| s.font = v.into(), |_, v| v.into()));
    b.row(K("settings.frost"), Some("settings.frostHint"), Ctl::Slider { get: |s| s.glass_frost_level, set: |s, v| s.glass_frost_level = v, min: 0.0, max: 1.0, step: 0.05, fmt: pct });
    b.row(K("settings.dockRadius"), Some("settings.dockRadiusHint"), Ctl::Slider { get: |s| s.dock_radius, set: |s, v| s.dock_radius = v, min: 8.0, max: 34.0, step: 1.0, fmt: px });
    // Same ranges as SettingsModal's dials and the core's load-time clamps (8..34 px, 50..200 %).
    b.row(K("settings.refraction"), Some("settings.refractionHint"), Ctl::Slider { get: |s| s.glass_refraction, set: |s, v| s.glass_refraction = v, min: 0.5, max: 2.0, step: 0.05, fmt: pct });
    b.row(
        K("settings.glassTint"),
        Some("settings.glassTintHint"),
        Ctl::Seg { values: &TINTS, get: |s| s.glass_tint.clone(), set: |s, v| s.glass_tint = v.into(), name: |l, v| dk(l, &format!("tint.{v}"), v), dot: Some(tint_dot) },
    );
    b.row(
        K("settings.accent"),
        None,
        Ctl::Seg { values: &ACCENTS, get: |s| s.accent.to_ascii_uppercase(), set: |s, v| s.accent = v.into(), name: |_, _| String::new(), dot: Some(|v| theme::hex(v).unwrap_or([1.0; 4])) },
    );
    // The whole spectrum under the swatches: a rainbow track, any hue.
    b.row(Label::None, None, Ctl::Slider { get: accent_hue, set: |s, v| s.accent = hue_hex(v), min: 0.0, max: 359.0, step: 1.0, fmt: deg });
    b.row(
        K("settings.barText"),
        None,
        Ctl::Seg {
            values: &BAR_TEXTS,
            get: |s| s.bar_text.to_ascii_uppercase(),
            set: |s, v| s.bar_text = v.into(),
            name: |l, v| if v.is_empty() { tr(l, "settings.timeAuto").into() } else { String::new() },
            dot: Some(|v| theme::hex(v).unwrap_or([0.5, 0.5, 0.5, 1.0])),
        },
    );
    b.row(
        K("settings.size"),
        None,
        seg(
            DOCK_SIZE_PRESETS,
            |s| s.size.split_once('/').map_or(s.size.as_str(), |(size, _)| size).into(),
            set_dock_size_preset,
            |l, v| dk(l, &format!("size.{v}"), v),
        ),
    );
    b.row(K("settings.dockHeight"), None, dock_height);
    b.row(K("sysmenu.bulge"), Some("sysmenu.bulgeHint"), toggle!(glass_bulge));
    b.row(K("settings.iconMagnify"), Some("settings.iconMagnifyHint"), toggle!(icon_magnify));
    b.row(K("settings.dimMinimized"), Some("settings.dimMinimizedHint"), toggle!(dim_minimized));
    b.row(K("settings.minimizedOpacity"), None, Ctl::Slider { get: |s| s.minimized_opacity, set: |s, v| s.minimized_opacity = v, min: 0.2, max: 1.0, step: 0.04, fmt: pct }).show = |s| s.dim_minimized;
    b.row(K("sysmenu.clear"), Some("settings.clearHint"), toggle!(clear_mode));
    b.row(K("settings.barOutline"), None, toggle!(bar_outline));
    b.row(K("sysmenu.captureVisible"), Some("sysmenu.captureVisibleHint"), toggle!(capture_visible));
    b.sec(Native(Text::StartButton), None);
    b.row(Label::None, None, Ctl::Actions(&[(K("startbtn.change"), Cmd::StartImage), (K("startbtn.windows"), Cmd::UseWindowsLogo), (K("startbtn.reset"), Cmd::ResetStartImage)]));
    b.row(K("frame.fit"), None, seg(&["cover", "contain"], |s| s.start_button_fit.clone(), |s, v| s.start_button_fit = v.into(), |l, v| dk(l, &format!("frame.{v}"), v)));
    b.row(
        Native(Text::ButtonWidth),
        None,
        Ctl::Slider { get: |s| s.start_button_width, set: |s, v| s.start_button_width = v, min: 1.0, max: 20.0, step: 0.25, fmt: |l, v| format!("×{}", format::max_decimal(l, v, 2)) },
    );

    // ------------------------------------------------ Widgets
    // ------------------------------------------------ Music
    b.tab = Tab::Music;
    b.sec(K("settings.music"), None);
    b.row(K("settings.soundWave"), None, toggle!(sound_wave));
    b.row(K("settings.musicBulge"), None, Ctl::Slider { get: |s| s.music_bulge, set: |s, v| s.music_bulge = v, min: 0.2, max: 2.0, step: 0.05, fmt: |_, v| format!("{} %", (v * 100.0).round()) });
    b.row(K("sysmenu.ambiance"), Some("settings.ambianceHintUi"), toggle!(music_ambiance));
    b.row(K("settings.ambianceCover"), Some("settings.ambianceCoverHint"), toggle!(ambiance_cover));
    b.row(K("settings.perMonitorMedia"), Some("settings.perMonitorMediaHint"), toggle!(per_monitor_media));
    b.row(K("settings.showLyrics"), Some("settings.showLyricsHint"), toggle!(show_lyrics));
    b.row(
        K("settings.lyricsPlacement"),
        None,
        seg(&["dock", "outside"], |s| s.lyrics_placement.clone(), |s, v| s.lyrics_placement = v.into(), |l, v| {
            tr(l, if v == "dock" { "settings.lyricsInDock" } else { "settings.lyricsOutside" }).into()
        }),
    )
    .show = |s| s.show_lyrics;
    b.row(K("settings.accentControls"), None, toggle!(accent_controls));
    b.row(K("settings.volumeStep"), None, Ctl::Slider { get: |s| s.volume_step, set: |s, v| s.volume_step = v, min: 1.0, max: 20.0, step: 1.0, fmt: |_, v| format!("{} %", v.round()) });

    // ------------------------------------------------ Gaming
    b.tab = Tab::Gaming;
    b.sec(K(LAUNCHER_KEY), None);
    b.row(Label::None, None, Ctl::Custom(Custom::Launcher));
    b.sec(K("settings.gamePerformance"), None);
    b.row(K("settings.gameMode"), None, toggle!(game_mode));
    b.sec(Label::Tri(["Ігровий вигляд", "Игровой вид", "Gamer look"]), Some("Nyxbar створений для геймерів: панель з температурою, відеокартою, пам'яттю, іграми й чатами.|Nyxbar создан для геймеров: панель с температурой, видеокартой, памятью, играми и чатами.|Nyxbar is made for gamers: a bar with temperatures, graphics card, memory, games and chats."));
    b.row(Label::Tri(["Підсвітка краю", "Подсветка края", "Rim light"]), Some("Край панелі світиться кольорами того, що на екрані: гра, фільм, стрім.|Край панели светится цветами того, что на экране: игра, фильм, стрим.|The bar's edge glows with what is on screen: a game, a film, a stream."), seg(
            &["off", "rgb", "screen"],
            |s| (if s.screen_glow { "screen" } else if s.rgb_rim { "rgb" } else { "off" }).to_string(),
            |s, v| {
                s.screen_glow = v == "screen";
                s.rgb_rim = v == "rgb";
            },
            |lang, v| tri(lang, match v {
                "screen" => ["Від екрана", "От экрана", "From screen"],
                "rgb" => ["RGB", "RGB", "RGB"],
                _ => ["Вимк.", "Выкл.", "Off"],
            }).into(),
        ));
    b.row(K("settings.ecoMode"), Some("settings.ecoModeHint"), toggle!(eco_mode));

    b.tab = Tab::Widgets;
    b.sec(K("settings.addWidgets"), Some("settings.addWidgetsDesc"));
    b.row(Label::None, None, Ctl::Custom(Custom::Screens));
    b.row(Label::None, None, Ctl::Actions(&[(K("menu.addWidgets"), Cmd::Picker)]));
    b.sec(K("settings.dock"), None);
    b.row(K("settings.lockWidgets"), Some("settings.lockWidgetsHint"), toggle!(lock_widgets));
    b.row(K("settings.lockBarSize"), Some("settings.lockBarSizeHint"), toggle!(lock_bar_size));
    b.row(K("settings.dynamicNotch"), Some("settings.dynamicNotchHint"), toggle!(dynamic_notch));
    b.row(Label::Bi("Encoche en verre dans les jeux", "Glass notch over games"), None, toggle!(notch_game_glass)).show = |s| s.dynamic_notch && theme::live_glass(&s.theme);
    b.row(K("settings.appsScope"), Some("settings.appsScopeHint"), seg(&["all", "monitor"], |s| s.apps_scope.clone(), |s, v| s.apps_scope = v.into(), |l, v| dk(l, &format!("settings.appsScope.{v}"), v)));
    b.row(
        K("settings.appsMax"),
        Some("settings.appsMaxHint"),
        seg(&["0", "4", "6", "8", "10", "12"], |s| s.apps_max.to_string(), |s, v| s.apps_max = v.parse().unwrap_or(0), |l, v| if v == "0" { tr(l, "settings.appsMax.all").into() } else { v.into() }),
    );
    b.row(
        K("settings.appVolumeStep"),
        Some("settings.appVolumeStepHint"),
        seg(&["1", "2", "5"], |s| s.app_volume_step.to_string(), |s, v| s.app_volume_step = v.parse().unwrap_or(2), |l, v| format::percent(l, v.parse().unwrap_or(0.0))),
    );
    b.row(
        Label::TrayIconSize,
        None,
        seg(
            &["small", "medium", "large"],
            |s| s.tray_icon_size.clone(),
            |s, v| s.tray_icon_size = v.into(),
            |l, v| {
                tray_size_text(
                    l,
                    match v {
                        "small" => 1,
                        "large" => 3,
                        _ => 2,
                    },
                )
                .into()
            },
        ),
    );
    b.row(Label::None, None, Ctl::Custom(Custom::TraySize));
    b.sec(K("settings.weather"), Some("settings.weatherDesc"));
    b.row(K("weather.searchCity"), None, Ctl::Custom(Custom::Weather));
    b.row(K("settings.cityLabel"), None, text!("Paris", providers.weather_city));
    b.row(
        K("settings.latLon"),
        None,
        Ctl::Pair(number!("48.85", -90.0, 90.0, f64, providers.weather_latitude), number!("2.35", -180.0, 180.0, f64, providers.weather_longitude)),
    );
    b.row(
        K("settings.units"),
        None,
        seg(&["c", "f"], |s| (if s.providers.weather_fahrenheit { "f" } else { "c" }).into(), |s, v| s.providers.weather_fahrenheit = v == "f", |_, v| (if v == "f" { "°F" } else { "°C" }).into()),
    );
    b.sec(K("prayer.name"), Some("prayer.setup"));
    b.row(
        Label::None,
        None,
        seg(&["mawaqit", "city"], |s| s.prayer.source.clone(), |s, v| s.prayer.source = v.into(), |l, v| tr(l, if v == "city" { "prayer.sourceCity" } else { "prayer.sourceMawaqit" }).into()),
    );
    b.row(Label::None, None, Ctl::Custom(Custom::Prayer));
    b.row(K("prayer.method"), None, seg(&["3", "12", "2", "4", "17"], |s| s.prayer.method.to_string(), |s, v| s.prayer.method = v.parse().unwrap_or(3), |_, v| method_name(v).into())).show = |s| s.prayer.source == "city";
    b.row(Label::Bi("Asr hanafite (plus tard)", "Hanafi Asr (later)"), None, toggle!(prayer.asr_hanafi)).show = |s| s.prayer.source == "city" && s.prayer.method != 17;
    // JAKIM (Malaysia): the official zone, read from e-Solat; a state first, then its zones.
    b.row(K("prayer.jakimZone"), Some("prayer.jakimZoneHint"), seg(JAKIM_STATES, |s| s.prayer.jakim_zone.get(..3).unwrap_or("").into(), |s, v| if !s.prayer.jakim_zone.starts_with(v) { s.prayer.jakim_zone = format!("{v}01") }, |_, v| jakim_state_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17;
    b.row(Label::None, None, seg(JAKIM_JHR, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("JHR");
    b.row(Label::None, None, seg(JAKIM_KDH, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("KDH");
    b.row(Label::None, None, seg(JAKIM_KTN, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("KTN");
    b.row(Label::None, None, seg(JAKIM_MLK, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("MLK");
    b.row(Label::None, None, seg(JAKIM_NGS, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("NGS");
    b.row(Label::None, None, seg(JAKIM_PHG, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("PHG");
    b.row(Label::None, None, seg(JAKIM_PLS, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("PLS");
    b.row(Label::None, None, seg(JAKIM_PNG, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("PNG");
    b.row(Label::None, None, seg(JAKIM_PRK, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("PRK");
    b.row(Label::None, None, seg(JAKIM_SBH, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("SBH");
    b.row(Label::None, None, seg(JAKIM_SGR, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("SGR");
    b.row(Label::None, None, seg(JAKIM_SWK, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("SWK");
    b.row(Label::None, None, seg(JAKIM_TRG, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("TRG");
    b.row(Label::None, None, seg(JAKIM_WLY, |s| s.prayer.jakim_zone.clone(), |s, v| s.prayer.jakim_zone = v.into(), |_, v| jakim_zone_name(v).into())).show = |s| s.prayer.source == "city" && s.prayer.method == 17 && s.prayer.jakim_zone.starts_with("WLY");
    b.row(
        K("prayer.reminder"),
        None,
        seg(&["0", "5", "10", "15"], |s| s.prayer.reminder_minutes.to_string(), |s, v| s.prayer.reminder_minutes = v.parse().unwrap_or(0), |l, v| {
            if v == "0" { tr(l, "prayer.off").into() } else { ui_fill(l, "prayer.minutesShort", &[("minutes", v)]) }
        }),
    );
    b.row(K("prayer.chime"), None, toggle!(prayer.chime));
    b.row(K("prayer.native"), None, toggle!(prayer.native_toasts));
    b.sec(K("settings.worldClocks"), Some("settings.worldClocksDesc"));
    b.row(Clock(0), None, Ctl::Pair(Field { get: clock_label::<0>, set: set_clock_label::<0>, placeholder: "NYC" }, Field { get: clock_zone::<0>, set: set_clock_zone::<0>, placeholder: "America/New_York" }));
    b.row(Clock(1), None, Ctl::Pair(Field { get: clock_label::<1>, set: set_clock_label::<1>, placeholder: "LDN" }, Field { get: clock_zone::<1>, set: set_clock_zone::<1>, placeholder: "Europe/London" }));
    b.row(Clock(2), None, Ctl::Pair(Field { get: clock_label::<2>, set: set_clock_label::<2>, placeholder: "TYO" }, Field { get: clock_zone::<2>, set: set_clock_zone::<2>, placeholder: "Asia/Tokyo" }));
    b.sec(K("settings.quickToggles"), None);
    macro_rules! qt {
        ($id:literal, $label:expr) => {
            b.row($label, None, Ctl::Toggle(|s| s.quick_toggles.iter().any(|x| x == $id), |s, v| {
                s.quick_toggles.retain(|x| x != $id);
                if v {
                    // Kept in the catalogue's order.
                    s.quick_toggles.push($id.into());
                    let order = |x: &String| crate::widgets::system::QUICK_TOGGLES.iter().position(|q| q == x).unwrap_or(99);
                    s.quick_toggles.sort_by_key(order);
                }
            }))
        };
    }
    qt!("wifi", Raw("Wi-Fi"));
    qt!("bluetooth", Raw("Bluetooth"));
    qt!("hotspot", K("settings.toggleHotspot"));
    qt!("focus", K("settings.toggleFocus"));
    qt!("mic", K("settings.toggleMic"));
    qt!("saver", K("settings.toggleSaver"));
    qt!("dark", K("settings.toggleDark"));
    b.sec(K("settings.pomodoro"), None);
    b.row(K("settings.pomodoroMinutes"), None, Ctl::Pair(number!("25", 1, 180, u32, pomodoro_focus_minutes), number!("5", 1, 60, u32, pomodoro_break_minutes)));

    // ------------------------------------------------ Modules & recipes
    b.tab = Tab::Modules;
    b.sec(K("recipes.title"), Some("recipes.desc"));
    b.row(Label::None, None, Ctl::Custom(Custom::Recipes));
    b.sec(K("modules.title"), Some("modules.desc"));
    b.row(Label::None, None, Ctl::Custom(Custom::Modules));

    // ------------------------------------------------ Calendar
    b.tab = Tab::Calendar;
    b.sec(K("settings.ics"), Some("settings.icsDesc"));
    b.row(K("settings.saveFeeds"), Some("settings.icsStored"), Ctl::Secret("ics_urls"));
    b.row(Label::None, None, Ctl::Info(calendar_status, Some((K("settings.removeFeeds"), Cmd::Forget("ics_urls")))));
    b.row(K("settings.simulationMode"), None, toggle!(simulation));

    // ------------------------------------------------ Accounts & keys
    b.tab = Tab::Accounts;
    b.sec(K("settings.aiLimits"), Some("settings.keysNotice"));
    b.row(K("settings.localCli"), Some("settings.localCliHint"), toggle!(providers.use_local_cli_credentials));
    for (name, fields, note) in AI_ACCOUNTS {
        b.sec(Raw(name), note);
        if let Some(button) = sign_in_button(name) {
            b.row(Label::None, None, Ctl::Actions(button));
        }
        for (secret, label) in fields {
            b.row(K(label), None, Ctl::Secret(secret));
        }
    }
    b.sec(K("settings.otherAccounts"), None);
    for (name, fields, note) in OTHER_ACCOUNTS {
        b.sec(Raw(name), note);
        for (secret, label) in fields {
            b.row(K(label), None, Ctl::Secret(secret));
        }
    }

    // ------------------------------------------------ Integrations
    b.tab = Tab::Integrations;
    b.sec(K("settings.handles"), None);
    b.row(K("settings.leetcodeUser"), None, text!("username", providers.leetcode_username));
    b.row(K("settings.githubUser"), Some("settings.githubUserHint"), text!("octocat", providers.github_username));
    b.row(K("settings.xHandle"), None, text!("@handle", providers.x_username));
    b.row(K("settings.youtubeChannel"), Some("settings.youtubeChannelHint"), text!("UC… / @handle", providers.youtube_channel_id));
    b.row(K("settings.instagramId"), Some("settings.instagramIdHint"), text!("1784…", providers.instagram_user_id));
    b.row(K("settings.tiktokHandle"), Some("settings.tiktokHandleHint"), text!("@handle", providers.tiktok_username));
    b.row(K("settings.gmailAddress"), Some("settings.gmailAddressHint"), text!("you@gmail.com", providers.gmail_address));
    b.sec(K("settings.apiCounter"), Some("settings.apiCounterDesc"));
    b.row(K("settings.endpointUrl"), None, text!("https://…", providers.api_counter_url));
    b.row(K("settings.jsonPath"), None, text!("data.count", providers.api_counter_json_path));
    b.row(K("settings.label"), None, text!("Signups", providers.api_counter_label));
    b.row(K("settings.bearerToken"), None, Ctl::Secret("api_counter_token"));
    b.sec(K("settings.goals"), None);
    b.row(K("settings.revenueGoal"), Some("settings.revenueGoalHint"), Ctl::Text(number!("0", 0, 1.0e12, f64, providers.revenue_goal)));
    b.row(K("settings.deepseekBudget"), Some("settings.deepseekBudgetHint"), Ctl::Text(number!("0", 0, 1.0e9, f64, providers.deepseek_budget)));
    b.row(K("settings.grokBudget"), None, Ctl::Text(number!("0", 0, 1.0e9, f64, providers.grok_budget)));

    // ------------------------------------------------ Automations & shortcuts
    b.tab = Tab::Automations;
    b.sec(K("settings.rule1"), Some("settings.rule1Desc"));
    b.row(K("common.enabled"), None, Ctl::Rule("preMeetingPause", |s| s.automations.pre_meeting_pause.enabled, |s, v| s.automations.pre_meeting_pause.enabled = v));
    b.row(K("settings.minutesBefore"), None, Ctl::Text(number!("2", 0, 120, u32, automations.pre_meeting_pause.minutes)));
    b.sec(K("media.playing"), None);
    b.row(K("settings.trackToast"), None, toggle!(automations.track_toast));
    b.sec(K("settings.aiQuotaRestored"), None);
    b.row(K("common.enabled"), None, toggle!(automations.ai_reset.enabled));
    b.row(K("settings.aiQuotaSound"), None, toggle!(automations.ai_reset.sound));
    b.row(Raw("Claude"), None, toggle!(automations.ai_reset.claude));
    b.row(Raw("ChatGPT"), None, toggle!(automations.ai_reset.chatgpt));
    b.row(Raw("Gemini"), None, toggle!(automations.ai_reset.gemini));
    b.row(Raw("Antigravity"), None, toggle!(automations.ai_reset.antigravity));
    b.row(Raw("GLM (Z.ai)"), None, toggle!(automations.ai_reset.glm));
    b.sec(K("settings.rule2"), Some("settings.rule2Desc"));
    b.row(K("common.enabled"), None, Ctl::Rule("aiLimitWarning", |s| s.automations.ai_limit_warning.enabled, |s, v| s.automations.ai_limit_warning.enabled = v));
    b.row(
        K("settings.threshold"),
        None,
        Ctl::Slider { get: |s| s.automations.ai_limit_warning.threshold_percent, set: |s, v| s.automations.ai_limit_warning.threshold_percent = v, min: 50.0, max: 99.0, step: 1.0, fmt: format::percent },
    );
    b.row(
        K("settings.critical"),
        None,
        Ctl::Slider { get: |s| s.automations.ai_limit_warning.critical_percent, set: |s, v| s.automations.ai_limit_warning.critical_percent = v, min: 50.0, max: 100.0, step: 1.0, fmt: format::percent },
    );
    b.row(K("settings.horizon"), None, Ctl::Text(number!("6", 0, 168, f64, automations.ai_limit_warning.horizon_hours)));
    b.sec(K("settings.rule3"), Some("settings.rule3Desc"));
    b.row(K("common.enabled"), None, Ctl::Rule("revenueMilestone", |s| s.automations.revenue_milestone.enabled, |s, v| s.automations.revenue_milestone.enabled = v));
    b.row(
        K("settings.milestones"),
        Some("settings.milestonesHint"),
        Ctl::Text(Field {
            get: |s| s.automations.revenue_milestone.milestones.iter().map(|m| show_num(*m)).collect::<Vec<_>>().join(", "),
            set: |s, v| s.automations.revenue_milestone.milestones = v.split([',', ';']).filter_map(parse).filter(|m| *m > 0.0).collect(),
            placeholder: "1000, 5000, 10000",
        }),
    );
    b.sec(K("settings.rule4"), Some("settings.rule4Desc"));
    b.row(K("common.enabled"), None, Ctl::Rule("renewalReminder", |s| s.automations.renewal_reminder.enabled, |s, v| s.automations.renewal_reminder.enabled = v));
    b.row(K("settings.lookAhead"), None, Ctl::Text(number!("24", 1, 720, f64, automations.renewal_reminder.hours)));
    b.row(
        K("settings.keywords"),
        None,
        Ctl::Text(Field {
            get: |s| s.automations.renewal_reminder.keywords.join(", "),
            set: |s, v| s.automations.renewal_reminder.keywords = v.split(',').map(str::trim).filter(|k| !k.is_empty()).map(String::from).collect(),
            placeholder: "settings.keywordsPlaceholder",
        }),
    );
    b.sec(K("settings.testing"), None);
    b.row(K("settings.resetHistory"), Some("settings.resetHistoryHint"), Ctl::Actions(&[(K("common.reset"), Cmd::ResetHistory)]));
    b.sec(Native(Text::Shortcuts), None);
    b.row(K("settings.winKeyMenu"), None, Ctl::Info(|_| "Win".into(), None));
    b.row(K("settings.searchHotkey"), None, Ctl::Info(|_| "Alt + Space".into(), None));
    b.row(K("settings.restoreNow"), Some("settings.restoreNowHint"), Ctl::Info(|_| "Ctrl + Alt + Shift + R".into(), None));

    // ------------------------------------------------ Advanced
    b.tab = Tab::Advanced;
    b.sec(K("settings.gpu"), Some("settings.gpuHint"));
    b.row(
        K("settings.gpuMode"),
        None,
        seg(
            &["auto", "integrated", "discrete"],
            |s| s.gpu_preference.clone(),
            |s, v| s.gpu_preference = v.into(),
            |l, v| tr(l, match v { "integrated" => "settings.gpuIntegrated", "discrete" => "settings.gpuDiscrete", _ => "settings.gpuAuto" }).into(),
        ),
    );
    b.row(K("settings.gpuActive"), None, Ctl::Info(|_| crate::diag::gpu_line(), None));
    b.sec(K("settings.setupGuide"), Some("settings.setupGuideHint"));
    b.row(Label::None, None, Ctl::Actions(&[(K("settings.replaySetup"), Cmd::Wizard)]));
    b.sec(K("settings.testing"), None);
    b.row(K("settings.simulation"), Some("settings.simulationHint"), toggle!(simulation));
    b.row(K("settings.dnd"), Some("settings.dndHint"), toggle!(do_not_disturb));
    b.row(Label::Tri(["Тихі години", "Тихие часы", "Quiet hours"]), Some("Жодних сповіщень у цей час, крім системних.|Никаких уведомлений в это время, кроме системных.|No alerts at these hours, except the system's."), toggle!(quiet_hours));
    b.row(Label::Tri(["Від", "С", "From"]), None, seg(&["21", "22", "23", "0"], |s| s.quiet_from.to_string(), |s, v| s.quiet_from = v.parse().unwrap_or(23), |_, v| format!("{v}:00")));
    b.row(Label::Tri(["До", "До", "Until"]), None, seg(&["6", "7", "8", "9"], |s| s.quiet_to.to_string(), |s, v| s.quiet_to = v.parse().unwrap_or(8), |_, v| format!("{v}:00")));
    b.sec(K("settings.data"), None);
    b.row(K("settings.pollMinutes"), None, Ctl::Text(number!("5", 1, 120, u32, providers.poll_minutes)));
    b.row(K("settings.storage"), Some("settings.storageHint"), Ctl::Info(|_| data_dir(), Some((K("report.open"), Cmd::DataFolder))));
    // Portable JSON layout/config export & import using native COM file dialogs.
    b.row(
        Label::Bi("Sauvegarde portable", "Portable layout backup"),
        None,
        Ctl::Actions(&[
            (Label::Bi("Exporter…", "Export layout…"), Cmd::ExportLayout),
            (Label::Bi("Importer…", "Import layout…"), Cmd::ImportLayout),
        ]),
    );
    // shortcut: the capture status is the core's English diagnostic line, as in the Tauri app.
    b.row(K("settings.glassCapture"), Some("settings.glassCaptureHint"), Ctl::Info(|_| graphics::status(), None));
    b.sec(K("settings.safety"), None);
    b.row(K("settings.restoreNow"), Some("settings.restoreNowHint"), Ctl::Actions(&[(K("common.restore"), Cmd::Restore)]));
    b.row(K("settings.restoreQuit"), None, Ctl::Actions(&[(K("common.quit"), Cmd::Quit)]));

    // ------------------------------------------------ About
    b.tab = Tab::About;
    b.sec(Native(Text::UpdatesTitle), None);
    b.row(Label::None, None, Ctl::Custom(Custom::Update));
    b.sec(Native(Text::DiagTitle), Some("report.snapshotHint"));
    b.row(Label::None, None, Ctl::Custom(Custom::Diagnostics));
    b.sec(Raw("Nyxbar"), None);
    b.row(Label::Bi("Basé sur Lucent Obsidian (MIT)", "Built on Lucent Obsidian (MIT)"), None, Ctl::Actions(&[(Raw("github.com/Ayoub-Yone/Lucent-Obsidian"), Cmd::Url(GITHUB_URL))]));
    b.row(K("settings.thanks"), None, Ctl::Info(|_| BUG_REPORTERS.join(" · "), Some((K("report.open"), Cmd::Url(THANKS_URL)))));
    b.row(Native(Text::Credits), None, Ctl::Info(|_| "Orchard Core · BSD 3-Clause".into(), Some((K("report.open"), Cmd::Url(CREDITS_URL)))));
    b.t
}

/// A row's title: its label, or its section's when the control takes the whole row.
fn row_title(lang: Lang, i: usize) -> String {
    let tb = table();
    match tb.rows[i].label {
        Label::None => tb.secs[tb.rows[i].sec].title.text(lang),
        l => l.text(lang),
    }
}

/// The release notes of the `update` topic: its first 6 non-empty lines (Markdown bullets as « • »), each ellipsized
/// by its label. Pure.
fn update_notes(v: &serde_json::Value) -> Vec<String> {
    if !matches!(text(v, "state"), "available" | "downloading" | "verified" | "failed") {
        return Vec::new();
    }
    text(&v["release"], "notes")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(6)
        .map(|l| match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Some(rest) => format!("• {rest}"),
            None => l.trim_start_matches('#').trim().to_string(),
        })
        .collect()
}

/// Rows matching the sidebar search, best first: titles, hints and section names, in `lang` and English.
fn search(lang: Lang, q: &str) -> Vec<usize> {
    let tb = table();
    let all: Vec<usize> = (0..tb.rows.len()).collect();
    let mut hits = lucent_core::search::filter(all, q, |&i| {
        let r = &tb.rows[i];
        let sec = tb.secs[r.sec].title;
        let mut v = vec![row_title(lang, i), row_title(Lang::En, i), sec.text(lang), sec.text(Lang::En)];
        if let Some(h) = r.hint {
            v.push(note(lang, h).into());
            v.push(tr(Lang::En, h).into());
        }
        v
    });
    // One entry per title and tab (the four « Enabled » switches stay apart: their sections differ).
    let mut seen = std::collections::HashSet::new();
    hits.retain(|&i| seen.insert((row_title(lang, i), tb.rows[i].tab, tb.rows[i].sec)));
    hits.truncate(30);
    hits
}

// ---------------------------------------------------------------- the panel

/// What Settings needs to read besides the settings.
struct Ctx<'a> {
    lang: Lang,
    data: &'a Data,
    secrets: &'a [String],
}

/// What a frame of Settings asked of the app.
pub enum Do {
    /// Appearance now edits this bar (0 = all bars).
    Target(usize),
    Picker,
    Wizard,
    RestoreTaskbar,
    Quit,
    ResetHistory,
    /// Settings › Automations « Test »: the rule's toast with sample data.
    Test(&'static str),
    /// A recipe's layout, to save and load.
    Layout(Vec<Item>),
    Preset(String, Option<Box<Settings>>),
    /// Portable JSON layout/settings export dialog request (owner HWND).
    ExportLayout(isize),
    /// Portable JSON layout/settings import dialog request (owner HWND).
    ImportLayout(isize),
    /// Windows' dialog for a wallpaper file (owner HWND).
    WallpaperFile(isize),
    /// « Install and restart »: the verified installer.
    Install(std::path::PathBuf),
    /// Open (and keep open) the real Hidden Icons flyout on the dock while adjusting its icon size.
    PreviewTray,
}

pub struct Out {
    pub frame: Frame,
    /// The settings after this frame's edits, to save and apply.
    pub changed: Option<Settings>,
    pub close: bool,
    pub cmds: Vec<Do>,
}

#[derive(Default)]
struct Pending {
    changed: bool,
    close: bool,
    cmds: Vec<Do>,
    acts: Vec<Act>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    Search,
    Preset,
    /// A text field: row, which of a pair.
    Field(usize, u8),
    Place(Custom),
    Modules,
    Launcher,
}

/// A city or mosque found by the place search.
enum Place {
    City { name: String, lat: f64, lon: f64 },
    Mosque { slug: String, name: String },
}

/// A row's size: inline (control at the reading end) or the control below its label.
#[derive(Clone, Copy, Debug)]
struct Geo {
    h: f32,
    /// Two dials share a line: 1 = left half, 2 = right half (adds no height).
    pair: u8,
    below: bool,
    ctl: (f32, f32),
    label_w: f32,
}

struct State {
    /// Screens with a bar, and the one Appearance edits (0 = all bars, n = screen n).
    screens: usize,
    target: usize,
    tab: Tab,
    shown_tab: Option<Tab>,
    query: String,
    focus: Option<Focus>,
    edit: String,
    /// Caret of the focused field (one field has the keyboard at a time).
    caret: Caret,
    /// The focused control this frame: a press outside it commits the edit and blurs.
    zone: Option<[f32; 4]>,
    refocused: bool,
    grip: [f32; 4],
    /// Everything drawn this frame that answers the pointer: a press outside all of them drags the window.
    hot: Vec<[f32; 4]>,
    jump: Option<usize>,
    flash: Option<(usize, Instant)>,
    place: String,
    place_due: Option<Instant>,
    modules: String,
    /// Gaming: the « Launcher » sub-tab shows; the app looked for there, and the last one asked.
    launcher: bool,
    app: String,
    app_asked: String,
    preset_name: String,
    presets: crate::presets::Presets,
    preset_error: bool,
    remove_preset: Option<String>,
    confirm: Option<usize>,
    tested: Option<(&'static str, String)>,
    secrets: Vec<String>,
    hwnd: isize,
    /// Wrapped lines by text and width (hints, descriptions): measured once.
    wraps: HashMap<(String, u32), Vec<String>>,
}

pub struct SettingsPanel {
    pub panel: Panel,
    st: State,
    /// Draw again then (a search debounce, the end of a jump outline).
    pub wake: Option<Instant>,
    access: crate::a11y::Access,
}

impl SettingsPanel {
    /// Centred on `work` (the main dock's monitor work area, physical px), at most 1000 x 680 CSS px.
    #[allow(clippy::too_many_arguments)]
    pub fn new(event_loop: &ActiveEventLoop, gpus: &mut Vec<Gpu>, work: RECT, scale: f64, lang: Lang, topmost: bool, secrets: Vec<String>, tab: Tab) -> Result<SettingsPanel, String> {
        let room = |a: i32, b: i32| ((b - a) as f64 / scale) as f32 - 40.0;
        let card = (W.min(room(work.left, work.right)).max(640.0), H.min(room(work.top, work.bottom)).max(420.0));
        let (w, h) = ((card.0 as f64 * scale) as i32, (card.1 as f64 * scale) as i32);
        let pos = ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2);
        let mut panel = Panel::new(event_loop, gpus, pos, card, RADIUS, lang, "NyxbarSettings", false)?;
        panel.set_topmost(topmost);
        // Screen readers: the adapter must exist before the window is first shown.
        let access = crate::a11y::Access::new(event_loop, &panel.window);
        panel.show();
        // Text fields take the keyboard: Settings may be activated while it is open.
        crate::overlay::set_focusable(panel.hwnd, true);
        let hwnd = panel.hwnd.0 as isize;
        let st = State {
            screens: 1,
            target: 0,
            tab,
            shown_tab: None,
            query: String::new(),
            focus: None,
            edit: String::new(),
            caret: Caret::default(),
            zone: None,
            refocused: false,
            grip: [0.0; 4],
            hot: Vec::new(),
            jump: None,
            flash: None,
            place: String::new(),
            place_due: None,
            modules: String::new(),
            launcher: true,
            app: String::new(),
            app_asked: String::new(),
            presets: Default::default(),
            preset_name: String::new(),
            preset_error: false,
            remove_preset: None,
            confirm: None,
            tested: None,
            secrets,
            hwnd,
            wraps: HashMap::new(),
        };
        Ok(SettingsPanel { panel, st, wake: None, access })
    }

    /// Opened again (another « Settings »): to the front, on that tab.
    pub fn set_presets(&mut self, result: Result<crate::presets::Presets, String>) {
        self.st.preset_error = result.is_err();
        if let Ok(presets) = result {
            self.st.presets = presets;
            self.st.preset_name.clear();
            self.st.remove_preset = None;
        }
        self.panel.redraw();
    }

    /// The screens with a bar, and the bar these settings edit (0 = all).
    pub fn set_screens(&mut self, screens: usize, target: usize) {
        if (self.st.screens, self.st.target) != (screens, target) {
            (self.st.screens, self.st.target) = (screens, target);
            self.panel.redraw();
        }
    }

    /// Whether Settings is currently showing the Widgets tab.
    pub fn on_widgets_tab(&self) -> bool {
        self.st.tab == Tab::Widgets
    }

    pub fn show_tab(&mut self, tab: Option<Tab>) {
        if let Some(t) = tab {
            self.st.tab = t;
            self.st.launcher = true;
        }
        crate::overlay::set_focusable(self.panel.hwnd, true);
        self.panel.redraw();
    }

    /// Land on a row of the table: its tab, scrolled to it and outlined briefly (a widget's « Set up »).
    pub fn show_row(&mut self, row: usize) {
        self.st.go(row);
        crate::overlay::set_focusable(self.panel.hwnd, true);
        self.panel.redraw();
    }

    /// The line Settings shows under a rule after its « Test ».
    pub fn note_test(&mut self, rule: &'static str, line: String) {
        self.st.tested = Some((rule, line));
        self.panel.redraw();
    }

    pub fn set_locale(&mut self, lang: Lang) {
        self.st.wraps.clear();
        self.panel.set_locale(lang);
    }

    /// Input for the Settings window; a press on the title drags it.
    pub fn window_event(&mut self, event: &WindowEvent, key: Option<KeyIn>) {
        self.access.event(&self.panel.window, event);
        if let WindowEvent::Moved(p) = event {
            self.panel.moved((p.x, p.y));
            return;
        }
        if let WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } = event {
            // The title and an 8 px rim along every edge of the card move the window.
            let (c, (w, h)) = (self.panel.input.cursor, self.panel.card);
            let rim = !inside([crate::dock::PAD + 8.0, crate::dock::PAD + 8.0, w - 16.0, h - 16.0], c);
            // Every empty spot moves it too (titles, gaps between cards, the sidebar below the tabs).
            let empty = !self.st.hot.iter().any(|&r| inside(r, c));
            if rim || empty || inside(self.st.grip, c) {
                let _ = self.panel.window.drag_window();
                return;
            }
        }
        if self.panel.window_event(event, key) {
            self.panel.redraw();
        }
    }

    /// `style.settings` = the app's; `data` = the main dock's (search results, secrets, calendar status).
    pub fn draw(&mut self, style: &Style, data: &Data) -> Out {
        let lang = style.lang;
        let mut s = style.settings.clone();
        let mut p = Pending::default();
        if let Some(names) = data.get("secrets").as_array() {
            self.st.secrets = names.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        }
        // The screen reader focused or pressed a control.
        if let Ok(mut q) = self.access.requests.lock() {
            for (i, click) in q.drain(..) {
                self.panel.input.kb_focus = Some(i);
                self.panel.input.kb_activate |= click;
            }
        }
        for k in std::mem::take(&mut self.panel.input.keys) {
            // No field typing: Tab / Shift+Tab walk the controls, Space / Enter press, Left / Right move a slider.
            if self.st.focus.is_none() {
                let inp = &mut self.panel.input;
                let n = inp.kb_total.max(1);
                match &k {
                    KeyIn::Tab => { inp.kb_focus = Some(inp.kb_focus.map_or(0, |i| (i + 1) % n)); continue; }
                    KeyIn::BackTab => { inp.kb_focus = Some(inp.kb_focus.map_or(n - 1, |i| (i + n - 1) % n)); continue; }
                    KeyIn::Enter if inp.kb_focus.is_some() => { inp.kb_activate = true; continue; }
                    KeyIn::Text(t) if t == " " && inp.kb_focus.is_some() => { inp.kb_activate = true; continue; }
                    KeyIn::Left if inp.kb_focus.is_some() => { inp.kb_step = -1.0; continue; }
                    KeyIn::Right if inp.kb_focus.is_some() => { inp.kb_step = 1.0; continue; }
                    KeyIn::Escape if inp.kb_focus.is_some() => { inp.kb_focus = None; continue; }
                    _ => {}
                }
            }
            self.st.key(k, &mut s, &mut p, lang);
        }
        // The canvas stays dark whatever the dock theme is (SettingsModal's obsidian tokens), with the user's accent.
        let dark = theme::theme("obsidian", &s.accent);
        let look = Style { settings: style.settings, theme: &dark, size: style.size, lang };
        let st = &mut self.st;
        let mut frame = self.panel.draw(&look, data, |ui, r| st.paint(ui, r, &mut s, data, &mut p, lang));
        frame.acts.append(&mut p.acts);
        let title = lucent_core::i18n::ui_dyn(lang, "settings.title").unwrap_or("Nyxbar");
        self.access.update(title, &frame.a11y, self.panel.scale, self.panel.input.kb_focus);
        if frame.moving || p.changed {
            self.panel.redraw();
        }
        self.wake = [self.st.place_due, self.st.flash.map(|(_, at)| at + FLASH)].into_iter().flatten().min();
        Out { frame, changed: p.changed.then_some(s), close: p.close, cmds: p.cmds }
    }
}

/// `text` broken into lines at most `w` wide (weight 400).
pub fn wrap_lines(ui: &mut Ui, text: &str, size: f32, w: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(last) = out.last_mut() {
            let joined = format!("{last} {word}");
            if ui.measure(&joined, size, 400) <= w {
                *last = joined;
                continue;
            }
        }
        // A word wider than the line (Chinese and Japanese have no spaces) breaks between characters.
        let mut cur = String::new();
        for ch in word.chars() {
            cur.push(ch);
            if cur.chars().count() > 1 && ui.measure(&cur, size, 400) > w {
                cur.pop();
                out.push(std::mem::take(&mut cur));
                cur.push(ch);
            }
        }
        out.push(cur);
    }
    out
}

/// Pill widths laid out on lines at most `w` wide: (offset, line) per pill, and the number of lines.
fn wrap(widths: &[f32], w: f32) -> (Vec<(f32, usize)>, usize) {
    let (mut x, mut line) = (0.0f32, 0usize);
    let mut out = Vec::with_capacity(widths.len());
    for &pw in widths {
        if x > 0.0 && x + pw > w {
            x = 0.0;
            line += 1;
        }
        out.push((x, line));
        x += pw + 6.0;
    }
    (out, line + 1)
}

fn pill_w(ui: &mut Ui, label: &str, dot: bool) -> f32 {
    if label.is_empty() {
        return PILL_H;
    }
    ui.measure(label, 12.0, 500) + 24.0 + if dot { 16.0 } else { 0.0 }
}

fn pills_h(lines: usize) -> f32 {
    lines as f32 * PILL_H + lines.saturating_sub(1) as f32 * 6.0
}

/// The 2.x look's white veils and hairlines at alpha `a`: dark on a light theme, where white would not show.
fn veil(t: &theme::Theme, a: f32) -> Rgba {
    let ink = if t.text[0] > 0.5 { 1.0 } else { 0.0 };
    [ink, ink, ink, a]
}

/// A recessed area (sidebar, segmented track): black at alpha `a`, a third of it on a light theme.
fn sink(t: &theme::Theme, a: f32) -> Rgba {
    [0.0, 0.0, 0.0, if t.text[0] > 0.5 { a } else { a / 3.0 }]
}

/// Pills `(label, swatch, on)` in `area`, wrapped onto lines; `end`: a single line packed toward the reading end.
/// The one clicked.
fn pills(ui: &mut Ui, area: [f32; 4], items: &[(String, Option<Rgba>, bool)], end: bool) -> Option<usize> {
    pills_in(ui, area, items, end, false)
}

/// `seg`: a choice of one on a single line is a 2.x segmented control (one dark track, the pick lit with a hairline).
pub(crate) fn pills_in(ui: &mut Ui, area: [f32; 4], items: &[(String, Option<Rgba>, bool)], end: bool, seg: bool) -> Option<usize> {
    let t = ui.t().clone();
    let widths: Vec<f32> = items.iter().map(|(l, d, _)| pill_w(ui, l, d.is_some())).collect();
    let (pos, lines) = wrap(&widths, area[2]);
    let total = widths.iter().sum::<f32>() + 6.0 * widths.len().saturating_sub(1) as f32;
    let shift = if end && lines == 1 { (area[2] - total).max(0.0) } else { 0.0 };
    let seg = seg && lines == 1;
    if seg {
        let x = ui.at(area, shift - 3.0, total + 6.0);
        ui.quad(Quad::new(x, area[1] - 3.0, total + 6.0, PILL_H + 6.0, sink(&t, 0.22)).radius(PILL_H / 2.0 + 3.0).border(1.0, veil(&t, 0.08)));
    }
    let mut hit = None;
    for (k, ((label, dot, on), (off, line))) in items.iter().zip(pos).enumerate() {
        let w = widths[k];
        let b = [ui.at(area, shift + off, w), area[1] + line as f32 * (PILL_H + 6.0), w, PILL_H];
        if seg {
            if *on {
                ui.quad(Quad::new(b[0], b[1], w, PILL_H, veil(&t, 0.13)).radius(PILL_H / 2.0).border(1.0, veil(&t, 0.16)));
            } else if ui.hovered(b) {
                ui.quad(Quad::new(b[0], b[1], w, PILL_H, veil(&t, 0.05)).radius(PILL_H / 2.0));
            }
        } else {
            let fill = if *on { t.accent } else if ui.hovered(b) { t.card_hover } else { t.track };
            ui.quad(Quad::new(b[0], b[1], w, PILL_H, fill).radius(PILL_H / 2.0));
        }
        let ink = if *on && !seg { theme::ink_on(t.accent) } else if seg && !*on { t.muted } else { t.text };
        let mut start = 0.0;
        if let Some(c) = dot {
            let d = 12.0;
            let dx = if label.is_empty() { (w - d) / 2.0 } else { 11.0 };
            let x = ui.at(b, dx, d);
            ui.quad(Quad::new(x, b[1] + (PILL_H - d) / 2.0, d, d, *c).radius(d / 2.0).border(if *on { 2.0 } else { 1.0 }, with_alpha(ink, if *on { 0.95 } else { 0.3 })));
            start = dx + d - 6.0;
        }
        if !label.is_empty() {
            ui.label(label, 12.0, 500, ui.at(b, start, w - start), w - start, b[1] + PILL_H / 2.0, Align::Center, ink);
        }
        if ui.clicked(b) {
            hit = Some(k);
        }
    }
    hit
}

const DESIGN_COLS: usize = 3;
const DESIGN_H: f32 = 106.0;
const WALL_COLS: usize = 4;
const WEB_COLS: usize = 3;
const LOGO_COLS: usize = 5;
const WALL_H: f32 = 108.0;

/// A design mode: its bar in miniature over a bit of desktop, drawn from the very values it sets. True on a click.
fn design_card(ui: &mut Ui, r: [f32; 4], id: &str, on: bool, lang: Lang) -> bool {
    let t = ui.t().clone();
    let hover = ui.hovered(r);
    let mut s = Settings::default();
    crate::designs::apply(&mut s, id);
    let look = theme::theme(&s.theme, &s.accent);
    let screen = [r[0], r[1], r[2], r[3] - 24.0];
    let sky = if look.surface[0] + look.surface[1] + look.surface[2] > 2.0 { [[0.55, 0.74, 0.96, 1.0], [0.72, 0.78, 0.97, 1.0], [0.93, 0.8, 0.88, 1.0]] } else { [[0.09, 0.2, 0.46, 1.0], [0.28, 0.2, 0.55, 1.0], [0.55, 0.25, 0.46, 1.0]] };
    ui.quad(Quad::new(screen[0], screen[1], screen[2], screen[3], sky[0]).radius(10.0).ramp(2.0, [0.0, 0.5, 1.0], sky));

    // The bar at a third of its size: Start, five apps, two widgets and the clock.
    let k = 0.36;
    let size = theme::bar_size(&s);
    let (bh, icon) = (size.height * k, size.icon * k * s.icon_scale as f32);
    let full = s.full_width;
    let slot = (size.icon + 14.0) * k;
    let (apps, tile) = (5.0, 26.0 * k + 6.0);
    // The modes with widgets of their own fill the width: their very row, in miniature.
    let row = (!full).then(|| crate::designs::stock_layout(id)).flatten();
    let units = |i: &crate::widgets::Item| if i.span == crate::widgets::Span::Auto { 0.45 } else { i.span.units() };
    let packed = if row.is_some() { screen[2] - 14.0 } else { slot * (apps + 1.0) + 2.0 * tile + 14.0 };
    let bw = if full { screen[2] } else { packed.min(screen[2] - 12.0) };
    let by = screen[1] + screen[3] - bh - if full { 0.0 } else { 6.0 };
    let bar = [screen[0] + (screen[2] - bw) / 2.0, by, bw, bh];
    let glass = look.body != theme::Body::Pure;
    let body = if look.id == "transparent" { [1.0, 1.0, 1.0, 0.06] } else if glass && theme::clear_glass(&look.id) { [1.0, 1.0, 1.0, 0.17] } else { look.surface };
    let round = if full { 0.0 } else { (s.dock_radius as f32 * k).min(bh / 2.0) };
    if full {
        // The screen's own lower corners cut the bar.
        ui.quad(Quad::new(bar[0], bar[1], bar[2], bar[3], body).radius(10.0));
        ui.quad(Quad::new(bar[0], bar[1], bar[2], bar[3] / 2.0, body));
    } else {
        ui.quad(Quad::new(bar[0], bar[1], bar[2], bar[3], body).radius(round).border(1.0, if glass { [1.0, 1.0, 1.0, 0.42] } else { [1.0, 1.0, 1.0, 0.08] }));
    }
    let cy = bar[1] + bh / 2.0;
    let group = slot * (apps + 1.0);
    // Width of one unit, and the widgets before Start.
    let unit = row.as_ref().map_or(0.0, |row| {
        let n: f32 = row.iter().filter(|i| i.widget != "apps").map(units).sum();
        (bw - 10.0 - group - 2.0 * row.len() as f32) / n.max(1.0)
    });
    let before: f32 = row.iter().flatten().take(s.start_slot as usize).map(|i| units(i) * unit + 2.0).sum();
    let x0 = before + match (full, s.bar_align.as_str()) {
        (true, "left") => bar[0] + 4.0,
        (true, "center") => bar[0] + (bar[2] - group) / 2.0,
        _ => bar[0] + 5.0,
    };
    let buttons = theme::Buttons::parse(&s.button_fill);
    let dressed = theme::Theme { buttons, ..look.clone() };
    if s.start_button_windows_logo {
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let p = icon * 0.44;
            ui.quad(Quad::new(x0 + slot / 2.0 - p - 0.3 + dx * (p + 0.8), cy - p - 0.3 + dy * (p + 0.8), p, p, [0.2, 0.62, 0.95, 1.0]));
        }
    } else {
        ui.quad(Quad::new(x0 + (slot - icon * 1.1) / 2.0, cy - icon * 0.55, icon * 1.1, icon * 1.1, with_alpha(look.text, 0.9)).radius(icon * 0.55));
    }
    const APPS: [Rgba; 5] = [[1.0, 0.72, 0.2, 1.0], [0.16, 0.66, 0.98, 1.0], [0.2, 0.8, 0.5, 1.0], [0.96, 0.35, 0.42, 1.0], [0.62, 0.42, 0.98, 1.0]];
    for (n, c) in APPS.iter().enumerate() {
        let cx = x0 + slot * (n as f32 + 1.5);
        if s.icon_tiles != "none" {
            let side = icon * 1.4;
            let fill = if s.icon_tiles == "accent" { with_alpha(look.accent, 0.5) } else { with_alpha(look.text, 0.2) };
            ui.quad(Quad::new(cx - side / 2.0, cy - side / 2.0, side, side, fill).radius(side * 0.26));
        }
        ui.quad(Quad::new(cx - icon / 2.0, cy - icon / 2.0, icon, icon, *c).radius(icon * 0.26));
        let (active, edge) = (n == 1, bar[1] + bh);
        let mark = if active { look.accent } else { look.muted };
        match s.indicator_style.as_str() {
            "none" => {}
            "wide" if n < 3 => ui.quad(Quad::new(cx - slot * 0.4, edge - 1.4, slot * 0.8, 1.2, look.accent)),
            "dot" if n < 3 => ui.quad(Quad::new(cx - 0.9, edge - 2.6, 1.8, 1.8, if active { look.text } else { look.muted }).radius(0.9)),
            "line" | "glow" if n < 3 => {
                let w = if active { 6.0 } else { 2.4 };
                ui.quad(Quad::new(cx - w / 2.0, edge - 2.2, w, 1.4, mark).radius(0.7));
            }
            _ => {}
        }
    }
    // The widgets' tiles after the apps, or against the far end.
    let shape = crate::widgets::button_radius(&s.button_shape, s.dock_radius as f32, &size) * k;
    let end = bar[0] + bar[2] - if full { 4.0 } else { 5.0 };
    let mut tiles: Vec<(f32, f32)> = (0..2).map(|n| (end - (n as f32 + 1.0) * (tile + 2.0) + 2.0, tile)).collect();
    if let Some(row) = &row {
        tiles.clear();
        let mut x = bar[0] + 5.0;
        for (n, i) in row.iter().enumerate() {
            if n == s.start_slot as usize {
                x = x0 + group + 2.0;
            }
            if i.widget != "apps" {
                tiles.push((x, units(i) * unit));
                x += units(i) * unit + 2.0;
            }
        }
    }
    for (x, tile) in tiles {
        let h = if s.dense_tiles { bh - 2.4 } else { bh * 0.72 };
        if let Some((fill, ring)) = dressed.buttons.paint(&dressed, false) {
            let fill = if glass && theme::clear_glass(&look.id) && buttons == theme::Buttons::Theme { with_alpha([1.0; 4], 0.14) } else { fill };
            ui.quad(Quad::new(x, cy - h / 2.0, tile, h, fill).radius(shape.min(h / 2.0)).border(0.6, ring));
        }
        for (line, share) in [(-1.6f32, 0.62f32), (1.6, 0.44)] {
            let w = (tile * share).min(13.0);
            ui.quad(Quad::new(x + (tile - w) / 2.0, cy + line - 0.6, w, 1.2, with_alpha(look.text, 0.85)).radius(0.6));
        }
    }
    let rim = if on { t.accent } else { veil(&t, if hover { 0.3 } else { 0.12 }) };
    ui.quad(Quad::new(screen[0], screen[1], screen[2], screen[3], [0.0; 4]).radius(10.0).border(if on { 2.0 } else { 1.0 }, rim));
    ui.label(tri(lang, crate::designs::name(id)), 12.0, if on { 600 } else { 500 }, r[0], r[2], r[1] + r[3] - 10.0, Align::Center, if on || hover { t.text } else { t.muted });
    ui.clicked(r)
}

/// The name of a logo under its card.
fn logo_name(id: &str) -> [&'static str; 3] {
    match id {
        "heart" => ["Серце", "Сердце", "Heart"],
        "flame" => ["Вогонь", "Огонь", "Flame"],
        "star" => ["Зоря", "Звезда", "Star"],
        "wave" => ["Хвиля", "Волна", "Wave"],
        "orbit" => ["Орбіта", "Орбита", "Orbit"],
        "cat" => ["Кіт", "Кот", "Cat"],
        "crystal" => ["Кристал", "Кристалл", "Crystal"],
        "infinity" => ["Безмежність", "Бесконечность", "Infinity"],
        "squares" => ["Плитки", "Плитки", "Squares"],
        "eye" => ["Нічне око", "Ночной глаз", "Night eye"],
        "gamepad" => ["Геймпад", "Геймпад", "Gamepad"],
        "crosshair" => ["Приціл", "Прицел", "Crosshair"],
        "bolt" => ["Блискавка", "Молния", "Bolt"],
        "windows" => ["Windows", "Windows", "Windows"],
        _ => ["Літера C", "Буква C", "Letter C"],
    }
}

/// A wallpaper: its picture (or a glyph for the user's own file) and its name. True on a click.
fn wall_card(ui: &mut Ui, r: [f32; 4], scene: Option<&str>, g: Option<char>, name: &str, on: bool) -> bool {
    let t = ui.t().clone();
    let hover = ui.hovered(r);
    let pic = [r[0], r[1], r[2], r[3] - 22.0];
    ui.quad(Quad::new(pic[0], pic[1], pic[2], pic[3], veil(&t, 0.08)).radius(8.0));
    if let Some(id) = scene {
        ui.loaded_icon(&format!("wall:{id}"), pic);
    }
    if let Some(g) = g {
        if scene.is_some() {
            ui.quad(Quad::new(pic[0] + 5.0, pic[1] + 5.0, 20.0, 20.0, [0.0, 0.0, 0.0, 0.5]).radius(10.0));
            ui.glyph(g, 10.0, pic[0] + 15.0, pic[1] + 15.0, [1.0; 4]);
        } else {
            ui.glyph(g, 22.0, pic[0] + pic[2] / 2.0, pic[1] + pic[3] / 2.0, t.muted);
        }
    }
    let rim = if on { t.accent } else { veil(&t, if hover { 0.35 } else { 0.0 }) };
    ui.quad(Quad::new(pic[0] - 1.0, pic[1] - 1.0, pic[2] + 2.0, pic[3] + 2.0, [0.0; 4]).radius(4.0).border(if on { 2.5 } else { 1.0 }, rim));
    ui.label(name, 11.5, if on { 600 } else { 500 }, r[0], r[2], r[1] + r[3] - 9.0, Align::Center, if on || hover { t.text } else { t.muted });
    ui.clicked(r)
}

impl State {
    fn wrap_text(&mut self, ui: &mut Ui, text: &str, size: f32, w: f32) -> Vec<String> {
        let key = (format!("{size}|{text}"), w.to_bits());
        if let Some(l) = self.wraps.get(&key) {
            return l.clone();
        }
        let out = wrap_lines(ui, text, size, w);
        if self.wraps.len() > 600 {
            self.wraps.clear();
        }
        self.wraps.insert(key, out.clone());
        out
    }

    fn go(&mut self, i: usize) {
        self.tab = table().rows[i].tab;
        self.launcher = is_launcher(&table().secs[table().rows[i].sec]);
        self.jump = Some(i);
        self.query.clear();
        self.focus = None;
        self.confirm = None;
    }

    /// The edit of row `i` into the settings (a secret goes to the DPAPI store).
    fn commit(&mut self, i: usize, sub: u8, s: &mut Settings, p: &mut Pending) {
        let v = std::mem::take(&mut self.edit);
        let f = match table().rows[i].ctl {
            Ctl::Text(f) => f,
            Ctl::Pair(a, b) => {
                if sub == 0 {
                    a
                } else {
                    b
                }
            }
            Ctl::Secret(name) => {
                if !v.trim().is_empty() {
                    p.acts.push(Act::Secret(name, v));
                }
                return;
            }
            _ => return,
        };
        let before = (f.get)(s);
        (f.set)(s, &v);
        if (f.get)(s) != before {
            p.changed = true;
        }
    }

    /// Focus leaves: a text field keeps its edit, a secret not saved with Enter / Save is dropped.
    fn blur(&mut self, s: &mut Settings, p: &mut Pending) {
        if let Some(Focus::Field(i, sub)) = self.focus {
            if matches!(table().rows[i].ctl, Ctl::Secret(_)) {
                self.edit.clear();
            } else {
                self.commit(i, sub, s, p);
            }
        }
        self.focus = None;
    }

    fn save_preset(&mut self, s: &Settings, p: &mut Pending) {
        let name = self.preset_name.trim();
        self.preset_error = name.is_empty() || name.chars().count() > 64 || self.presets.contains_key(name);
        if !self.preset_error {
            self.focus = None;
            self.confirm = None;
            p.cmds.push(Do::Preset(name.into(), Some(Box::new(s.clone()))));
        }
    }

    fn focus_on(&mut self, f: Focus, initial: String, s: &mut Settings, p: &mut Pending) {
        if self.focus != Some(f) {
            self.blur(s, p);
            self.focus = Some(f);
            self.edit = initial;
            self.caret = Caret::default();
        }
        self.refocused = true;
    }

    fn key(&mut self, k: KeyIn, s: &mut Settings, p: &mut Pending, lang: Lang) {
        match self.focus {
            Some(Focus::Field(i, sub)) => match k {
                KeyIn::Enter | KeyIn::Tab => {
                    self.commit(i, sub, s, p);
                    self.focus = None;
                }
                KeyIn::Escape => {
                    self.edit.clear();
                    self.focus = None;
                }
                // A key is never copied out of its field (an HTML password input refuses it too).
                KeyIn::Copy | KeyIn::Cut if matches!(table().rows[i].ctl, Ctl::Secret(_)) => {}
                k => {
                    self.caret.key(&mut self.edit, &k);
                }
            },
            Some(f) => {
                if k == KeyIn::Enter {
                    match f {
                        Focus::Search => {
                            if let Some(&i) = search(lang, &self.query).first() {
                                self.go(i);
                            }
                        }
                        Focus::Preset => self.save_preset(s, p),
                        Focus::Place(_) => self.place_due = Some(Instant::now()),
                        _ => {}
                    }
                    return;
                }
                let buf = match f {
                    Focus::Search => &mut self.query,
                    Focus::Preset => &mut self.preset_name,
                    Focus::Place(_) => &mut self.place,
                    Focus::Launcher => &mut self.app,
                    _ => &mut self.modules,
                };
                match k {
                    // Escape clears the field first, then leaves it.
                    KeyIn::Escape if buf.is_empty() => self.focus = None,
                    KeyIn::Escape => buf.clear(),
                    k => {
                        if !self.caret.key(buf, &k) {
                            return;
                        }
                    }
                }
                if matches!(f, Focus::Place(_)) {
                    self.place_due = Some(Instant::now() + DEBOUNCE);
                }
            }
            None if k == KeyIn::Escape => p.close = true,
            None => {}
        }
    }

    fn paint(&mut self, ui: &mut Ui, r: [f32; 4], s: &mut Settings, data: &Data, p: &mut Pending, lang: Lang) {
        self.zone = None;
        self.refocused = false;
        self.hot.clear();
        let secrets = std::mem::take(&mut self.secrets);
        let c = Ctx { lang, data, secrets: &secrets };
        self.sidebar(ui, r, s, p, lang);
        self.pane(ui, r, s, &c, p);
        self.secrets = secrets;
        // A press outside the focused control commits its edit and leaves it.
        if let Some((x, y, _)) = ui.input.press {
            if !self.refocused && self.focus.is_some() && !self.zone.is_some_and(|z| inside(z, (x, y))) {
                self.blur(s, p);
            }
        }
        if self.place_due.is_some_and(|d| Instant::now() >= d) {
            self.place_due = None;
            self.search_place(s, p, lang);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, r: [f32; 4], s: &mut Settings, p: &mut Pending, lang: Lang) {
        let t = ui.t().clone();
        // Matte see-through column: the window's frosted glass shows, only a faint veil on it; the pane beside it
        // carries the solid surface (System Settings: tinted sidebar, opaque content).
        // 2.x look: one solid window, the sidebar a floating card inset by 8 (radius concentric: 26 - 8).
        ui.quad(Quad::new(r[0], r[1], r[2], r[3], [t.card[0], t.card[1], t.card[2], t.card[3].max(0.82)]).radius(RADIUS));
        let sb = [ui.at(r, 8.0, SIDE - 16.0), r[1] + 8.0, SIDE - 16.0, r[3] - 16.0];
        ui.quad(Quad::new(sb[0], sb[1], sb[2], sb[3], sink(&t, 0.16)).radius(RADIUS - 8.0).border(1.0, veil(&t, 0.08)));
        let pad = 14.0;
        let iw = sb[2] - 2.0 * pad;
        let title = "Nyxbar";
        let ty = sb[1] + 28.0;
        let tw = ui.measure(title, 16.0, 700).min(iw);
        let tx = ui.at(sb, pad, tw);
        ui.label(title, 16.0, 700, tx, tw, ty, Align::Start, t.text);
        self.grip = [tx - 6.0, ty - 16.0, tw + 12.0, 32.0];
        // The update check, then the version chip, beside the name (2.x header).
        let b = [ui.at(sb, pad + tw + 4.0, 24.0), ty - 12.0, 24.0, 24.0];
        self.hot.push(b);
        if ui.icon_button(b, glyph::REFRESH, 11.0, t.muted, None) {
            // The check runs where its answer shows.
            p.acts.push(Act::UpdateCheck);
            self.tab = Tab::About;
            self.confirm = None;
        }
        let v = format!("v{}", env!("CARGO_PKG_VERSION"));
        let vw = ui.measure(&v, 10.5, 600) + 12.0;
        let vx = ui.at(sb, pad + tw + 32.0, vw);
        ui.quad(Quad::new(vx, ty - 9.0, vw, 18.0, veil(&t, 0.06)).radius(9.0).border(1.0, veil(&t, 0.1)));
        ui.label_ltr(&v, 10.5, 600, vx, vw, ty, Align::Center, t.muted);
        let f = [ui.at(sb, pad, iw), ty + 24.0, iw, FIELD_H];
        let focused = self.focus == Some(Focus::Search);
        ui.text_field(f, &self.query, tr(lang, "settings.search"), focused.then_some(&mut self.caret), 12.5);
        self.hot.push(f);
        if focused {
            self.zone = Some(f);
        }
        if ui.clicked(f) {
            self.focus_on(Focus::Search, String::new(), s, p);
        }
        let top = f[1] + FIELD_H + 12.0;
        let bottom = sb[1] + sb[3] - 8.0;
        let area = [sb[0] + 6.0, top, sb[2] - 12.0, bottom - top];
        if !self.query.trim().is_empty() {
            let hits = search(lang, &self.query);
            if hits.is_empty() {
                ui.label(tr(lang, "settings.noMatch"), 12.0, 400, area[0], area[2], top + 16.0, Align::Center, t.muted);
            }
            let mut go = None;
            self.hot.push(area);
            ui.scroll(RESULTS, area, hits.len() as f32 * 44.0, |ui, off| {
                for (n, &i) in hits.iter().enumerate() {
                    let y = area[1] + n as f32 * 44.0 - off;
                    let row = [area[0], y, area[2], 42.0];
                    if ui.row(row) {
                        go = Some(i);
                    }
                    let w = area[2] - 20.0;
                    let x = ui.at(row, 10.0, w);
                    ui.label(&row_title(lang, i), 12.5, 500, x, w, y + 15.0, Align::Start, t.text);
                    ui.label(tab_label(lang, table().rows[i].tab), 10.5, 400, x, w, y + 30.0, Align::Start, t.faint);
                }
            });
            if let Some(i) = go {
                self.go(i);
            }
        } else {
            let mut pick = None;
            ui.clipped(area, |ui| {
                let mut y = top;
                for (group, items) in NAV {
                    let shown: Vec<Tab> = items.iter().copied().filter(|t| !s.simple_settings || SIMPLE_TABS.contains(t)).collect();
                    if shown.is_empty() {
                        continue;
                    }
                    ui.label(&tr(lang, group).to_uppercase(), 10.0, 600, ui.at(sb, pad, iw), iw, y + 8.0, Align::Start, t.faint);
                    y += 20.0;
                    for &tab in shown.iter() {
                        let row = [area[0], y, area[2], 32.0];
                        self.hot.push(row);
                        let on = tab == self.tab;
                        // 2.x: the current tab is a lit glass row with a hairline, never an accent fill.
                        if on {
                            ui.quad(Quad::new(row[0], row[1], row[2], row[3], veil(&t, 0.09)).radius(10.0).border(1.0, veil(&t, 0.12)));
                        } else if ui.hovered(row) {
                            ui.quad(Quad::new(row[0], row[1], row[2], row[3], veil(&t, 0.05)).radius(10.0));
                        }
                        // Icon tile: 22 px, its corners rounded in the picture (≈ radius 6: row 8 - padding 5, concentric).
                        let tile = [ui.at(row, 6.0, 22.0), y + 5.0, 22.0, 22.0];
                        if !ui.loaded_icon(nav_key(tab), tile) {
                            ui.quad(Quad::new(tile[0], tile[1], tile[2], tile[3], nav_tint(tab)).radius(6.0));
                        }
                        let lw = row[2] - 44.0;
                        ui.label(tab_label(lang, tab), 12.5, if on { 600 } else { 500 }, ui.at(row, 36.0, lw), lw, y + 16.0, Align::Start, t.text);
                        if ui.clicked(row) {
                            pick = Some(tab);
                        }
                        y += 34.0;
                    }
                    y += 6.0;
                }
            });
            if let Some(tab) = pick {
                self.tab = tab;
                self.confirm = None;
            }
        }
    }

    fn sec_desc(&self, sec: &Sec, s: &Settings, lang: Lang) -> Option<String> {
        let d = sec.desc?;
        Some(if d == "modules.desc" {
            let total = picker::CATALOG.len();
            let on = picker::CATALOG.iter().filter(|m| !s.disabled_modules.iter().any(|x| x == m.id)).count();
            ui_fill(lang, d, &[("on", &on.to_string()), ("total", &total.to_string())])
        } else {
            note(lang, d).to_string()
        })
    }

    fn hint(&self, row: &Row, lang: Lang) -> Option<(String, bool)> {
        if let (Ctl::Rule(rule, ..), Some((tested, line))) = (row.ctl, &self.tested) {
            if rule == *tested {
                return Some((line.clone(), true));
            }
        }
        if matches!(row.label, Label::Key("settings.searchHotkey")) && lucent_core::win32::sentinel::search_hotkey_status() == "taken" {
            return Some((tr(lang, "settings.searchHotkeyTaken").to_string(), true));
        }
        if matches!(row.label, Label::Key("sysmenu.bulge" | "settings.iconMagnify")) && crate::motion::reduced() {
            return Some((lucent_core::i18n::bi(lang, "En pause : les effets d'animation de Windows sont désactivés", "Paused: Windows' animation effects are off").to_string(), true));
        }
        if matches!(row.label, Label::Bi(_, "Glass notch over games")) {
            return Some((lucent_core::i18n::bi(lang, "Réduit un peu les images par seconde, et NVIDIA ne peut plus enregistrer le jeu", "Lowers the frame rate a little, and NVIDIA can no longer record the game").to_string(), false));
        }
        if matches!(row.ctl, Ctl::Custom(Custom::Wallpapers)) {
            if let Some(e) = crate::wallpaper::problem() {
                return Some((format!("{} {e}", tri(lang, ["Не вдалося показати шпалери:", "Не удалось показать обои:", "The wallpaper could not be shown:"])), true));
            }
        }
        row.hint.map(|h| (note(lang, h).to_string(), false))
    }

    fn place_results(&self, kind: Custom, s: &Settings, c: &Ctx) -> (Vec<(String, String, Place)>, bool) {
        let q = self.place.trim();
        if q.chars().count() < 2 {
            return (Vec::new(), false);
        }
        if kind == Custom::Prayer && s.prayer.source == "mawaqit" {
            if let Some(slug) = prayer_times::mawaqit_slug(q) {
                return (vec![(slug.clone(), "mawaqit.net".into(), Place::Mosque { name: slug.clone(), slug })], false);
            }
            let v = c.data.get("mosques");
            if text(v, "query") != q {
                return (Vec::new(), false);
            }
            let found = list(v, "list").iter().map(|m| (text(m, "name").to_string(), text(m, "location").to_string(), Place::Mosque { slug: text(m, "slug").into(), name: text(m, "name").into() })).collect();
            return (found, !v["error"].is_null());
        }
        let v = c.data.get("geocode");
        let target = if kind == Custom::Prayer { "prayer" } else { "weather" };
        if text(v, "target") != target || text(v, "query") != q {
            return (Vec::new(), false);
        }
        let found = list(v, "places")
            .iter()
            .map(|pl| {
                let sub = [text(pl, "admin"), text(pl, "country")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ");
                let place = Place::City { name: text(pl, "name").into(), lat: num(pl, "latitude").unwrap_or(0.0), lon: num(pl, "longitude").unwrap_or(0.0) };
                (text(pl, "name").to_string(), sub, place)
            })
            .collect();
        (found, !v["error"].is_null())
    }

    fn search_place(&self, s: &Settings, p: &mut Pending, lang: Lang) {
        let Some(Focus::Place(kind)) = self.focus else { return };
        let q = self.place.trim().to_string();
        if q.chars().count() < 2 {
            return;
        }
        match kind {
            Custom::Prayer if s.prayer.source == "mawaqit" => {
                if prayer_times::mawaqit_slug(&q).is_none() {
                    p.acts.push(Act::Mosques(q));
                }
            }
            Custom::Prayer => p.acts.push(Act::Geocode("prayer", q, lang.code())),
            _ => p.acts.push(Act::Geocode("weather", q, lang.code())),
        }
    }

    /// The control's own size when it sits beside its label.
    fn natural(&mut self, ui: &mut Ui, row: &Row, s: &Settings, c: &Ctx) -> (f32, f32) {
        let lang = c.lang;
        match row.ctl {
            Ctl::Toggle(..) => (46.0, 26.0),
            Ctl::Rule(..) => (46.0 + 10.0 + pill_w(ui, tr(lang, "common.test"), false), PILL_H),
            // The accent hue keeps its rainbow track beside its label; every other slider takes its own line.
            Ctl::Slider { get, .. } if get as usize == (accent_hue as GetF) as usize => (250.0, 20.0),
            Ctl::Slider { .. } => (f32::MAX, 20.0),
            Ctl::Text(_) => (260.0, FIELD_H),
            Ctl::Pair(..) => (308.0, FIELD_H),
            Ctl::Secret(_) => (300.0, FIELD_H),
            Ctl::Seg { values, name, dot, .. } => {
                let w: f32 = values.iter().map(|v| pill_w(ui, &name(lang, v), dot.is_some())).sum();
                (w + 6.0 * values.len().saturating_sub(1) as f32, PILL_H)
            }
            Ctl::Actions(list) => {
                let w: f32 = list.iter().map(|(l, _)| pill_w(ui, &l.text(lang), false)).sum();
                (w + 6.0 * list.len().saturating_sub(1) as f32, PILL_H)
            }
            Ctl::Info(f, btn) => {
                let tw = ui.measure(&f(c), 12.0, 400).min(320.0);
                let bw = btn.map_or(0.0, |(l, _)| pill_w(ui, &l.text(lang), false) + 8.0);
                (tw + bw, PILL_H)
            }
            Ctl::Custom(k) => (f32::MAX, self.custom_h(k, s, c)),
        }
    }

    /// The control's height across the whole row.
    fn below_h(&mut self, ui: &mut Ui, row: &Row, w: f32, s: &Settings, c: &Ctx) -> f32 {
        let lang = c.lang;
        match row.ctl {
            Ctl::Seg { values, name, dot, .. } => {
                let widths: Vec<f32> = values.iter().map(|v| pill_w(ui, &name(lang, v), dot.is_some())).collect();
                pills_h(wrap(&widths, w).1)
            }
            Ctl::Actions(list) => {
                let widths: Vec<f32> = list.iter().map(|(l, _)| pill_w(ui, &l.text(lang), false)).collect();
                pills_h(wrap(&widths, w).1)
            }
            Ctl::Custom(k) => self.custom_h(k, s, c),
            _ => self.natural(ui, row, s, c).1,
        }
    }

    fn custom_h(&self, k: Custom, s: &Settings, c: &Ctx) -> f32 {
        match k {
            Custom::Modules => {
                let n = picker::search(&self.modules, None, c.lang, &[]).len();
                FIELD_H + 10.0 + n.div_ceil(2) as f32 * 42.0
            }
            Custom::Launcher => {
                let n = c.data.get("games").as_array().map_or(0, Vec::len);
                let found = self.apps_found(c).len() as f32;
                FIELD_H + 12.0 + if found > 0.0 { found * 36.0 + 8.0 } else { 0.0 } + (n.div_ceil(GAME_COLS) as f32 * GAME_H).max(48.0)
                    + if c.data.get("games:hidden").as_u64().unwrap_or(0) > 0 { PILL_H + 10.0 } else { 0.0 }
            }
            Custom::Recipes => FIELD_H + 12.0 + self.presets.len() as f32 * 38.0 + if self.preset_error { 24.0 } else { 0.0 } + RECIPES.len() as f32 * 62.0 + if self.confirm.is_some() { 74.0 } else { 0.0 },
            Custom::Update => {
                let v = c.data.get("update");
                let notes = update_notes(v).len() as f32;
                46.0 + if notes > 0.0 { notes * 18.0 + 6.0 } else { 0.0 } + if text(v, "state") == "downloading" { 14.0 } else { 0.0 }
            }
            Custom::Diagnostics => crate::diag::summary(s, c.lang).len() as f32 * 22.0 + 10.0 + PILL_H,
            Custom::Screens => if s.bars_per_screen && self.screens > 1 { PILL_H } else { 0.0 },
            Custom::Designs => crate::designs::shown(s).len().div_ceil(DESIGN_COLS) as f32 * (DESIGN_H + 10.0) - 10.0,
            Custom::Wallpapers => (crate::wallpaper::SCENES.len() + crate::wallpaper::own_files().len()).div_ceil(WALL_COLS) as f32 * WALL_H - 8.0,
            Custom::TraySize => 28.0,
            Custom::WebWalls => crate::wallpaper::WEB.len().div_ceil(WEB_COLS) as f32 * 38.0 - 6.0 + if crate::wallpaper::web_state().is_some() { 22.0 } else { 0.0 },
            Custom::Logos => (crate::widgets::brand::LOGOS.len() + 2).div_ceil(LOGO_COLS) as f32 * 84.0 - 8.0,
            Custom::Weather | Custom::Prayer => {
                let mut h = 22.0 + FIELD_H;
                if self.focus == Some(Focus::Place(k)) {
                    let (found, error) = self.place_results(k, s, c);
                    h += found.len().min(5) as f32 * 34.0 + if found.is_empty() { 0.0 } else { 4.0 } + if error { 22.0 } else { 0.0 };
                }
                h
            }
        }
    }

    fn geo(&mut self, ui: &mut Ui, row: &Row, cw: f32, s: &Settings, c: &Ctx) -> Geo {
        let inner = cw - 2.0 * INSET;
        let labelled = !matches!(row.label, Label::None);
        let natural = self.natural(ui, row, s, c);
        let below = !labelled || natural.0 > inner * 0.58;
        let label_w = if below { inner } else { inner - natural.0 - 18.0 };
        let hint_lines = match self.hint(row, c.lang) {
            Some((h, _)) => self.wrap_text(ui, &h, 11.5, label_w).len(),
            None => 0,
        };
        let text_h = if labelled { 18.0 + hint_lines as f32 * 15.0 } else { 0.0 };
        if below {
            let ch = self.below_h(ui, row, inner, s, c);
            // An unlabelled control with nothing to show (one screen: no per-screen picker) takes no room.
            if !labelled && ch <= 0.0 {
                return Geo { h: 0.0, pair: 0, below, ctl: (inner, 0.0), label_w };
            }
            let h = 14.0 + if labelled { text_h + 10.0 } else { 0.0 } + ch + 14.0;
            Geo { h, pair: 0, below, ctl: (inner, ch), label_w }
        } else {
            let h = (text_h + 26.0).max(natural.1 + 22.0).max(50.0);
            Geo { h, pair: 0, below, ctl: natural, label_w }
        }
    }

    fn pane(&mut self, ui: &mut Ui, r: [f32; 4], s: &mut Settings, c: &Ctx, p: &mut Pending) {
        let lang = c.lang;
        let t = ui.t().clone();
        let off0 = SIDE + 14.0;
        let pw = r[2] - off0 - EDGE;
        let pane = [ui.at(r, off0, pw), r[1], pw, r[3]];
        let hy = r[1] + 36.0;
        let title = tab_label(lang, self.tab);
        let pin_label = tr(lang, "settings.alwaysOnTop");
        let label_w = ui.measure(pin_label, 12.5, 500).min(pw * 0.4);
        let pin_w = label_w + 8.0 + 34.0;
        let pin_off = pw - 44.0 - pin_w;
        let title_w = pin_off - 12.0;
        ui.label(title, 20.0, 600, ui.at(pane, 0.0, title_w), title_w, hy, Align::Start, t.text);
        ui.label(pin_label, 12.5, 500, ui.at(pane, pin_off, label_w), label_w, hy, Align::Start, t.muted);
        self.hot.push([ui.at(pane, pin_off, pin_w), hy - 16.0, pin_w, 32.0]);
        if ui.toggle(ui.at(pane, pin_off + label_w + 8.0, 34.0), hy, s.settings_always_on_top) {
            s.settings_always_on_top = !s.settings_always_on_top;
            p.changed = true;
        }
        let close = [ui.at(pane, pw - 32.0, 32.0), hy - 16.0, 32.0, 32.0];
        self.hot.push(close);
        if ui.icon_button(close, glyph::CLOSE, 13.0, t.muted, None) {
            p.close = true;
        }
        let mut area = [pane[0], r[1] + 72.0, pw, r[3] - 72.0 - 8.0];
        if self.tab == Tab::Gaming {
            let tabs = [(tr(lang, LAUNCHER_KEY).to_string(), None, self.launcher), (lucent_core::i18n::bi(lang, "Performances", "Performance").to_string(), None, !self.launcher)];
            let bar = [area[0], area[1], pw, PILL_H];
            self.hot.push(bar);
            if let Some(k) = pills(ui, bar, &tabs, false) {
                self.launcher = k == 0;
                self.shown_tab = None;
                ui.moving = true;
            }
            area[1] += PILL_H + 10.0;
            area[3] -= PILL_H + 10.0;
        }
        // Room for the scroll thumb at the reading end.
        let cw = pw - 10.0;
        let tb = table();
        // Sizes first: the cards are drawn behind their rows.
        let mut blocks: Vec<(String, Vec<String>, Vec<(usize, Geo)>)> = Vec::new();
        let tab = self.tab;
        for (si, sec) in tb.secs.iter().enumerate().filter(|(_, x)| x.tab == tab && (tab != Tab::Gaming || is_launcher(x) == self.launcher)).collect::<Vec<_>>() {
            let desc = self.sec_desc(sec, s, lang).map(|d| self.wrap_text(ui, &d, 12.0, cw - 2.0 * INSET)).unwrap_or_default();
            let mut rows = Vec::new();
            let shown: Vec<usize> = tb.rows.iter().enumerate().filter(|(_, x)| x.sec == si && (x.show)(s)).map(|(i, _)| i).collect();
            for i in shown {
                rows.push((i, self.geo(ui, &tb.rows[i], cw, s, c)));
            }
            blocks.push((sec.title.text(lang), desc, rows));
        }
        let head_h = |desc: &Vec<String>| 34.0 + desc.len() as f32 * 16.0 + if desc.is_empty() { 0.0 } else { 6.0 };
        let content: f32 = blocks.iter().map(|(_, d, rows)| head_h(d) + rows.iter().filter(|(_, g)| g.pair != 2).map(|(_, g)| g.h).sum::<f32>() + 18.0).sum();
        let id = ui.id(PANE);
        if self.shown_tab != Some(self.tab) {
            self.shown_tab = Some(self.tab);
            if self.tab == Tab::Gaming {
                p.acts.push(Act::Poke(Need::Games));
                p.acts.push(Act::GameHidden);
            }
            ui.input.scroll.remove(&id);
        }
        let card_x = ui.at(area, 0.0, cw);
        // The scroll thumb's strip at the reading end.
        self.hot.push([ui.at(area, cw - 2.0, 14.0), area[1], 14.0, area[3]]);
        let mut cards = Vec::new();
        ui.scroll(PANE, area, content, |ui, off| {
            let mut y = area[1] - off;
            for (title, desc, rows) in &blocks {
                // 2.x: one card per section, its title and description inside, a hairline border.
                let card_h: f32 = head_h(desc) + rows.iter().filter(|(_, g)| g.pair != 2).map(|(_, g)| g.h).sum::<f32>();
                ui.quad(Quad::new(card_x, y, cw, card_h, t.card).radius(CARD_R).border(1.0, veil(&t, 0.08)));
                // Clipped to the visible pane: a card scrolled up must not cover the title bar.
                let (top, bottom) = (y.max(area[1]), (y + card_h).min(area[1] + area[3]));
                if bottom > top {
                    cards.push([card_x, top, cw, bottom - top]);
                }
                let tx = ui.at(area, INSET, cw - 2.0 * INSET);
                ui.label(title, 13.5, 600, tx, cw - 2.0 * INSET, y + 22.0, Align::Start, t.text);
                for (n, l) in desc.iter().enumerate() {
                    ui.label(l, 12.0, 400, tx, cw - 2.0 * INSET, y + 40.0 + n as f32 * 16.0, Align::Start, t.muted);
                }
                y += head_h(desc);
                for (k, &(i, g)) in rows.iter().enumerate() {
                    let half = cw / 2.0;
                    let rect = match g.pair {
                        1 => [ui.at([card_x, y, cw, g.h], 0.0, half), y, half, g.h],
                        2 => [ui.at([card_x, y, cw, g.h], half, half), y, half, g.h],
                        _ => [card_x, y, cw, g.h],
                    };
                    if g.pair != 2 && g.h > 0.0 && rows[..k].iter().any(|(_, q)| q.h > 0.0) {
                        ui.hairline(card_x + INSET, y, cw - 2.0 * INSET);
                    }
                    if g.pair == 2 {
                        ui.quad(Quad::new(card_x + half - 0.5, y + 14.0, 1.0, g.h - 28.0, t.track));
                    }
                    if self.jump == Some(i) {
                        self.jump = None;
                        self.flash = Some((i, Instant::now()));
                        ui.input.scroll.insert(id, (y + off - area[1] - 8.0).max(0.0));
                        ui.moving = true;
                    }
                    if self.flash.is_some_and(|(f, at)| f == i && at.elapsed() < FLASH) {
                        ui.quad(Quad::new(rect[0] + 3.0, rect[1] + 3.0, rect[2] - 6.0, rect[3] - 6.0, [0.0; 4]).radius(CARD_R - 3.0).border(1.5, t.accent));
                    }
                    // Rows out of view are still laid out (their sizes), not drawn.
                    if y + g.h >= area[1] && y <= area[1] + area[3] {
                        self.row(ui, i, &tb.rows[i], g, rect, s, c, p);
                    }
                    if g.pair != 1 {
                        y += g.h;
                    }
                }
                y += 18.0;
            }
        });
        self.hot.extend(cards);
        // A jump to a row its tab hides (a switch it depends on is off) lands on the tab.
        self.jump = None;
        if self.flash.is_some_and(|(_, at)| at.elapsed() >= FLASH) {
            self.flash = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, ui: &mut Ui, i: usize, row: &Row, g: Geo, rect: [f32; 4], s: &mut Settings, c: &Ctx, p: &mut Pending) {
        let lang = c.lang;
        let t = ui.t().clone();
        let inner = [rect[0] + INSET, rect[1], rect[2] - 2.0 * INSET, rect[3]];
        let labelled = !matches!(row.label, Label::None);
        if labelled {
            let hint = self.hint(row, lang);
            let lines = hint.as_ref().map(|(h, _)| self.wrap_text(ui, h, 11.5, g.label_w)).unwrap_or_default();
            let th = 18.0 + lines.len() as f32 * 15.0;
            let top = if g.below { rect[1] + 14.0 } else { rect[1] + (rect[3] - th) / 2.0 };
            let x = ui.at(inner, 0.0, g.label_w);
            ui.label(&row.label.text(lang), 13.0, 500, x, g.label_w, top + 9.0, Align::Start, t.text);
            let color = if hint.as_ref().is_some_and(|(_, tested)| *tested) { t.accent } else { t.muted };
            for (n, l) in lines.iter().enumerate() {
                ui.label(l, 11.5, 400, x, g.label_w, top + 18.0 + 7.5 + n as f32 * 15.0, Align::Start, color);
            }
        }
        let ctl = if g.below {
            [ui.at(inner, 0.0, inner[2]), rect[1] + rect[3] - 14.0 - g.ctl.1, inner[2], g.ctl.1]
        } else {
            [ui.at(inner, inner[2] - g.ctl.0, g.ctl.0), rect[1] + (rect[3] - g.ctl.1) / 2.0, g.ctl.0, g.ctl.1]
        };
        self.control(ui, i, row, ctl, g.below, s, c, p);
    }

    #[allow(clippy::too_many_arguments)]
    fn control(&mut self, ui: &mut Ui, i: usize, row: &Row, r: [f32; 4], below: bool, s: &mut Settings, c: &Ctx, p: &mut Pending) {
        let lang = c.lang;
        let t = ui.t().clone();
        let cy = r[1] + r[3] / 2.0;
        match row.ctl {
            Ctl::Toggle(get, set) => {
                let on = get(s);
                if ui.toggle_large_id(i as u64 + 1, r[0], cy, on) {
                    set(s, !on);
                    p.changed = true;
                }
            }
            Ctl::Rule(rule, get, set) => {
                let on = get(s);
                if ui.toggle_large_id(i as u64 + 1, ui.at(r, r[2] - 46.0, 46.0), cy, on) {
                    set(s, !on);
                    p.changed = true;
                }
                let label = tr(lang, "common.test").to_string();
                let w = pill_w(ui, &label, false);
                if pills(ui, [ui.at(r, 0.0, w), r[1], w, PILL_H], &[(label, None, false)], false).is_some() {
                    p.cmds.push(Do::Test(rule));
                }
            }
            Ctl::Seg { values, get, set, name, dot } => {
                let cur = get(s);
                let items: Vec<(String, Option<Rgba>, bool)> = values.iter().map(|v| (name(lang, v), dot.map(|d| d(v)), *v == cur)).collect();
                if let Some(k) = pills_in(ui, r, &items, !below, true) {
                    if values[k] != cur {
                        set(s, values[k]);
                        p.changed = true;
                    }
                }
            }
            Ctl::Slider { get, set, min, max, step, fmt } => {
                let v = get(s);
                let vw = 56.0;
                let tw = r[2] - vw - 12.0;
                let track = [ui.at(r, 0.0, tw), cy - 2.0, tw, 4.0];
                let frac = ((v - min) / (max - min)).clamp(0.0, 1.0) as f32;
                let rtl = ui.rtl();
                let rainbow = get as usize == (accent_hue as GetF) as usize;
                if let Some(f) = ui.slider(100 + i as u64, track, frac, if rainbow { [0.0; 4] } else { t.accent }, rtl, (step / (max - min)) as f32) {
                    let nv = ((min + f as f64 * (max - min)) / step).round() * step;
                    let nv = nv.clamp(min, max);
                    if (nv - v).abs() > 1e-9 {
                        set(s, nv);
                        p.changed = true;
                    }
                }
                if rainbow {
                    // Six 60° bands, red -> red, then the knob in the chosen colour.
                    let bw = tw / 6.0;
                    for k in 0..6 {
                        let h = |d: f64| theme::hex(&hue_hex(k as f64 * 60.0 + d)).unwrap_or([1.0; 4]);
                        let x = track[0] + if rtl { tw - (k + 1) as f32 * bw } else { k as f32 * bw };
                        let (a, z) = if rtl { (h(60.0), h(0.0)) } else { (h(0.0), h(60.0)) };
                        ui.quad(Quad::new(x - 0.5, cy - 4.0, bw + 1.0, 8.0, a).radius(if k == 0 || k == 5 { 4.0 } else { 0.0 }).ramp(1.0, [0.0, 0.5, 1.0], [a, h(30.0), z]));
                    }
                    let f = ((get(s) - min) / (max - min)).clamp(0.0, 1.0) as f32;
                    let kx = track[0] + if rtl { (1.0 - f) * tw } else { f * tw };
                    let c = theme::hex(&s.accent).unwrap_or([1.0; 4]);
                    ui.quad(Quad::new(kx - 8.0, cy - 8.0, 16.0, 16.0, c).radius(8.0).border(2.5, [1.0; 4]));
                }
                let value = fmt(lang, get(s));
                ui.label_ltr(&value, 12.0, 500, ui.at(r, r[2] - vw, vw), vw, cy, if rtl { Align::Start } else { Align::End }, t.muted);
            }
            Ctl::Text(f) => self.field(ui, i, 0, f, r, s, p),
            Ctl::Pair(a, b) => {
                let w = (r[2] - 8.0) / 2.0;
                self.field(ui, i, 0, a, [ui.at(r, 0.0, w), r[1], w, r[3]], s, p);
                self.field(ui, i, 1, b, [ui.at(r, w + 8.0, w), r[1], w, r[3]], s, p);
            }
            Ctl::Secret(name) => {
                let focused = self.focus == Some(Focus::Field(i, 0));
                let stored = c.secrets.iter().any(|n| n == name);
                let save = tr(lang, "common.save").to_string();
                let sw = pill_w(ui, &save, false);
                let saving = focused && !self.edit.trim().is_empty();
                let fw = r[2] - if saving { sw + 6.0 } else if stored { 34.0 } else { 0.0 };
                let fr = [ui.at(r, 0.0, fw), r[1], fw, r[3]];
                // Never shown back: dots while typing, « stored encrypted » once saved.
                let dots = if focused { "•".repeat(self.edit.chars().count()) } else { String::new() };
                let placeholder = tr(lang, if stored { "settings.secret.stored" } else { "settings.secret.paste" });
                ui.text_field(fr, &dots, placeholder, focused.then_some(&mut self.caret), 12.5);
                if focused {
                    self.zone = Some(r);
                }
                if ui.clicked(fr) && !focused {
                    self.focus_on(Focus::Field(i, 0), String::new(), s, p);
                }
                if saving {
                    let b = [ui.at(r, r[2] - sw, sw), cy - PILL_H / 2.0, sw, PILL_H];
                    if pills(ui, b, &[(save, None, true)], false).is_some() {
                        self.commit(i, 0, s, p);
                        self.focus = None;
                    }
                } else if stored && !focused {
                    let b = [ui.at(r, r[2] - 28.0, 28.0), cy - 14.0, 28.0, 28.0];
                    if ui.icon_button(b, glyph::DELETE, 11.0, t.muted, None) {
                        p.acts.push(Act::Secret(name, String::new()));
                    }
                }
            }
            Ctl::Actions(list) => {
                let items: Vec<(String, Option<Rgba>, bool)> = list.iter().map(|(l, _)| (l.text(lang), None, false)).collect();
                if let Some(k) = pills(ui, r, &items, !below) {
                    self.run(list[k].1, s, p, lang);
                }
            }
            Ctl::Info(f, btn) => {
                let bw = btn.map_or(0.0, |(l, _)| pill_w(ui, &l.text(lang), false) + 8.0);
                let tw = r[2] - bw;
                let line = f(c);
                ui.label(&line, 12.0, 400, ui.at(r, 0.0, tw), tw, cy, if below { Align::Start } else { Align::End }, t.muted);
                if let Some((l, cmd)) = btn {
                    let w = bw - 8.0;
                    if pills(ui, [ui.at(r, r[2] - w, w), cy - PILL_H / 2.0, w, PILL_H], &[(l.text(lang), None, false)], false).is_some() {
                        self.run(cmd, s, p, lang);
                    }
                }
            }
            Ctl::Custom(k) => self.custom(ui, k, r, s, c, p),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, ui: &mut Ui, i: usize, sub: u8, f: Field, r: [f32; 4], s: &mut Settings, p: &mut Pending) {
        let focused = self.focus == Some(Focus::Field(i, sub));
        // While typing, the field scrolls to keep the caret in view.
        let shown = if focused { self.edit.clone() } else { (f.get)(s) };
        let placeholder = ui_dyn(ui.cx.lang, f.placeholder).unwrap_or(f.placeholder);
        ui.text_field(r, &shown, placeholder, focused.then_some(&mut self.caret), 12.5);
        if focused {
            self.zone = Some(r);
        }
        if ui.clicked(r) && !focused {
            let initial = (f.get)(s);
            self.focus_on(Focus::Field(i, sub), initial, s, p);
        }
    }

    fn run(&mut self, cmd: Cmd, s: &mut Settings, p: &mut Pending, lang: Lang) {
        match cmd {
            Cmd::Picker => p.cmds.push(Do::Picker),
            Cmd::Wizard => p.cmds.push(Do::Wizard),
            Cmd::Restore => p.cmds.push(Do::RestoreTaskbar),
            Cmd::Quit => p.cmds.push(Do::Quit),
            Cmd::ResetHistory => p.cmds.push(Do::ResetHistory),
            Cmd::Url(u) => p.acts.push(Act::Open(u.into())),
            Cmd::DataFolder => p.acts.push(Act::Open(data_dir())),
            Cmd::ExportLayout => p.cmds.push(Do::ExportLayout(self.hwnd)),
            Cmd::ImportLayout => p.cmds.push(Do::ImportLayout(self.hwnd)),
            Cmd::StartImage => p.acts.push(Act::StartImage(self.hwnd, tr(lang, "startbtn.change").trim_end_matches('…').to_string())),
            Cmd::UseWindowsLogo | Cmd::ResetStartImage => p.changed |= s.use_builtin_start_icon(cmd == Cmd::UseWindowsLogo),
            Cmd::WallpaperFile => p.cmds.push(Do::WallpaperFile(self.hwnd)),
            Cmd::WallpaperFolder => {
                let dir = crate::wallpaper::folder();
                let _ = std::fs::create_dir_all(&dir);
                p.acts.push(Act::Open(dir.to_string_lossy().into_owned()));
            }
            Cmd::WebWallLink => match crate::overlay::clipboard_text().as_deref().and_then(lucent_core::providers::motionbgs::slug) {
                Some(page) => p.acts.push(Act::WebWall(page, None)),
                None => p.acts.push(Act::Toast(crate::toast::Toast::new(
                    "wallweb",
                    "system",
                    tri(lang, ["У буфері немає посилання", "В буфере нет ссылки", "No link in the clipboard"]),
                    Some(tri(lang, ["Скопіюй адресу сторінки з motionbgs.com", "Скопируй адрес страницы с motionbgs.com", "Copy a page address of motionbgs.com"]).into()),
                ))),
            },
            Cmd::WallpaperReset => {
                (s.wallpaper_hue, s.wallpaper_saturation, s.wallpaper_brightness, s.wallpaper_speed) = (0.0, 1.0, 1.0, 1.0);
                p.changed = true;
            }
            Cmd::Forget(name) => p.acts.push(Act::Secret(name, String::new())),
            Cmd::SignIn(id) => p.acts.push(Act::SignIn(id)),
        }
    }

    /// Installed apps for the launcher's « add » field.
    fn apps_found<'d>(&self, c: &Ctx<'d>) -> Vec<&'d serde_json::Value> {
        let r = c.data.get("search");
        if self.app.trim().is_empty() || text(r, "query") != self.app {
            return Vec::new();
        }
        r.get("hits").and_then(serde_json::Value::as_array).into_iter().flatten().filter(|h| !text(h, "path").is_empty()).take(5).collect()
    }

    /// Gaming › Launcher: an app to add (by name, or its .exe / shortcut), then every game found and app added, one
    /// click to start.
    fn launcher_block(&mut self, ui: &mut Ui, r: [f32; 4], s: &mut Settings, c: &Ctx, p: &mut Pending) {
        let t = ui.t().clone();
        let browse = lucent_core::i18n::bi(c.lang, "Choisir un .exe ou un raccourci…", "Choose an .exe or a shortcut…");
        let bw = pill_w(ui, browse, false);
        if pills(ui, [ui.at(r, r[2] - bw, bw), r[1] + (FIELD_H - PILL_H) / 2.0, bw + 1.0, PILL_H], &[(browse.into(), None, true)], false).is_some() {
            p.acts.push(Act::GamePick(self.hwnd, browse.trim_end_matches('…').into()));
        }
        let fw = r[2] - bw - 12.0;
        let f = [ui.at(r, 0.0, fw), r[1], fw, FIELD_H];
        let focused = self.focus == Some(Focus::Launcher);
        ui.text_field(f, &self.app, lucent_core::i18n::bi(c.lang, "Ajouter une app installée", "Add an installed app"), focused.then_some(&mut self.caret), 12.5);
        if ui.clicked(f) {
            self.focus_on(Focus::Launcher, String::new(), s, p);
        }
        if self.app != self.app_asked {
            self.app_asked = self.app.clone();
            if !self.app.trim().is_empty() {
                p.acts.push(Act::Search(self.app.clone()));
            }
        }
        let mut y = r[1] + FIELD_H + 12.0;
        let found = self.apps_found(c);
        for h in &found {
            let row = [r[0], y, r[2], 34.0];
            let hit = ui.row(row);
            ui.app_icon(text(h, "path"), [ui.at(row, 8.0, 22.0), y + 6.0, 22.0, 22.0]);
            ui.label(text(h, "name"), 12.5, 500, ui.at(row, 40.0, row[2] - 76.0), row[2] - 76.0, y + 17.0, Align::Start, t.text);
            ui.glyph(glyph::ADD, 12.0, ui.at(row, row[2] - 28.0, 20.0) + 10.0, y + 17.0, t.muted);
            if hit {
                p.acts.push(Act::GameAdd(text(h, "path").into(), text(h, "name").into()));
                self.app.clear();
            }
            y += 36.0;
        }
        if !found.is_empty() {
            y += 8.0;
        }
        if focused {
            self.zone = Some([r[0], r[1], r[2], y - r[1]]);
        }
        let data = c.data.get("games");
        let games = data.as_array().map_or(&[][..], Vec::as_slice);
        if games.is_empty() {
            let line = if data.is_null() {
                lucent_core::i18n::bi(c.lang, "Recherche des jeux…", "Looking for games…")
            } else {
                lucent_core::i18n::bi(c.lang, "Aucun jeu trouvé. Ajoute une app ci-dessus.", "No games found. Add an app above.")
            };
            ui.label(line, 12.0, 400, r[0], r[2], y + 24.0, Align::Center, t.muted);
        }
        let w = r[2] / GAME_COLS as f32;
        for (i, g) in games.iter().enumerate() {
            let b = [ui.at(r, (i % GAME_COLS) as f32 * w, w) + 2.0, y + (i / GAME_COLS) as f32 * GAME_H, w - 4.0, GAME_H - 4.0];
            let launch = text(g, "launch");
            // Taken out of the launcher, never uninstalled.
            let x = [ui.at(b, b[2] - 24.0, 22.0), b[1] + 2.0, 22.0, 22.0];
            let hit = ui.row(b);
            if ui.icon_button(x, glyph::CLOSE, 9.0, t.muted, None) {
                p.acts.push(Act::GameRemove(launch.into(), text(g, "args").into()));
            } else if hit {
                p.acts.push(Act::PlayGame(launch.into(), text(g, "args").into()));
            }
            let icon = [b[0] + (b[2] - 48.0) / 2.0, b[1] + 10.0, 48.0, 48.0];
            match text(g, "icon") {
                "" => ui.glyph(glyph::GAME, 24.0, icon[0] + 24.0, icon[1] + 24.0, t.muted),
                key => ui.app_icon(key, icon),
            }
            ui.label(text(g, "name"), 11.5, 500, b[0] + 4.0, b[2] - 8.0, b[1] + 76.0, Align::Center, t.text);
        }
        if let Some(n) = c.data.get("games:hidden").as_u64().filter(|n| *n > 0) {
            let y = y + (games.len().div_ceil(GAME_COLS) as f32 * GAME_H).max(48.0) + 10.0;
            let label = if n == 1 {
                lucent_core::i18n::bi(c.lang, "Réafficher le jeu enlevé", "Show the removed game again").to_string()
            } else {
                lucent_core::i18n::bi(c.lang, "Réafficher les {n} jeux enlevés", "Show the {n} removed games again").replace("{n}", &n.to_string())
            };
            if pills(ui, [r[0], y, r[2], PILL_H], &[(label, None, false)], false).is_some() {
                p.acts.push(Act::GameRestore);
            }
        }
    }

    /// Settings › Widgets › Hidden icons size: − / slider / + in logical px; opens the real flyout on the dock.
    fn tray_size_block(&mut self, ui: &mut Ui, r: [f32; 4], s: &mut Settings, p: &mut Pending) {
        let t = ui.t().clone();
        let rtl = ui.rtl();
        let dock_size = theme::bar_size(s);
        let min_px = MIN_TRAY_ICON_SIZE as f32;
        let max_px = MAX_TRAY_ICON_SIZE as f32;
        let cur_px = crate::widgets::tray::tray_icon_px(&dock_size, &s.tray_icon_size);

        let bar = [r[0], r[1], r[2], 28.0];
        let cy = (bar[1] + bar[3] / 2.0).round();
        let btn_s = 26.0;
        let readout_w = 50.0;
        let minus = [ui.at(bar, 0.0, btn_s), cy - btn_s / 2.0, btn_s, btn_s];
        let plus_off = bar[2] - readout_w - 8.0 - btn_s;
        let plus = [ui.at(bar, plus_off, btn_s), cy - btn_s / 2.0, btn_s, btn_s];
        let track_off = btn_s + 12.0;
        let track_w = (plus_off - track_off - 12.0).max(40.0);
        let track = [ui.at(bar, track_off, track_w), cy - 2.0, track_w, 4.0];

        let mut next_px = None;
        let mut interacted = false;
        for (rect, label, delta) in [(minus, "−", -1.0f32), (plus, "+", 1.0f32)] {
            ui.quad(Quad::new(rect[0], rect[1], rect[2], rect[3], if ui.hovered(rect) { t.card_hover } else { t.track }).radius(btn_s / 2.0));
            ui.label_ltr(label, 14.0, 600, rect[0], rect[2], cy, Align::Center, t.text);
            if ui.clicked(rect) {
                interacted = true;
                next_px = Some((cur_px + delta).clamp(min_px, max_px));
            }
        }
        let frac = ((cur_px - min_px) / (max_px - min_px)).clamp(0.0, 1.0);
        if let Some(f) = ui.slider(980, track, frac, t.accent, rtl, 1.0 / (max_px - min_px)) {
            interacted = true;
            next_px = Some((min_px + f * (max_px - min_px)).round().clamp(min_px, max_px));
        }
        if ui.input.active == Some(ui.id(980)) {
            interacted = true;
        }
        if interacted {
            p.cmds.push(Do::PreviewTray);
        }
        if let Some(px) = next_px {
            if (px - cur_px).abs() >= 0.5 {
                set_tray_icon_px(s, &dock_size, px);
                p.changed = true;
            }
        }
        let live_px = crate::widgets::tray::tray_icon_px(&dock_size, &s.tray_icon_size);
        let readout = format!("{} px", live_px.round() as i32);
        ui.label_ltr(&readout, 12.0, 600, ui.at(bar, bar[2] - readout_w, readout_w), readout_w, cy, if rtl { Align::Start } else { Align::End }, t.muted);
    }

    /// Settings › About › Updates: the version, the state of the last check / download (`update` topic), the release
    /// notes, the download bar and the one action that fits the state.
    fn update_block(&mut self, ui: &mut Ui, r: [f32; 4], c: &Ctx, p: &mut Pending) {
        let lang = c.lang;
        let t = ui.t().clone();
        let v = c.data.get("update");
        let state = text(v, "state");
        let rel = &v["release"];
        let mb = |b: f64| format::decimal(lang, b / 1_048_576.0, 1);
        let (status, bad) = match state {
            "checking" => (native(lang, Text::UpdateChecking).to_string(), false),
            "latest" => (tr(lang, "update.upToDate").to_string(), false),
            "no-release" => (native(lang, Text::UpdateNoRelease).to_string(), false),
            "error" | "failed" => (format!("{} · {}", tr(lang, "update.failed"), text(v, "error")), true),
            "available" => (native(lang, Text::UpdateAvailable).replace("{version}", text(rel, "version")), false),
            "downloading" => {
                let got = num(v, "received").unwrap_or(0.0);
                (match num(v, "total") { Some(total) => format!("{} / {} MB", mb(got), mb(total)), None => format!("{} MB", mb(got)) }, false)
            }
            "verified" => (format!("{} · {}", native(lang, Text::UpdateAvailable).replace("{version}", text(rel, "version")), native(lang, Text::UpdateVerified)), false),
            _ => (String::new(), false),
        };
        // The one action of this state, at the reading end of the first line.
        let action = match state {
            "available" | "failed" => Some(native(lang, Text::UpdateDownload).to_string()),
            "verified" => Some(native(lang, Text::UpdateInstall).to_string()),
            "checking" | "downloading" => None,
            _ => Some(tr(lang, "update.check").to_string()),
        };
        let aw = action.as_deref().map_or(0.0, |a| pill_w(ui, a, false) + 12.0);
        let tw = r[2] - aw;
        let title = format!("Nyxbar {}", crate::update::VERSION);
        ui.label(&title, 13.0, 600, ui.at(r, 0.0, tw), tw, r[1] + 12.0, Align::Start, t.text);
        // Found by the background check: a green dot and « update available » after the version.
        if matches!(state, "available" | "downloading" | "verified" | "failed") {
            let x = ui.measure(&title, 13.0, 600) + 10.0;
            let note = native(lang, Text::UpdateAvailable).replace("{version}", text(&v["release"], "version"));
            ui.quad(Quad::new(ui.at(r, x, 8.0), r[1] + 8.0, 8.0, 8.0, theme::rgba(0x34, 0xC7, 0x59, 1.0)).radius(4.0));
            ui.label(&note, 11.5, 600, ui.at(r, x + 14.0, (tw - x - 14.0).max(0.0)), (tw - x - 14.0).max(0.0), r[1] + 12.0, Align::Start, theme::rgba(0x34, 0xC7, 0x59, 1.0));
        }
        ui.label(&status, 11.5, 400, ui.at(r, 0.0, tw), tw, r[1] + 32.0, Align::Start, if bad { theme::rgba(0xFF, 0x6B, 0x6B, 1.0) } else { t.muted });
        if let Some(a) = action {
            if pills(ui, [r[0], r[1], r[2], PILL_H], &[(a, None, state == "verified" || state == "available")], true).is_some() {
                match state {
                    "available" | "failed" => p.acts.push(Act::UpdateDownload),
                    "verified" => p.cmds.push(Do::Install(std::path::PathBuf::from(text(v, "path")))),
                    _ => p.acts.push(Act::UpdateCheck),
                }
            }
        }
        let mut y = r[1] + 46.0;
        if state == "downloading" {
            let frac = match (num(v, "received"), num(v, "total")) {
                (Some(g), Some(t)) if t > 0.0 => (g / t) as f32,
                _ => 0.0,
            };
            ui.progress([r[0], y, r[2], 6.0], frac, t.accent);
            y += 14.0;
        }
        for line in update_notes(v) {
            ui.label(&line, 12.0, 400, ui.at(r, 0.0, r[2]), r[2], y + 9.0, Align::Start, t.text);
            y += 18.0;
        }
    }

    fn custom(&mut self, ui: &mut Ui, k: Custom, r: [f32; 4], s: &mut Settings, c: &Ctx, p: &mut Pending) {
        let lang = c.lang;
        let t = ui.t().clone();
        match k {
            Custom::Modules => {
                let f = [r[0], r[1], r[2], FIELD_H];
                let focused = self.focus == Some(Focus::Modules);
                ui.text_field(f, &self.modules, tr(lang, "modules.filter"), focused.then_some(&mut self.caret), 12.5);
                if focused {
                    self.zone = Some(f);
                }
                if ui.clicked(f) {
                    self.focus_on(Focus::Modules, String::new(), s, p);
                }
                let col = (r[2] - 16.0) / 2.0;
                for (n, d) in picker::search(&self.modules, None, lang, &[]).iter().enumerate() {
                    let y = r[1] + FIELD_H + 10.0 + (n / 2) as f32 * 42.0;
                    let cell = [ui.at(r, (n % 2) as f32 * (col + 16.0), col), y, col, 42.0];
                    let on = !s.disabled_modules.iter().any(|m| m == d.id);
                    let lw = col - 58.0;
                    ui.label(picker::name(lang, d), 12.5, 500, ui.at(cell, 0.0, lw), lw, y + 21.0, Align::Start, if on { t.text } else { t.muted });
                    let mod_id = d.id.bytes().fold(0x9e37_79b9_7f4a_7c15u64, |h, b| h.wrapping_mul(0x1000_0000_01b3) ^ b as u64);
                    if ui.toggle_large_id(mod_id, ui.at(cell, col - 46.0, 46.0), y + 21.0, on) {
                        if on {
                            s.disabled_modules.push(d.id.into());
                        } else {
                            s.disabled_modules.retain(|m| m != d.id);
                        }
                        p.changed = true;
                    }
                }
            }
            Custom::Update => self.update_block(ui, r, c, p),
            Custom::Launcher => self.launcher_block(ui, r, s, c, p),
            Custom::TraySize => self.tray_size_block(ui, r, s, p),
            Custom::Designs => {
                let w = (r[2] - 10.0 * (DESIGN_COLS - 1) as f32) / DESIGN_COLS as f32;
                for (n, id) in crate::designs::shown(s).iter().enumerate() {
                    let at = [ui.at(r, (n % DESIGN_COLS) as f32 * (w + 10.0), w), r[1] + (n / DESIGN_COLS) as f32 * (DESIGN_H + 10.0), w, DESIGN_H];
                    if design_card(ui, at, id, s.design == *id, lang) {
                        crate::designs::apply(s, id);
                        p.changed = true;
                    }
                }
            }
            Custom::Wallpapers => {
                let w = (r[2] - 10.0 * (WALL_COLS - 1) as f32) / WALL_COLS as f32;
                let cell = |ui: &Ui, n: usize| [ui.at(r, (n % WALL_COLS) as f32 * (w + 10.0), w), r[1] + (n / WALL_COLS) as f32 * WALL_H, w, WALL_H - 8.0];
                let files = crate::wallpaper::own_files();
                for (n, sc) in crate::wallpaper::SCENES.iter().enumerate() {
                    let at = cell(ui, n);
                    let music = matches!(sc.kind, crate::wallpaper::Kind::Shader(_, _, true)).then_some(glyph::MUSIC);
                    if wall_card(ui, at, Some(sc.id), music, tri(lang, sc.name), s.wallpaper_on && s.wallpaper_scene == sc.id) {
                        s.wallpaper_scene = sc.id.into();
                        s.wallpaper_on = true;
                        p.changed = true;
                    }
                }
                for (n, path) in files.iter().enumerate() {
                    let at = cell(ui, crate::wallpaper::SCENES.len() + n);
                    let g = match crate::wallpaper::file_kind(path) {
                        Some(crate::wallpaper::FileKind::Video) => glyph::PLAY,
                        Some(crate::wallpaper::FileKind::Shader) => glyph::CODE,
                        _ => glyph::PHOTO,
                    };
                    let full = path.to_string_lossy();
                    let on = s.wallpaper_on && s.wallpaper_scene == "file" && s.wallpaper_file == full;
                    if wall_card(ui, at, None, Some(g), &crate::wallpaper::label(path), on) {
                        s.wallpaper_scene = "file".into();
                        s.wallpaper_file = full.into_owned();
                        s.wallpaper_on = true;
                        p.changed = true;
                    }
                }
            }
            Custom::WebWalls => {
                use crate::wallpaper::{WEB, WebState, web_file, web_state};
                let w = (r[2] - 8.0 * (WEB_COLS - 1) as f32) / WEB_COLS as f32;
                let state = web_state();
                let files = crate::wallpaper::own_files();
                for (n, web) in WEB.iter().enumerate() {
                    let at = [ui.at(r, (n % WEB_COLS) as f32 * (w + 8.0), w), r[1] + (n / WEB_COLS) as f32 * 38.0, w, 32.0];
                    let file = web_file(web.page);
                    let here = files.contains(&file);
                    let on = s.wallpaper_on && s.wallpaper_scene == "file" && std::path::Path::new(&s.wallpaper_file) == file.as_path();
                    let pct = match &state {
                        Some((page, WebState::Loading(p))) if page == web.page => Some(*p),
                        _ => None,
                    };
                    let hover = ui.hovered(at);
                    ui.quad(Quad::new(at[0], at[1], at[2], at[3], veil(&t, if hover { 0.14 } else { 0.07 })).radius(10.0).border(if on { 2.0 } else { 1.0 }, if on { t.accent } else { veil(&t, 0.1) }));
                    if let Some(p) = pct {
                        let fw = (at[2] * f32::from(p) / 100.0).max(10.0);
                        ui.clipped([ui.at(at, 0.0, fw), at[1], fw, at[3]], |ui| ui.quad(Quad::new(at[0], at[1], at[2], at[3], with_alpha(t.accent, 0.35)).radius(10.0)));
                    }
                    ui.glyph(if here { glyph::PLAY } else { glyph::DOWNLOAD }, 12.0, ui.at(at, 10.0, 14.0) + 7.0, at[1] + 16.0, if on { t.accent } else { t.muted });
                    let tail = pct.map(|p| format!("{p}%")).unwrap_or_default();
                    let tw = if tail.is_empty() { 0.0 } else { 34.0 };
                    let lw = at[2] - 40.0 - tw;
                    ui.label(tri(lang, web.name), 12.0, if on { 600 } else { 500 }, ui.at(at, 30.0, lw), lw, at[1] + 16.0, Align::Start, t.text);
                    if tw > 0.0 {
                        ui.label_ltr(&tail, 11.0, 600, ui.at(at, at[2] - 10.0 - tw, tw), tw, at[1] + 16.0, Align::End, t.muted);
                    }
                    if ui.clicked(at) {
                        if here {
                            s.wallpaper_file = file.to_string_lossy().into_owned();
                            s.wallpaper_scene = "file".into();
                            s.wallpaper_on = true;
                            p.changed = true;
                        } else {
                            p.acts.push(Act::WebWall(web.page.into(), Some(web.id)));
                        }
                    }
                }
                let y = r[1] + WEB.len().div_ceil(WEB_COLS) as f32 * 38.0 + 8.0;
                match state {
                    Some((page, WebState::Loading(p))) => {
                        ui.label(&format!("{} {page}: {p}%", tri(lang, ["Завантажую", "Скачиваю", "Downloading"])), 11.5, 500, r[0], r[2], y, Align::Start, t.muted);
                    }
                    Some((page, WebState::Failed(e))) => {
                        ui.label(&format!("{page}: {}. {e}", tri(lang, ["не завантажилось", "не скачалось", "the download failed"])), 11.5, 500, r[0], r[2], y, Align::Start, crate::widgets::ui::AMBER);
                    }
                    None => {}
                }
            }
            Custom::Logos => {
                let w = (r[2] - 8.0 * (LOGO_COLS - 1) as f32) / LOGO_COLS as f32;
                let ids = crate::widgets::brand::LOGOS.iter().copied().chain(["capsule", "windows"]);
                for (n, id) in ids.enumerate() {
                    let at = [ui.at(r, (n % LOGO_COLS) as f32 * (w + 8.0), w), r[1] + (n / LOGO_COLS) as f32 * 84.0, w, 76.0];
                    let own = s.start_button_image_path.is_some();
                    let on = !own && if s.start_button_windows_logo { id == "windows" } else { id == s.logo };
                    let hover = ui.hovered(at);
                    ui.quad(Quad::new(at[0], at[1], at[2], at[3], veil(&t, if hover { 0.14 } else { 0.07 })).radius(12.0).border(if on { 2.0 } else { 1.0 }, if on { t.accent } else { veil(&t, 0.1) }));
                    let (cx, cy, d) = (at[0] + w / 2.0, at[1] + 30.0, 38.0);
                    let pic = [cx - d / 2.0, cy - d / 2.0, d, d];
                    match id {
                        "windows" => {
                            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                                ui.quad(Quad::new(cx + dx * 7.3 - 6.5, cy + dy * 7.3 - 6.5, 13.0, 13.0, [0.0, 0.47, 0.83, 1.0]).radius(1.5));
                            }
                        }
                        "capsule" => {
                            ui.loaded_icon(&crate::widgets::brand::capsule_key("obsidian"), pic);
                        }
                        _ => {
                            ui.loaded_icon(&crate::widgets::brand::logo_key(id), pic);
                        }
                    }
                    ui.label(tri(lang, logo_name(id)), 11.5, if on { 600 } else { 500 }, at[0], w, at[1] + 64.0, Align::Center, if on || hover { t.text } else { t.muted });
                    if ui.clicked(at) {
                        s.use_builtin_start_icon(id == "windows");
                        if id != "windows" {
                            s.logo = id.into();
                        }
                        p.changed = true;
                    }
                }
            }
            Custom::Screens => {
                if !s.bars_per_screen || self.screens < 2 {
                    return;
                }
                let mut items = vec![(screens_text(lang, 2).to_string(), None, self.target == 0)];
                items.extend((1..=self.screens).map(|n| (format!("{} {n}", screens_text(lang, 3)), None, self.target == n)));
                if let Some(i) = pills(ui, [r[0], r[1], r[2], PILL_H], &items, false) {
                    p.cmds.push(Do::Target(i));
                }
            }
            Custom::Diagnostics => {
                let rows = crate::diag::summary(s, lang);
                let lw = 130.0f32.min(r[2] * 0.3);
                for (n, (label, value)) in rows.iter().enumerate() {
                    let cy = r[1] + n as f32 * 22.0 + 11.0;
                    ui.label(label, 12.0, 500, ui.at(r, 0.0, lw), lw, cy, Align::Start, t.muted);
                    let vw = r[2] - lw - 12.0;
                    ui.label(value, 12.0, 500, ui.at(r, lw + 12.0, vw), vw, cy, Align::Start, t.text);
                }
                let y = r[1] + rows.len() as f32 * 22.0 + 10.0;
                if pills(ui, [r[0], y, r[2], PILL_H], &[(native(lang, Text::DiagExport).to_string(), None, true)], true).is_some() {
                    p.acts.push(Act::DiagExport(self.hwnd, lang.code()));
                }
            }
            Custom::Recipes => {
                let apply = tr(lang, "recipes.apply").to_string();
                let aw = pill_w(ui, &apply, false);
                let save = tr(lang, "recipes.saveCurrent");
                let save_w = pill_w(ui, save, false);
                let name_w = (r[2] - save_w - 8.0).max(0.0);
                let field = [ui.at(r, 0.0, name_w), r[1], name_w, FIELD_H];
                let focused = self.focus == Some(Focus::Preset);
                ui.text_field(field, &self.preset_name, tr(lang, "recipes.nameField"), focused.then_some(&mut self.caret), 12.5);
                if focused {
                    self.zone = Some(field);
                }
                if ui.clicked(field) {
                    self.focus_on(Focus::Preset, String::new(), s, p);
                    self.preset_error = false;
                }
                let button = [ui.at(r, r[2] - save_w, save_w), r[1] + (FIELD_H - PILL_H) / 2.0, save_w, PILL_H];
                if pills(ui, button, &[(save.into(), None, true)], false).is_some() {
                    self.save_preset(s, p);
                }
                let mut top = r[1] + FIELD_H + 12.0;
                if self.preset_error {
                    ui.label(tr(lang, "common.error"), 12.0, 500, r[0], r[2], top + 6.0, Align::Start, t.text);
                    top += 24.0;
                }
                for (name, bundle) in &self.presets {
                    let deleting = self.remove_preset.as_ref() == Some(name);
                    let remove = tr(lang, if deleting { "common.delete" } else { "common.remove" });
                    let rw = pill_w(ui, remove, false);
                    let tw = (r[2] - aw - rw - 20.0).max(0.0);
                    ui.label(name, 13.0, 500, ui.at(r, 0.0, tw), tw, top + PILL_H / 2.0, Align::Start, t.text);
                    let restore = [ui.at(r, r[2] - rw - aw - 6.0, aw), top, aw, PILL_H];
                    if pills(ui, restore, &[(apply.clone(), None, false)], false).is_some() {
                        self.confirm = None;
                        self.remove_preset = None;
                        if let Some(items) = crate::presets::apply(bundle, s) {
                            self.preset_error = false;
                            p.changed = true;
                            p.cmds.push(Do::Layout(items));
                        } else {
                            self.preset_error = true;
                        }
                    }
                    let b = [ui.at(r, r[2] - rw, rw), top, rw, PILL_H];
                    if pills(ui, b, &[(remove.into(), None, deleting)], false).is_some() {
                        if deleting {
                            p.cmds.push(Do::Preset(name.clone(), None));
                        } else {
                            self.remove_preset = Some(name.clone());
                        }
                    }
                    top += 38.0;
                }
                let r = [r[0], top, r[2], r[3] - (top - r[1])];
                for (n, rc) in RECIPES.iter().enumerate() {
                    let y = r[1] + n as f32 * 62.0;
                    let box_ = [r[0], y, r[2], 56.0];
                    // Concentric inside the card (16 - 16 → the 8 px floor).
                    ui.quad(Quad::new(box_[0], box_[1], box_[2], box_[3], t.card_hover).radius(8.0));
                    let tw = r[2] - aw - 36.0;
                    let x = ui.at(box_, 12.0, tw);
                    ui.label(&rc.name(lang), 13.0, 600, x, tw, y + 19.0, Align::Start, t.text);
                    ui.label(&rc.desc(lang), 11.5, 400, x, tw, y + 38.0, Align::Start, t.muted);
                    let b = [ui.at(box_, r[2] - 12.0 - aw, aw), y + 14.0, aw, PILL_H];
                    if pills(ui, b, &[(apply.clone(), None, self.confirm == Some(n))], false).is_some() {
                        self.confirm = Some(n);
                    }
                }
                if let Some(n) = self.confirm {
                    let rc = &RECIPES[n];
                    let y = r[1] + RECIPES.len() as f32 * 62.0 + 4.0;
                    let name = rc.name(lang);
                    ui.label(&ui_fill(lang, "recipes.confirmTitle", &[("name", &name)]), 13.0, 600, r[0], r[2], y + 10.0, Align::Start, t.text);
                    ui.label(tr(lang, "recipes.confirmHint"), 11.5, 400, r[0], r[2], y + 28.0, Align::Start, t.muted);
                    let items = [(apply.clone(), None, true), (tr(lang, "sysmenu.cancel").to_string(), None, false)];
                    match pills(ui, [r[0], y + 40.0, r[2], PILL_H], &items, false) {
                        Some(0) => {
                            rc.apply(s);
                            p.changed = true;
                            p.cmds.push(Do::Layout(rc.items()));
                            self.confirm = None;
                        }
                        Some(_) => self.confirm = None,
                        None => {}
                    }
                }
            }
            Custom::Weather | Custom::Prayer => {
                let prayer = k == Custom::Prayer;
                let mawaqit = prayer && s.prayer.source == "mawaqit";
                let current = if !prayer {
                    let pr = &s.providers;
                    if pr.weather_city.is_empty() { String::new() } else { format!("{} · {}, {}", pr.weather_city, format::decimal(lang, pr.weather_latitude, 2), format::decimal(lang, pr.weather_longitude, 2)) }
                } else if mawaqit {
                    s.prayer.mosque_name.clone()
                } else {
                    s.prayer.city.clone()
                };
                ui.label(&current, 12.0, 500, r[0], r[2], r[1] + 9.0, Align::Start, t.muted);
                let f = [r[0], r[1] + 22.0, r[2], FIELD_H];
                let focus = Focus::Place(k);
                let focused = self.focus == Some(focus);
                let placeholder = tr(lang, if !prayer { "weather.searchCity" } else if mawaqit { "prayer.searchMosque" } else { "prayer.searchCity" });
                ui.text_field(f, if focused { &self.place } else { "" }, placeholder, focused.then_some(&mut self.caret), 12.5);
                if ui.clicked(f) && !focused {
                    self.place.clear();
                    self.focus_on(focus, String::new(), s, p);
                }
                if !focused {
                    return;
                }
                self.zone = Some(r);
                let (found, error) = self.place_results(k, s, c);
                let mut pick = None;
                for (n, (title, sub, _)) in found.iter().take(5).enumerate() {
                    let row = [r[0], f[1] + FIELD_H + 4.0 + n as f32 * 34.0, r[2], 32.0];
                    if ui.row(row) {
                        pick = Some(n);
                    }
                    let w = r[2] / 2.0 - 12.0;
                    ui.label(title, 12.5, 500, ui.at(row, 10.0, w), w, row[1] + 16.0, Align::Start, t.text);
                    ui.label(sub, 11.5, 400, ui.at(row, r[2] / 2.0, w), w, row[1] + 16.0, Align::End, t.faint);
                }
                if error {
                    let y = f[1] + FIELD_H + 4.0 + found.len().min(5) as f32 * 34.0 + 11.0;
                    let note = if mawaqit { tr(lang, "prayer.pasteLink") } else { tr(lang, "settings.status.error") };
                    ui.label(note, 11.5, 400, r[0], r[2], y, Align::Start, t.muted);
                }
                if let Some(n) = pick {
                    match found.into_iter().nth(n).map(|x| x.2) {
                        Some(Place::City { name, lat, lon }) if prayer => {
                            s.prayer.source = "city".into();
                            s.prayer.city = name;
                            (s.prayer.latitude, s.prayer.longitude) = (lat, lon);
                        }
                        Some(Place::City { name, lat, lon }) => {
                            s.providers.weather_city = name;
                            (s.providers.weather_latitude, s.providers.weather_longitude) = (lat, lon);
                        }
                        Some(Place::Mosque { slug, name }) => {
                            s.prayer.source = "mawaqit".into();
                            s.prayer.mosque_slug = slug;
                            s.prayer.mosque_name = name;
                        }
                        None => return,
                    }
                    p.changed = true;
                    self.place.clear();
                    self.focus = None;
                    self.refocused = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_tab_shows_on_light_themes_too() {
        for (id, ink) in [("black", 1.0), ("beige", 1.0), ("liquid-glass", 1.0), ("frost", 0.0), ("old-rose", 0.0)] {
            assert_eq!(veil(&theme::theme(id, "#0A84FF"), 0.1)[0], ink, "{id}");
        }
    }

    #[test]
    fn legacy_mode_puts_the_look_back() {
        let mut s = Settings::default();
        s.font = "Georgia".into();
        s.theme = "cobalt".into();
        s.glass_frost_level = 0.7;
        set_legacy(&mut s, true);
        assert!(s.legacy_mode && s.font == "Segoe UI" && s.theme == "liquid-glass" && (s.glass_frost_level - 0.2).abs() < 1e-9);
        set_legacy(&mut s, false);
        assert!(!s.legacy_mode && s.font == "Georgia" && s.theme == "cobalt" && (s.glass_frost_level - 0.7).abs() < 1e-9);
    }


    #[test]
    fn choosing_always_visible_clears_desktop_only_without_changing_fullscreen() {
        let row = table().rows.iter().find(|r| matches!(r.label, Label::Key("settings.visibility"))).unwrap();
        let Ctl::Seg { get, set, .. } = row.ctl else { panic!("visibility selector missing") };
        for hide_on_fullscreen in [false, true] {
            for auto_hide_dock in [false, true] {
                let mut s = Settings { desktop_only: true, auto_hide_dock, hide_on_fullscreen, ..Settings::default() };
                assert_ne!(get(&s), "always");
                set(&mut s, "always");
                assert_eq!(get(&s), "always");
                assert!(!s.auto_hide_dock && !s.desktop_only);
                assert_eq!(s.hide_on_fullscreen, hide_on_fullscreen);
            }
        }
    }

    #[test]
    fn old_themes_have_their_own_colour_and_start_button() {
        for id in OLD_THEMES {
            let (old, new) = (theme::theme(id, "#0A84FF"), theme::theme(id.trim_start_matches("old-"), "#0A84FF"));
            assert!(old.id == id && old.icon_theme && old.surface != new.surface, "{id}");
            assert!(crate::widgets::brand::capsule_png(id).and_then(crate::ui::icons::icon_mips).is_some() && crate::widgets::brand::stone_image(id).is_none(), "{id}");
        }
    }

    fn has(key: &str) -> bool {
        ui_dyn(Lang::En, key).is_some()
    }

    #[test]
    fn every_label_hint_and_choice_has_its_text() {
        let tb = table();
        for sec in &tb.secs {
            if let Label::Key(k) = sec.title {
                assert!(has(k), "section {k}");
            }
            if let Some(d) = sec.desc.filter(|d| d.matches('|').count() != 2) {
                assert!(has(d), "section description {d}");
            }
        }
        for row in &tb.rows {
            if let Label::Key(k) = row.label {
                assert!(has(k), "row {k}");
            }
            if let Some(h) = row.hint.filter(|h| h.matches('|').count() != 2) {
                assert!(has(h), "hint {h}");
            }
            match row.ctl {
                Ctl::Seg { values, name, dot, .. } => {
                    for v in values {
                        let n = name(Lang::En, v);
                        // Numbers, swatches and font names may show as they are; words must come from the dictionaries.
                        let plain = lucent_render::FONTS.contains(v) || v.chars().all(|ch| ch.is_ascii_digit()) || dot.is_some() && n.is_empty();
                        assert!(plain || (n != *v && !n.is_empty()), "choice {v} has no text ({n})");
                    }
                }
                Ctl::Actions(list) => list.iter().for_each(|(l, _)| assert!(matches!(l, Label::Raw(_)) || !matches!(l, Label::Key(k) if !has(k)), "{l:?}")),
                Ctl::Info(_, Some((Label::Key(k), _))) => assert!(has(k), "{k}"),
                Ctl::Secret(name) => assert!(lucent_core::storage::secrets::KNOWN_SECRETS.contains(&name), "{name}"),
                _ => {}
            }
        }
        // Raw text is the same in every language: names only (French settings showed up in all of them).
        let names: Vec<&str> = AI_ACCOUNTS.iter().map(|a| a.0).chain(OTHER_ACCOUNTS.iter().map(|a| a.0)).chain(["Nyxbar", "Wi-Fi", "Bluetooth"]).collect();
        for l in tb.secs.iter().map(|s| s.title).chain(tb.rows.iter().map(|r| r.label)) {
            if let Label::Raw(text) = l {
                assert!(names.contains(&text), "« {text} » is not translated");
            }
        }
        for k in ["common.test", "common.save", "settings.secret.stored", "settings.secret.paste", "settings.title", "settings.search", "settings.noMatch", "modules.filter", "recipes.apply", "recipes.confirmTitle", "recipes.confirmHint", "sysmenu.cancel", "prayer.pasteLink", "prayer.searchMosque", "prayer.searchCity", "weather.searchCity"] {
            assert!(has(k), "{k}");
        }
        for (g, _) in NAV {
            assert!(has(g), "{g}");
        }
        for r in &RECIPES {
            assert!(has(&format!("recipes.{}.name", r.id)) && has(&format!("recipes.{}.desc", r.id)), "recipe {}", r.id);
        }
    }

    #[test]
    fn every_tab_has_rows_and_every_secret_is_reachable() {
        let tb = table();
        for (_, items) in NAV {
            for tab in items.iter() {
                assert!(tb.rows.iter().any(|r| r.tab == *tab), "{tab:?} is empty");
            }
        }
        for name in lucent_core::storage::secrets::KNOWN_SECRETS {
            assert!(tb.rows.iter().any(|r| matches!(r.ctl, Ctl::Secret(n) if n == *name)), "{name} has no field");
        }
        for r in &tb.rows {
            assert_eq!(tb.secs[r.sec].tab, r.tab, "a section spans two tabs");
        }
    }

    #[test]
    fn a_bar_colour_of_ones_own_round_trips() {
        let mut s = Settings::default();
        s.theme = theme::custom_id([280.0, 0.5, 0.2]);
        assert_eq!(bar_hsl(&s), [280.0, 0.5, 0.2]);
        // Through grey and back, the hue is still there: the numbers are kept, not read off the colour.
        set_bar_hsl(&mut s, 1, 0.0);
        set_bar_hsl(&mut s, 1, 0.5);
        assert_eq!(bar_hsl(&s), [280.0, 0.5, 0.2]);
        assert!(theme::theme(&s.theme, "#0A84FF").text[0] > 0.9, "light ink on a dark bar");
        s.theme = theme::custom_id([50.0, 0.8, 0.85]);
        assert!(theme::theme(&s.theme, "#0A84FF").text[0] < 0.2, "dark ink on a light one");
        // Measured on a theme of the list, its hue is found.
        s.theme = "ocean".into();
        assert!((bar_hsl(&s)[0] - 203.0).abs() < 6.0, "{:?}", bar_hsl(&s));
        let names: Vec<&str> = theme::NYXBAR_THEMES.iter().map(|t| t.0).collect();
        assert!(names.iter().all(|n| NEW_THEMES.contains(n)) && NEW_THEMES.iter().all(|n| !new_theme_name(n)[0].is_empty()));
    }

    #[test]
    fn glass_styles_round_trip() {
        let mut s = Settings::default();
        for id in STYLE_IDS {
            apply_style(&mut s, id);
            assert_eq!(style_of(&s), Some(id));
        }
        s.glass_frost_level = 0.42;
        assert_eq!(style_of(&s), None);
    }

    #[test]
    fn pills_wrap_onto_new_lines() {
        let (pos, lines) = wrap(&[40.0, 40.0, 40.0], 100.0);
        assert_eq!(lines, 2);
        assert_eq!(pos, vec![(0.0, 0), (46.0, 0), (0.0, 1)]);
        // A pill wider than the line still gets one of its own.
        assert_eq!(wrap(&[150.0, 20.0], 100.0).1, 2);
        assert_eq!(wrap(&[], 100.0).1, 1);
    }

    #[test]
    fn every_provider_setup_lands_on_its_settings_row() {
        let rows = &table().rows;
        for id in lucent_core::providers::api_poller::PROVIDERS {
            let i = setup_row(id).unwrap_or_else(|| panic!("no settings row for provider {id}"));
            assert!(row_tab(i).is_some(), "{id}: row {i} is not on a tab");
        }
        let github = setup_row("github").unwrap();
        assert!(matches!(rows[github].ctl, Ctl::Secret("github_token")));
        assert_eq!(rows[github].tab, Tab::Accounts);
        let leetcode = setup_row("leetcode").unwrap();
        assert!(matches!(rows[leetcode].label, Label::Key("settings.leetcodeUser")));
        assert_eq!(rows[leetcode].tab, Tab::Integrations);
        let weather = setup_row("weather").unwrap();
        assert!(matches!(rows[weather].label, Label::Key("weather.searchCity")));
        assert_eq!(rows[weather].tab, Tab::Widgets);
        assert!(setup_row("nope").is_none());
    }

    #[test]
    fn search_finds_settings_in_both_languages() {
        let first = |lang, q| search(lang, q).first().map(|&i| table().rows[i].label).map(|l| l.text(Lang::En));
        assert_eq!(first(Lang::Fr, "plein écran").as_deref(), Some(tr(Lang::En, "settings.hideFullscreen")));
        assert_eq!(first(Lang::Fr, "fullscreen").as_deref(), Some(tr(Lang::En, "settings.hideFullscreen")));
        assert!(search(Lang::En, "deepseek").iter().any(|&i| matches!(table().rows[i].ctl, Ctl::Secret("deepseek_api_key"))));
        assert!(search(Lang::En, "zzzzqqq").is_empty());
    }

    #[test]
    fn glass_size_presets_and_dial_share_the_dock_height() {
        let rows = &table().rows;
        let preset_row = rows.iter().position(|row| row.tab == Tab::Appearance && matches!(row.label, Label::Key("settings.size"))).unwrap();
        let Ctl::Seg { values, get: selected, set: select, .. } = rows[preset_row].ctl else { panic!("expected size presets") };
        let Ctl::Slider { get: height, set: drag, min, max, step, .. } = rows[preset_row + 1].ctl else { panic!("expected size dial below presets") };
        assert_eq!((min, max, step), (30.0, 96.0, 1.0));

        let mut settings = Settings { size: "61/12".into(), ..Settings::default() };
        assert_eq!(height(&settings), 61.0);
        for (&preset, px) in values.iter().zip([34.0, 40.0, 48.0, 58.0]) {
            select(&mut settings, preset);
            assert_eq!(height(&settings), px);
            assert_eq!(selected(&settings), preset);
            assert_eq!(settings.dock_extra_height(), 12.0);

            drag(&mut settings, px + step);
            assert_eq!(height(&settings), px + step);
            assert!(!values.contains(&selected(&settings).as_str()));
            drag(&mut settings, px);
            assert_eq!(selected(&settings), preset);
            assert_eq!(settings.dock_extra_height(), 12.0);
        }
    }

    #[test]
    fn extra_height_changes_padding_without_rescaling_icons() {
        let row = table().rows.iter().find(|row| matches!(row.label, Label::Key("settings.dockExtraHeight"))).unwrap();
        let Ctl::Slider { get, set, min, max, step, .. } = row.ctl else { panic!("expected padding dial") };
        assert_eq!((min, max, step), (0.0, MAX_BAR_EXTRA, 1.0));
        let mut s = Settings { size: "40".into(), ..Settings::default() };
        set(&mut s, 12.0);
        assert_eq!((s.dock_content_height(), get(&s), s.dock_height()), (40.0, 12.0, 52.0));
        set_dock_height_from_dial(&mut s, 53.0);
        assert_eq!((get(&s), s.dock_height()), (12.0, 65.0));
        set(&mut s, 0.0);
        assert_eq!((get(&s), s.dock_height()), (0.0, 53.0));
    }

    #[test]
    fn tray_icon_size_presets_and_slider_share_the_pixel_size() {
        let dock_size = theme::size("medium");
        let default_px = crate::widgets::tray::default_icon_px(&dock_size);
        let mut s = Settings::default();

        set_tray_icon_px(&mut s, &dock_size, crate::widgets::tray::TRAY_SMALL_PX);
        assert_eq!(s.tray_icon_size, "small");
        set_tray_icon_px(&mut s, &dock_size, default_px);
        assert_eq!(s.tray_icon_size, "medium");
        set_tray_icon_px(&mut s, &dock_size, crate::widgets::tray::TRAY_LARGE_PX);
        assert_eq!(s.tray_icon_size, "large");

        // Custom pixel value outside presets round-trips through Settings::parse.
        set_tray_icon_px(&mut s, &dock_size, 20.0);
        assert_eq!(s.tray_icon_size, "20");
        let (back, _) = Settings::parse(&serde_json::to_string(&s).unwrap());
        assert_eq!(back.tray_icon_size, "20");
        assert_eq!(crate::widgets::tray::tray_icon_px(&dock_size, &back.tray_icon_size), 20.0);

        // Out-of-range inputs clamp cleanly to [MIN_TRAY_ICON_SIZE, MAX_TRAY_ICON_SIZE].
        set_tray_icon_px(&mut s, &dock_size, 4.0);
        assert_eq!(s.tray_icon_size, "14");
        set_tray_icon_px(&mut s, &dock_size, 99.0);
        assert_eq!(s.tray_icon_size, "36");
    }

    #[test]
    fn recipes_use_known_widgets_and_sizes() {
        for r in &RECIPES {
            let items = r.items();
            // A desktop has no battery: that tile never makes it out of the recipe.
            let layout: Vec<(&str, &str)> = r.layout.iter().copied().filter(|(w, _)| *w != "battery" || lucent_core::win32::power::has_battery()).collect();
            assert_eq!(items.len(), layout.len());
            for (it, (w, span)) in items.iter().zip(layout) {
                let d = picker::CATALOG.iter().find(|d| d.id == w).unwrap_or_else(|| panic!("{w}"));
                assert!(d.sizes.contains(&span), "{w} {span}");
                assert!(it.instance.starts_with(w));
            }
            let mut s = Settings::default();
            r.apply(&mut s);
            assert_eq!(s.theme, r.theme);
        }
    }

    #[test]
    fn number_fields_ignore_what_is_not_a_number() {
        let tb = table();
        let poll = tb.rows.iter().find(|r| matches!(r.label, Label::Key("settings.pollMinutes"))).expect("poll row");
        let Ctl::Text(f) = poll.ctl else { panic!("poll is a field") };
        let mut s = Settings::default();
        (f.set)(&mut s, "abc");
        assert_eq!(s.providers.poll_minutes, Settings::default().providers.poll_minutes);
        (f.set)(&mut s, "500");
        assert_eq!(s.providers.poll_minutes, 120);
        (f.set)(&mut s, " 7 ");
        assert_eq!((f.get)(&s), "7");
    }

    #[test]
    fn window_gap_follows_work_area_reservation() {
        let row = table().rows.iter().find(|r| matches!(r.label, Label::Key("settings.windowGap"))).unwrap();
        let mut s = Settings { window_overlap: "reserve".into(), auto_hide_dock: false, taskbar_mode: "completely_hidden".into(), ..Settings::default() };
        assert!((row.show)(&s));
        s.taskbar_mode = "native".into();
        assert!(!(row.show)(&s));
        s.taskbar_mode = "auto_hide".into();
        s.auto_hide_dock = true;
        assert!(!(row.show)(&s));
    }

    #[test]
    fn slider_ends_survive_the_load_clamps() {
        // A radius slider down to 0 showed « 7 px » that the next load clamped back to 8.
        for row in &table().rows {
            let Ctl::Slider { get, set, min, max, .. } = row.ctl else { continue };
            for v in [min, max] {
                let mut s = Settings::default();
                set(&mut s, v);
                let (back, _) = Settings::parse(&serde_json::to_string(&s).unwrap());
                assert_eq!(get(&back), v, "{:?}", row.label.text(Lang::En));
            }
        }
    }
}

#[cfg(test)]
mod accent_spectrum {
    use super::*;

    #[test]
    fn hues_round_trip_through_the_hex_accent() {
        assert_eq!(hue_hex(0.0), "#FF2626");
        let mut s = Settings::default();
        for h in [0.0, 37.0, 120.0, 200.0, 285.0, 359.0] {
            s.accent = hue_hex(h);
            assert!((accent_hue(&s) - h).abs() <= 1.0, "{h} -> {} -> {}", s.accent, accent_hue(&s));
        }
    }
}
