//! Nyxbar' small widgets: how much of the day, month and year is gone, four looks of the battery, seven clocks and dates,
//! two more weather tiles, the AI plans and the revenue together, one-click switches, coins, currencies, chats, a round
//! play button and the PC's pulse. They read what the other widgets already read; only Crypto and Currency ask the network.

use std::time::{Duration, Instant};

use chrono::{Datelike, Timelike};
use lucent_core::i18n::Lang;
use lucent_core::providers::crypto::COINS;
use lucent_core::win32::media_smtc::MediaCommand;
use lucent_render::{Quad, Rgba};
use serde_json::Value;

use super::data::{flag, list, num, text};
use super::ui::{AMBER, GREEN, RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Need, Span, brand, format};
use crate::ui::paint::Align;
use crate::ui::theme::{ink_on, with_alpha};

/// Every id of this file, in the picker's order.
pub const IDS: [&str; 30] = [
    "pulse", "day-progress", "month-progress", "year-progress", "flip-clock", "segment-clock", "analog-clock", "date", "day-number", "week", "world-time", "clock-weather", "weather-hours", "weather-details",
    "battery-ring", "battery-cells", "battery-gauge", "battery-dots", "ai-limits", "revenue-total", "theme", "show-desktop", "touch-keyboard", "focus", "screenshot", "wallpaper", "crypto", "currency", "chats", "media-mini",
];

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    IDS.into_iter().find(|i| *i == id).map(|id| Box::new(Extra::new(id)) as Box<dyn DockWidget>)
}

/// A string of these widgets: Ukrainian, Russian, else English.
fn l(lang: Lang, uk: &'static str, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Uk => uk,
        Lang::Ru => ru,
        _ => en,
    }
}

// ---------------------------------------------------------------- the pulse

/// A heart that beats faster the busier the processor is: 54 beats a minute at rest, 154 at full load.
pub struct Pulse {
    /// Seconds into this beat.
    at: f32,
    last: Instant,
}

impl Default for Pulse {
    fn default() -> Self {
        Pulse { at: 0.0, last: Instant::now() }
    }
}

pub fn rate(cpu: f32) -> f32 {
    54.0 + cpu.clamp(0.0, 100.0)
}

/// The two thumps of a beat, 0..1, `t` seconds after it starts.
fn thump(t: f32) -> f32 {
    let hit = |at: f32, w: f32| (-((t - at) / w).powi(2)).exp();
    (hit(0.07, 0.05) + 0.55 * hit(0.27, 0.06)).min(1.0)
}

impl Pulse {
    /// How strongly it beats now (0..1), and the seconds until that changes: nothing is redrawn between two beats.
    pub fn step(&mut self, cpu: f32) -> (f32, f32) {
        let now = Instant::now();
        let beat = 60.0 / rate(cpu);
        self.at += now.duration_since(self.last).as_secs_f32();
        self.last = now;
        if self.at >= beat {
            self.at %= beat;
        }
        let moving = self.at < 0.45;
        (if moving { thump(self.at) } else { 0.0 }, if moving { 1.0 / 40.0 } else { (beat - self.at).max(0.01) })
    }
}

pub fn cpu(data: &super::Data) -> f32 {
    data.sample().and_then(|s| num(s, "cpuPercent")).unwrap_or(12.0) as f32
}

// ---------------------------------------------------------------- pure parts

/// The share of the day, the month and the year that is gone.
fn gone(hour: u32, minute: u32, day: u32, month_days: u32, year_day: u32, year_days: u32) -> [f32; 3] {
    let d = (hour as f32 * 60.0 + minute as f32) / 1440.0;
    [d, (day as f32 - 1.0 + d) / month_days as f32, (year_day as f32 - 1.0 + d) / year_days as f32]
}

fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn days_in(y: i32, m: u32) -> u32 {
    match m {
        2 => 28 + u32::from(leap(y)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The lit segments of a digit: top, upper right, lower right, bottom, lower left, upper left, middle.
const SEGMENTS: [u8; 10] = [0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111, 0b1111111, 0b1101111];

/// `amount` of `from` in `to`, with the units of each currency for 1 EUR.
fn convert(rates: &Value, amount: f64, from: &str, to: &str) -> Option<f64> {
    let (a, b) = (num(rates, from)?, num(rates, to)?);
    (a > 0.0).then(|| amount / a * b)
}

const CURRENCIES: [&str; 6] = ["USD", "EUR", "UAH", "PLN", "GBP", "CZK"];
const AMOUNTS: [f64; 5] = [1.0, 10.0, 100.0, 500.0, 1000.0];
/// Programs people chat in, as their name appears on a notification.
const CHATS: [&str; 9] = ["telegram", "whatsapp", "viber", "signal", "discord", "messenger", "slack", "teams", "skype"];

fn is_chat(app: &str) -> bool {
    let app = app.to_lowercase();
    CHATS.iter().any(|c| app.contains(c))
}

/// The word with a capital at its start, as a title on a tile.
fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// « 15:00 », or « 3pm » where the clock counts twelve hours.
fn hour_name(cx: &Cx, hour: u32) -> String {
    let twelve = cx.settings.time_format == "12h" || (cx.settings.time_format != "24h" && cx.lang == Lang::En);
    if twelve { format::hour(cx.lang, "12h", hour) } else { format!("{hour}:00") }
}

/// A coin's price: whole above 1000, four digits below 1.
fn price(lang: Lang, v: f64) -> String {
    format!("${}", if v >= 1000.0 { format::int(lang, v) } else { format::decimal(lang, v, if v >= 1.0 { 2 } else { 4 }) })
}

// ---------------------------------------------------------------- drawing parts

/// One seven-segment digit in `r`.
fn segment(ui: &mut Ui, r: [f32; 4], digit: u32, ink: Rgba) {
    let [x, y, w, h] = r;
    let t = (w * 0.2).max(1.6);
    let half = (h - t) / 2.0;
    let lit = SEGMENTS[digit as usize % 10];
    let across = |dy: f32| [x + t * 0.6, y + dy, w - t * 1.2, t];
    let down = |dx: f32, dy: f32| [x + dx, y + dy + t * 0.6, t, half - t * 0.2];
    let places = [across(0.0), down(w - t, 0.0), down(w - t, half), across(h - t), down(0.0, half), down(0.0, 0.0), across(half)];
    for (i, q) in places.into_iter().enumerate() {
        let on = lit >> i & 1 == 1;
        ui.quad(Quad::new(q[0], q[1], q[2], q[3], if on { ink } else { with_alpha(ink, 0.1) }).radius(t / 2.0));
    }
}

/// A title over a line of detail, from `x` px after the tile's start.
fn two_lines(ui: &mut Ui, r: [f32; 4], x: f32, top: &str, sub: &str, sub_ink: Option<Rgba>) {
    let cx = ui.cx;
    let w = r[2] - x - 8.0;
    let cy = r[1] + r[3] / 2.0;
    ui.label(top, cx.size.font, 600, ui.at(r, x, w), w, cy - super::ls(7.0), Align::Start, cx.theme.text);
    ui.label(sub, cx.size.small, 400, ui.at(r, x, w), w, cy + super::ls(8.0), Align::Start, sub_ink.unwrap_or(cx.theme.muted));
}

/// The tile of a one-click action. True on a click.
fn button(ui: &mut Ui, r: [f32; 4], span: Span, g: char, name: &str, sub: &str, on: bool) -> bool {
    let cx = ui.cx;
    let accent = cx.theme.accent;
    let hit = ui.card(r, true);
    let cy = r[1] + r[3] / 2.0;
    let s = (r[3] - 10.0).min(28.0);
    let x = if span == Span::One { r[0] + (r[2] - s) / 2.0 } else { ui.at(r, 9.0, s) };
    ui.quad(Quad::new(x, cy - s / 2.0, s, s, if on { accent } else { with_alpha(cx.theme.text, 0.1) }).radius(s / 2.0));
    ui.glyph(g, s * 0.54, x + s / 2.0, cy, if on { ink_on(accent) } else { cx.theme.text });
    if span != Span::One {
        two_lines(ui, r, 9.0 + s + 9.0, name, sub, None);
    }
    hit
}

struct Extra {
    id: &'static str,
    pulse: Pulse,
    /// When the network was last asked.
    asked: Option<Instant>,
    /// The minute the flip clock shows, and when it turned.
    turned: Option<(String, String, Instant)>,
    amount: usize,
    /// Windows' dark mode, read now and then.
    dark: Option<(bool, Instant)>,
}

impl Extra {
    fn new(id: &'static str) -> Extra {
        Extra { id, pulse: Pulse::default(), asked: None, turned: None, amount: 2, dark: None }
    }

    /// True once every `every`: time to ask the network again.
    fn due(&mut self, every: Duration) -> bool {
        let due = self.asked.is_none_or(|t| t.elapsed() >= every);
        if due {
            self.asked = Some(Instant::now());
        }
        due
    }

    fn progress(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let d = cx.now.date_naive();
        let [day, month, year] = gone(cx.now.hour(), cx.now.minute(), d.day(), days_in(d.year(), d.month()), d.ordinal(), 365 + u32::from(leap(d.year())));
        let (share, name) = match self.id {
            "day-progress" => (day, l(cx.lang, "День", "День", "Day").to_string()),
            "month-progress" => (month, capital(&format::month(cx.lang, d.month()))),
            _ => (year, d.year().to_string()),
        };
        let pct = format::percent(cx.lang, (share * 100.0).floor() as f64);
        let (text_c, muted, accent) = (cx.theme.text, cx.theme.muted, cx.theme.accent);
        let is_year = self.id == "year-progress";
        if ui.card(r, is_year) && is_year {
            ui.toggle_flyout = true;
        }
        let (cy, small) = (r[1] + r[3] / 2.0, cx.size.small);
        let inner = [r[0] + 10.0, r[1], r[2] - 20.0, r[3]];
        ui.label(&name, small, 600, inner[0], inner[2] * 0.62, cy - super::ls(8.0), Align::Start, muted);
        ui.label_ltr(&pct, if span == Span::One { small } else { cx.size.font }, 700, inner[0], inner[2], cy - super::ls(8.0), if cx.rtl { Align::Start } else { Align::End }, text_c);
        let y = cy + super::ls(8.0);
        match self.id {
            "day-progress" => {
                // Twenty-four hours; the one that runs fills as it goes.
                let w = (inner[2] + 2.0) / 24.0;
                for h in 0..24 {
                    let fill = (share * 24.0 - h as f32).clamp(0.0, 1.0);
                    let x = ui.at(inner, h as f32 * w, w - 2.0);
                    ui.quad(Quad::new(x, y - 4.0, (w - 2.0).max(1.0), 8.0, with_alpha(text_c, 0.13)).radius(1.2));
                    if fill > 0.0 {
                        ui.quad(Quad::new(x, y + 4.0 - 8.0 * fill, (w - 2.0).max(1.0), 8.0 * fill, accent).radius(1.2));
                    }
                }
            }
            "month-progress" => {
                let n = days_in(d.year(), d.month());
                let w = inner[2] / n as f32;
                let s = (w - 1.0).clamp(1.6, 5.0);
                for i in 0..n {
                    let (past, today) = (i + 1 < d.day(), i + 1 == d.day());
                    let s = if today { s + 2.0 } else { s };
                    let x = ui.at(inner, i as f32 * w + (w - s) / 2.0, s);
                    ui.quad(Quad::new(x, y - s / 2.0, s, s, if today { accent } else { with_alpha(text_c, if past { 0.75 } else { 0.16 }) }).radius(s / 2.0));
                }
            }
            _ => ui.progress([inner[0], y - 3.0, inner[2], 6.0], share, accent),
        }
    }

    fn year_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let d = cx.now.date_naive();
        let n = 365 + u32::from(leap(d.year()));
        let (text_c, muted, accent) = (cx.theme.text, cx.theme.muted, cx.theme.accent);
        ui.label(&d.year().to_string(), 20.0, 700, r[0], r[2], r[1] + 12.0, Align::Start, text_c);
        let left = n - d.ordinal();
        let s = match cx.lang {
            Lang::Uk => format!("Лишилось днів: {left}"),
            Lang::Ru => format!("Осталось дней: {left}"),
            _ => format!("{left} days left"),
        };
        ui.label(&s, 12.5, 500, r[0], r[2], r[1] + 12.0, Align::End, muted);
        // One dot a day, a row a month.
        let (top, w) = (r[1] + 36.0, (r[2] - 34.0) / 31.0);
        for m in 1..=12 {
            let y = top + (m - 1) as f32 * 15.0 + 7.0;
            ui.label(format::month_short(cx.lang, m).trim_end_matches('.'), 10.5, 500, ui.at(r, 0.0, 32.0), 32.0, y, Align::Start, if m == d.month() { text_c } else { muted });
            for day in 1..=days_in(d.year(), m) {
                let (past, today) = ((m, day) < (d.month(), d.day()), (m, day) == (d.month(), d.day()));
                let s = if today { 7.5 } else { 5.0 };
                let x = ui.at(r, 34.0 + (day - 1) as f32 * w + (w - s) / 2.0, s);
                ui.quad(Quad::new(x, y - s / 2.0, s, s, if today { accent } else { with_alpha(text_c, if past { 0.72 } else { 0.14 }) }).radius(s / 2.0));
            }
        }
        36.0 + 12.0 * 15.0
    }

    fn clocks(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let d = cx.now.date_naive();
        let (text_c, muted, accent) = (cx.theme.text, cx.theme.muted, cx.theme.accent);
        let (cy, small) = (r[1] + r[3] / 2.0, cx.size.small);
        ui.card(r, false);
        let time = format::time(cx.lang, &cx.settings.time_format, &cx.now);
        let hour12 = time.chars().any(char::is_alphabetic);
        let (h, m) = (if hour12 { (cx.now.hour() + 11) % 12 + 1 } else { cx.now.hour() }, cx.now.minute());
        let digits = [h / 10, h % 10, m / 10, m % 10];
        match self.id {
            "flip-clock" => {
                let (h, m) = (format!("{}{}", digits[0], digits[1]), format!("{}{}", digits[2], digits[3]));
                let now = format!("{h}{m}");
                let was = match &self.turned {
                    Some((shown, was, at)) if *shown == now => (at.elapsed().as_secs_f32() < 0.45).then(|| (was.clone(), at.elapsed().as_secs_f32() / 0.45)),
                    Some((shown, _, _)) => { let old = shown.clone(); self.turned = Some((now.clone(), old.clone(), Instant::now())); Some((old, 0.0)) }
                    None => { self.turned = Some((now.clone(), now.clone(), Instant::now() - Duration::from_secs(1))); None }
                };
                let was = was.filter(|_| !crate::motion::reduced());
                let (ch, gap) = (r[3] - 8.0, 5.0);
                let cw = ((r[2] - gap - 12.0) / 2.0).min(ch * 1.15);
                let x0 = r[0] + (r[2] - 2.0 * cw - gap) / 2.0;
                for (i, v) in [&h, &m].into_iter().enumerate() {
                    let b = [x0 + i as f32 * (cw + gap), cy - ch / 2.0, cw, ch];
                    ui.quad(Quad::new(b[0], b[1], b[2], b[3], [0.09, 0.09, 0.11, 1.0]).radius(6.0).ramp(0.0, [0.0, 0.5, 0.501], [[0.24, 0.24, 0.27, 1.0], [0.17, 0.17, 0.19, 1.0], [0.09, 0.09, 0.11, 1.0]]));
                    let fs = ch * 0.72;
                    let ink = [0.97, 0.97, 0.98, 1.0];
                    let old = was.as_ref().map(|(w, k)| (w.get(i * 2..i * 2 + 2).unwrap_or("").to_string(), *k)).filter(|(w, _)| w != v);
                    match old {
                        // The upper leaf falls: the old number squeezes toward the fold, then the new one opens below it.
                        Some((w, k)) => {
                            let fold = b[1] + ch / 2.0;
                            ui.clipped([b[0], b[1], cw, ch / 2.0], |ui| ui.label_ltr(v, fs, 700, b[0], cw, cy, Align::Center, ink));
                            ui.clipped([b[0], fold, cw, ch / 2.0], |ui| ui.label_ltr(&w, fs, 700, b[0], cw, cy, Align::Center, ink));
                            let (shown, up) = if k < 0.5 { (w.as_str(), true) } else { (v.as_str(), false) };
                            let open = ch / 2.0 * if up { 1.0 - 2.0 * k } else { 2.0 * k - 1.0 };
                            let leaf = if up { [b[0], fold - open, cw, open] } else { [b[0], fold, cw, open] };
                            ui.quad(Quad::new(leaf[0], leaf[1], leaf[2], leaf[3], if up { [0.2, 0.2, 0.23, 1.0] } else { [0.11, 0.11, 0.13, 1.0] }));
                            ui.clipped(leaf, |ui| ui.label_ltr(shown, fs, 700, b[0], cw, cy, Align::Center, ink));
                            ui.wake_in(1.0 / 60.0);
                        }
                        None => { ui.label_ltr(v, fs, 700, b[0], cw, cy, Align::Center, ink); }
                    }
                    ui.quad(Quad::new(b[0], cy - 0.6, cw, 1.2, [0.0, 0.0, 0.0, 0.55]));
                }
            }
            "segment-clock" => {
                let two = span != Span::One;
                let (h, w) = (r[3] - 14.0, (r[3] - 14.0) * 0.5);
                let w = w.min((r[2] - 12.0) / 5.4);
                let total = 4.0 * w + 2.0 * w * 0.28 + w * 0.8;
                let x0 = if two { r[0] + 12.0 } else { r[0] + (r[2] - total) / 2.0 };
                let mut x = x0;
                for (i, d) in digits.iter().take(4).enumerate() {
                    // No leading zero on a twelve-hour clock.
                    if !(i == 0 && *d == 0 && hour12) {
                        segment(ui, [x, cy - h / 2.0, w, h], *d, accent);
                    }
                    x += w * 1.28;
                    if i == 1 {
                        let s = (w * 0.2).max(1.8);
                        for dy in [-h * 0.2, h * 0.2] {
                            ui.quad(Quad::new(x + w * 0.05, cy + dy - s / 2.0, s, s, accent).radius(s / 2.0));
                        }
                        x += w * 0.52;
                    }
                }
                if two {
                    let left = x - r[0] + 8.0;
                    two_lines(ui, r, left, &format::weekday(cx.lang, d.weekday().num_days_from_monday()), &format::month_day(cx.lang, d), None);
                }
            }
            "analog-clock" => {
                let s = r[3] - 4.0;
                let c = (if span == Span::One { r[0] + r[2] / 2.0 } else { ui.at(r, 8.0, s) + s / 2.0 }, cy);
                ui.quad(Quad::new(c.0 - s / 2.0, cy - s / 2.0, s, s, with_alpha(text_c, 0.06)).radius(s / 2.0).border(1.0, with_alpha(text_c, 0.25)));
                for i in 0..12 {
                    super::clock::hand(ui, c, i as f32 * 30.0, s * 0.4, s * 0.45, if i % 3 == 0 { 1.8 } else { 1.0 }, with_alpha(text_c, if i % 3 == 0 { 0.85 } else { 0.4 }));
                }
                let (h, m) = (cx.now.hour() as f32, cx.now.minute() as f32);
                super::clock::hand(ui, c, ((h % 12.0) + m / 60.0) * 30.0, 0.0, s * 0.24, 2.4, text_c);
                super::clock::hand(ui, c, m * 6.0, 0.0, s * 0.36, 1.7, text_c);
                ui.quad(Quad::new(c.0 - 1.8, cy - 1.8, 3.6, 3.6, accent).radius(1.8));
                if span != Span::One {
                    two_lines(ui, r, s + 18.0, &time, &format::month_day(cx.lang, d), None);
                }
            }
            "date" => {
                let day = format::weekday(cx.lang, d.weekday().num_days_from_monday());
                let name = capital(&day);
                let (a, b) = (cx.size.font + if span == Span::One { 0.0 } else { 3.0 }, small);
                ui.label(&name, a, 700, r[0] + 6.0, r[2] - 12.0, cy - super::ls(7.0), Align::Center, text_c);
                ui.label(&format::month_day(cx.lang, d), b, 500, r[0] + 6.0, r[2] - 12.0, cy + super::ls(9.0), Align::Center, muted);
            }
            "day-number" => {
                // A page off a wall calendar.
                let (h, w) = (r[3] - 6.0, (r[3] - 6.0) * 1.05);
                let x = r[0] + (r[2] - w) / 2.0;
                let y = cy - h / 2.0;
                ui.quad(Quad::new(x, y, w, h, [0.97, 0.97, 0.98, 1.0]).radius(6.0));
                ui.clipped([x, y, w, h * 0.32], |ui| ui.quad(Quad::new(x, y, w, h, RED).radius(6.0)));
                ui.label(&format::weekday_short(cx.lang, d.weekday().num_days_from_monday()).replace('.', "").to_uppercase(), h * 0.21, 700, x, w, y + h * 0.16, Align::Center, [1.0; 4]);
                ui.label_ltr(&d.day().to_string(), h * 0.5, 700, x, w, y + h * 0.66, Align::Center, [0.1, 0.1, 0.12, 1.0]);
            }
            "week" => {
                let start = format::first_weekday(cx.lang);
                let today = d.weekday().num_days_from_monday();
                let back = (today + 7 - start) % 7;
                let w = (r[2] - 12.0) / 7.0;
                for i in 0..7 {
                    let day = d + chrono::Duration::days(i as i64 - back as i64);
                    let on = i == back;
                    let x = ui.at([r[0] + 6.0, r[1], r[2] - 12.0, r[3]], i as f32 * w, w);
                    if on {
                        ui.quad(Quad::new(x + 1.0, r[1] + 3.0, w - 2.0, r[3] - 6.0, accent).radius(8.0));
                    }
                    let ink = if on { ink_on(accent) } else if i < back { with_alpha(text_c, 0.5) } else { text_c };
                    let name: String = format::weekday_short(cx.lang, (start + i) % 7).replace('.', "").chars().take(2).collect();
                    ui.label(&name, small - 1.0, 600, x, w, cy - super::ls(8.0), Align::Center, with_alpha(ink, 0.75));
                    ui.label_ltr(&day.day().to_string(), cx.size.font, 700, x, w, cy + super::ls(7.0), Align::Center, ink);
                }
            }
            "world-time" => {
                let (name, zone) = cx.settings.world_clocks.first().map_or(("New York".to_string(), "America/New_York".to_string()), |c| (c.label.clone(), c.time_zone.clone()));
                let there = super::clock::in_zone(cx, &zone);
                let time = there.map_or_else(|| "--:--".into(), |t| format::time(cx.lang, &cx.settings.time_format, &t));
                let apart = there.map_or(0, |t| ((t - cx.now.naive_local()).num_minutes() as f32 / 60.0).round() as i64);
                let sub = format!("{name}  {}{apart}", if apart >= 0 { "+" } else { "" });
                ui.label_ltr(&time, cx.size.font + if span == Span::One { 1.0 } else { 5.0 }, 700, r[0] + 6.0, r[2] - 12.0, cy - super::ls(7.0), Align::Center, text_c);
                ui.label(&sub, small, 500, r[0] + 6.0, r[2] - 12.0, cy + super::ls(10.0), Align::Center, muted);
            }
            _ => {
                // Time, date and temperature, three blocks of one tile; on the small one the time lies over the other two.
                let v = super::provider::view(cx, "weather");
                let temp = v.data.and_then(|d| num(d, "current")).map_or("--°".into(), |t| format!("{}°", t.round() as i64));
                if span == Span::One {
                    let (x, w, h) = (r[0] + 3.0, r[2] - 6.0, r[3] - 6.0);
                    let top = h * 0.54;
                    ui.quad(Quad::new(x, r[1] + 3.0, w, top, with_alpha(accent, 0.92)).radius(7.0));
                    ui.label_ltr(&time, cx.size.font, 700, x, w, r[1] + 3.0 + top / 2.0, Align::Center, ink_on(accent));
                    let y = r[1] + 3.0 + top + (h - top) / 2.0 + 0.5;
                    let day = format!("{} {}", format::weekday_short(cx.lang, d.weekday().num_days_from_monday()).trim_end_matches('.'), d.day());
                    ui.label(&day, small, 600, ui.at(r, 6.0, w * 0.58), w * 0.58, y, Align::Start, text_c);
                    ui.label_ltr(&temp, small, 600, ui.at(r, r[2] - 6.0 - w * 0.36, w * 0.36), w * 0.36, y, if cx.rtl { Align::Start } else { Align::End }, muted);
                    return;
                }
                let w = (r[2] - 8.0) / 3.0;
                for (i, (s, fill)) in [(time, with_alpha(accent, 0.9)), (format::day_month(cx.lang, &cx.settings.date_format, d), with_alpha(text_c, 0.12)), (temp, with_alpha(AMBER, 0.85))].into_iter().enumerate() {
                    let x = ui.at([r[0] + 4.0, r[1], r[2] - 8.0, r[3]], i as f32 * w, w);
                    ui.quad(Quad::new(x + 1.0, r[1] + 4.0, w - 2.0, r[3] - 8.0, fill).radius(8.0));
                    let ink = match i { 0 => ink_on(accent), 1 => text_c, _ => [0.12, 0.08, 0.0, 1.0] };
                    ui.label_ltr(&s, cx.size.font, 700, x + 2.0, w - 4.0, cy, Align::Center, ink);
                }
            }
        }
    }

    fn weather(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let v = super::provider::view(cx, "weather");
        let Some(d) = v.data else {
            super::provider::state_tile(ui, r, span, "weather", super::provider::Mark::Glyph(glyph::CLOUD), cx.t("weather.name"), &v);
            return;
        };
        ui.card(r, false);
        let (text_c, muted) = (cx.theme.text, cx.theme.muted);
        let (cy, small) = (r[1] + r[3] / 2.0, cx.size.small);
        let deg = |v: Option<f64>| v.map_or("--°".to_string(), |t| format!("{}°", t.round() as i64));
        if self.id == "weather-hours" {
            let n = match span { Span::One => 2, Span::Two => 4, _ => 6 };
            let w = (r[2] - 8.0) / n as f32;
            for (i, h) in list(d, "hourly").iter().take(n).enumerate() {
                let x = ui.at([r[0] + 4.0, r[1], r[2] - 8.0, r[3]], i as f32 * w, w);
                let hour: u32 = text(h, "time").get(11..13).and_then(|t| t.parse().ok()).unwrap_or(0);
                let label = if i == 0 { l(cx.lang, "зараз", "сейчас", "now").to_string() } else { hour_name(cx, hour) };
                ui.label(&label, small - 1.5, 500, x, w, cy - super::ls(12.0), Align::Center, muted);
                super::weather::weather_glyph(ui, num(h, "code").map(|c| c as i64), (6..20).contains(&hour), x + w / 2.0, cy + super::ls(1.0), 13.0);
                ui.label_ltr(&deg(num(h, "temp")), small, 600, x, w, cy + super::ls(13.0), Align::Center, text_c);
            }
            return;
        }
        // Rain of the next hours, the wind, the day's range.
        let rain = list(d, "hourly").iter().take(6).filter_map(|h| num(h, "precip")).fold(0.0, f64::max);
        let wind = num(d, "wind").map_or("--".into(), |w| format::int(cx.lang, w));
        let cells = [
            (l(cx.lang, "Дощ", "Дождь", "Rain"), format::percent(cx.lang, rain)),
            (l(cx.lang, "Вітер", "Ветер", "Wind"), format!("{wind} {}", l(cx.lang, "км/год", "км/ч", "km/h"))),
            (l(cx.lang, "День", "День", "Today"), format!("{} / {}", deg(num(d, "high")), deg(num(d, "low")))),
        ];
        let n = if span == Span::One { 1 } else if span == Span::Two { 2 } else { 3 };
        let w = (r[2] - 12.0) / n as f32;
        for (i, (name, value)) in cells.into_iter().take(n).enumerate() {
            let x = ui.at([r[0] + 6.0, r[1], r[2] - 12.0, r[3]], i as f32 * w, w);
            ui.label(&value, cx.size.font, 700, x + 2.0, w - 4.0, cy - super::ls(7.0), Align::Center, text_c);
            ui.label(name, small, 500, x + 2.0, w - 4.0, cy + super::ls(9.0), Align::Center, muted);
        }
    }

    fn battery(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            ui.act(Act::Open("ms-settings:powersleep".into()));
        }
        let s = cx.data.sample();
        let level = s.filter(|s| flag(s, "hasBattery")).and_then(|s| num(s, "batteryPercent")).map(|p| p as f32);
        let charging = s.is_some_and(|s| flag(s, "charging"));
        let (text_c, muted) = (cx.theme.text, cx.theme.muted);
        let cy = r[1] + r[3] / 2.0;
        let Some(p) = level else {
            // A desktop PC.
            ui.glyph(glyph::POWER, 16.0, r[0] + if span == Span::One { r[2] / 2.0 } else { 20.0 }, cy, muted);
            if span != Span::One {
                two_lines(ui, r, 36.0, l(cx.lang, "Від мережі", "От сети", "Plugged in"), l(cx.lang, "Батареї немає", "Батареи нет", "No battery"), None);
            }
            return;
        };
        let color = if charging { GREEN } else if p <= 15.0 { RED } else if p <= 35.0 { AMBER } else { cx.theme.accent };
        let n = format!("{}", p.round() as i64);
        let state = if charging { l(cx.lang, "Заряджається", "Заряжается", "Charging") } else { l(cx.lang, "Від батареї", "От батареи", "On battery") };
        match self.id {
            "battery-ring" => {
                let d = r[3] - 4.0;
                let c = (if span == Span::One { r[0] + r[2] / 2.0 } else { ui.at(r, 8.0, d) + d / 2.0 }, cy);
                brand::ring(ui, c, d, 3.4, p, color);
                ui.label_ltr(&n, d * 0.34, 700, c.0 - d / 2.0, d, cy, Align::Center, text_c);
                if charging {
                    ui.glyph(glyph::BOLT, 8.0, c.0, cy + d * 0.32, GREEN);
                }
                if span != Span::One {
                    two_lines(ui, r, d + 18.0, &format!("{n}%"), state, None);
                }
            }
            "battery-cells" => {
                // Twelve cells in a case.
                let lw = ui.measure(&n, cx.size.font + 2.0, 700) + 8.0;
                let b = [ui.at(r, 10.0, r[2] - 20.0 - lw), cy - 8.0, r[2] - 20.0 - lw, 16.0];
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], [0.0; 4]).radius(5.0).border(1.2, with_alpha(text_c, 0.4)));
                let w = (b[2] - 6.0) / 12.0;
                for i in 0..12 {
                    let on = p > i as f32 * 100.0 / 12.0;
                    let x = ui.at([b[0] + 3.0, b[1], b[2] - 6.0, b[3]], i as f32 * w, w);
                    ui.quad(Quad::new(x + 0.7, b[1] + 3.2, (w - 1.4).max(1.0), b[3] - 6.4, if on { color } else { with_alpha(text_c, 0.1) }).radius(1.4));
                }
                ui.label_ltr(&n, cx.size.font + 2.0, 700, ui.at(r, r[2] - 10.0 - lw, lw), lw, cy, if cx.rtl { Align::Start } else { Align::End }, text_c);
            }
            "battery-gauge" => {
                // A dial from empty to full, its needle on the charge.
                let d = (r[3] - 6.0) * 1.45;
                let c = (if span == Span::One { r[0] + r[2] / 2.0 } else { ui.at(r, 8.0, d) + d / 2.0 }, r[1] + r[3] - 7.0);
                let rad = d / 2.0 - 2.0;
                for i in 0..=10 {
                    let a = -75.0 + 15.0 * i as f32;
                    let on = p >= i as f32 * 10.0;
                    super::clock::hand(ui, c, a, rad * 0.8, rad, if i % 5 == 0 { 2.4 } else { 1.4 }, if i <= 1 { RED } else if on { color } else { with_alpha(text_c, 0.25) });
                }
                super::clock::hand(ui, c, -75.0 + 1.5 * p, 0.0, rad * 0.66, 2.0, text_c);
                ui.quad(Quad::new(c.0 - 3.0, c.1 - 3.0, 6.0, 6.0, text_c).radius(3.0));
                if span != Span::One {
                    two_lines(ui, r, d + 16.0, &format!("{n}%"), state, None);
                }
            }
            _ => {
                // The charge as a field of dots that fills from the start.
                let cols = if span == Span::One { 10 } else { 20 };
                let lw = ui.measure(&n, cx.size.font + 2.0, 700) + 8.0;
                let w = r[2] - 20.0 - lw;
                let (dx, dy) = (w / cols as f32, (r[3] - 12.0) / 5.0);
                let s = (dx.min(dy) - 1.6).clamp(1.6, 4.4);
                for i in 0..cols * 5 {
                    let on = (i as f32 + 0.5) / (cols * 5) as f32 * 100.0 <= p;
                    let x = ui.at(r, 10.0 + (i / 5) as f32 * dx, s);
                    ui.quad(Quad::new(x, r[1] + 6.0 + (4 - i % 5) as f32 * dy + (dy - s) / 2.0, s, s, if on { color } else { with_alpha(text_c, 0.14) }).radius(s / 2.0));
                }
                ui.label_ltr(&n, cx.size.font + 2.0, 700, ui.at(r, r[2] - 10.0 - lw, lw), lw, cy, if cx.rtl { Align::Start } else { Align::End }, text_c);
            }
        }
    }

    fn together(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let (text_c, muted) = (cx.theme.text, cx.theme.muted);
        let (cy, small) = (r[1] + r[3] / 2.0, cx.size.small);
        if self.id == "ai-limits" {
            ui.card(r, false);
            // The plans that answered, the fullest first.
            let mut plans: Vec<(&str, f64)> = ["claude", "chatgpt", "gemini", "grok", "glm", "antigravity", "deepseek"]
                .into_iter()
                .filter_map(|id| {
                    let d = super::provider::view(cx, id).data?;
                    let top = list(d, "tiers").iter().filter_map(|t| num(t, "percent")).fold(None, |m: Option<f64>, p| Some(m.map_or(p, |m| m.max(p))))?;
                    Some((id, top))
                })
                .collect();
            plans.sort_by(|a, b| b.1.total_cmp(&a.1));
            if plans.is_empty() {
                ui.glyph(glyph::PULSE, 16.0, ui.at(r, 10.0, 16.0) + 8.0, cy, muted);
                if span != Span::One {
                    two_lines(ui, r, 34.0, l(cx.lang, "Ліміти ШІ", "Лимиты ИИ", "AI limits"), l(cx.lang, "Увійди в Акаунтах", "Войди в Аккаунтах", "Sign in under Accounts"), None);
                }
                return;
            }
            let rows = plans.iter().take(2).collect::<Vec<_>>();
            let h = r[3] / rows.len() as f32;
            for (i, (id, p)) in rows.into_iter().enumerate() {
                let y = r[1] + h * (i as f32 + 0.5);
                brand::brand(ui, id, ui.at(r, 8.0, 14.0), y - 7.0, 14.0);
                let pw = ui.measure("100%", small, 600) + 2.0;
                let color = if *p >= 90.0 { RED } else if *p >= 70.0 { AMBER } else { GREEN };
                let bw = r[2] - 28.0 - pw - 14.0;
                if bw > 10.0 {
                    ui.progress([ui.at(r, 28.0, bw), y - 2.5, bw, 5.0], *p as f32 / 100.0, color);
                }
                ui.label_ltr(&format::percent(cx.lang, *p), small, 600, ui.at(r, r[2] - 8.0 - pw, pw), pw, y, if cx.rtl { Align::Start } else { Align::End }, text_c);
            }
            return;
        }
        if ui.card(r, true) {
            for id in super::more::STORES {
                ui.act(Act::Refresh(id.into()));
            }
        }
        // Every connected store in the currency of the first one; the others would need a rate of their own.
        let (mut sum, mut goal, mut cur, mut stores) = (0.0, 0.0, "", 0);
        for id in super::more::STORES {
            let Some(d) = super::provider::view(cx, id).data else { continue };
            if cur.is_empty() {
                cur = text(d, "currency");
            }
            if text(d, "currency") == cur {
                sum += num(d, "total30d").unwrap_or(0.0);
                goal += num(d, "goal").unwrap_or(0.0);
                stores += 1;
            }
        }
        if stores == 0 {
            ui.glyph('\u{E8C7}', 16.0, ui.at(r, 10.0, 16.0) + 8.0, cy, muted);
            if span != Span::One {
                two_lines(ui, r, 34.0, l(cx.lang, "Увесь дохід", "Весь доход", "Total revenue"), l(cx.lang, "Додай ключ магазину", "Добавь ключ магазина", "Add a store's key"), None);
            }
            return;
        }
        let top = format::money(cx.lang, sum, cur, true);
        ui.label_ltr(&top, cx.size.font + 3.0, 700, r[0] + 10.0, r[2] - 20.0, cy - super::ls(7.0), if cx.rtl { Align::End } else { Align::Start }, text_c);
        let sub = if goal > 0.0 { format!("{} {}", format::percent(cx.lang, sum / goal * 100.0), l(cx.lang, "від цілі", "от цели", "of the goal")) } else { l(cx.lang, "за 30 днів", "за 30 дней", "in 30 days").to_string() };
        ui.label(&sub, small, 400, r[0] + 10.0, r[2] - 20.0, cy + super::ls(10.0), Align::Start, muted);
    }

    fn switches(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let lang = cx.lang;
        match self.id {
            "theme" => {
                if self.dark.is_none_or(|(_, at)| at.elapsed() > Duration::from_secs(3)) {
                    self.dark = Some((lucent_core::win32::color_mode::dark().unwrap_or(true), Instant::now()));
                }
                let dark = self.dark.is_some_and(|(d, _)| d);
                let (g, sub) = if dark { (glyph::MOON, l(lang, "Темна", "Тёмная", "Dark")) } else { (glyph::SUN, l(lang, "Світла", "Светлая", "Light")) };
                if button(ui, r, span, g, l(lang, "Тема Windows", "Тема Windows", "Windows theme"), sub, dark) {
                    self.dark = Some((!dark, Instant::now()));
                    ui.act(Act::DarkMode(!dark));
                }
            }
            "show-desktop" => {
                if button(ui, r, span, glyph::GPU, l(lang, "Робочий стіл", "Рабочий стол", "Desktop"), l(lang, "Сховати вікна", "Скрыть окна", "Hide the windows"), false) {
                    ui.act(Act::ShowDesktop);
                }
            }
            "touch-keyboard" => {
                if button(ui, r, span, glyph::KEYBOARD, l(lang, "Клавіатура", "Клавиатура", "Keyboard"), l(lang, "На екрані", "На экране", "On the screen"), false) {
                    ui.act(Act::Open("osk.exe".into()));
                }
            }
            "focus" => {
                let on = cx.settings.do_not_disturb;
                let sub = if on { l(lang, "Увімкнено", "Включено", "On") } else { l(lang, "Вимкнено", "Выключено", "Off") };
                if button(ui, r, span, if on { glyph::BELL_OFF } else { glyph::BELL }, l(lang, "Не турбувати", "Не беспокоить", "Do not disturb"), sub, on) {
                    ui.act(Act::Dnd(!on));
                }
            }
            "screenshot" => {
                if button(ui, r, span, '\u{E722}', l(lang, "Знімок екрана", "Снимок экрана", "Screenshot"), l(lang, "Вибрати ділянку", "Выбрать область", "Pick an area"), false) {
                    ui.act(Act::Open("ms-screenclip:".into()));
                }
            }
            _ => {
                let scenes = &crate::wallpaper::SCENES;
                let s = cx.settings;
                let at = scenes.iter().position(|x| x.id == s.wallpaper_scene);
                let hit = ui.card(r, true);
                let h = r[3] - 8.0;
                let w = if span == Span::One { r[2] - 8.0 } else { h * 1.6 };
                let pic = [ui.at(r, 4.0, w), r[1] + 4.0, w, h];
                let shown = at.filter(|_| s.wallpaper_on).is_some_and(|i| ui.loaded_icon(&format!("wall:{}", scenes[i].id), pic));
                if !shown {
                    ui.quad(Quad::new(pic[0], pic[1], pic[2], pic[3], with_alpha(cx.theme.text, 0.1)).radius(7.0));
                    ui.glyph(glyph::PHOTO, 15.0, pic[0] + w / 2.0, pic[1] + h / 2.0, cx.theme.text);
                }
                if span != Span::One {
                    let name = at.map_or(l(lang, "Свій файл", "Свой файл", "Own file"), |i| l(lang, scenes[i].name[0], scenes[i].name[1], scenes[i].name[2]));
                    two_lines(ui, r, w + 12.0, name, l(lang, "Клацни: наступна", "Клик: следующая", "Click for the next"), None);
                }
                if hit {
                    let next = if s.wallpaper_on { at.map_or(0, |i| (i + 1) % scenes.len()) } else { at.unwrap_or(0) };
                    ui.act(Act::Scene(scenes[next].id.into()));
                }
            }
        }
    }

    fn crypto(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let coin = cx.opt("coin").unwrap_or(COINS[0]).to_string();
        if self.due(Duration::from_secs(60)) {
            ui.act(Act::Quotes(coin.clone()));
        }
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let data = cx.data.get("crypto");
        let c = &data["coins"][coin.as_str()];
        let cy = r[1] + r[3] / 2.0;
        let (text_c, muted, small) = (cx.theme.text, cx.theme.muted, cx.size.small);
        let Some(p) = num(c, "price") else {
            two_lines(ui, r, 10.0, &coin, cx.t("common.loading"), None);
            return;
        };
        let ch = num(c, "change").unwrap_or(0.0);
        let tint = if ch >= 0.0 { GREEN } else { RED };
        let pct = format!("{}{}%", if ch >= 0.0 { "+" } else { "" }, format::decimal(cx.lang, ch, 1));
        let line: Vec<f32> = if text(data, "coin") == coin { list(data, "line").iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect() } else { Vec::new() };
        let room = if span == Span::One || line.len() < 3 { r[2] - 16.0 } else { (r[2] - 20.0) * 0.56 };
        ui.label_ltr(&price(cx.lang, p), cx.size.font, 700, ui.at(r, 8.0, room), room, cy - super::ls(7.0), if cx.rtl { Align::End } else { Align::Start }, text_c);
        let cw = ui.label_ltr(&coin, small, 600, ui.at(r, 8.0, room), room, cy + super::ls(9.0), if cx.rtl { Align::End } else { Align::Start }, muted) + 6.0;
        if span != Span::One || cw + 30.0 < room {
            ui.label_ltr(&pct, small, 600, ui.at(r, 8.0 + cw, room - cw), room - cw, cy + super::ls(9.0), if cx.rtl { Align::End } else { Align::Start }, tint);
        }
        if room < r[2] - 16.0 {
            // From the day's lowest price up.
            let low = line.iter().copied().fold(f32::MAX, f32::min);
            let lifted: Vec<f32> = line.iter().map(|v| v - low).collect();
            let w = r[2] - room - 24.0;
            ui.spark([ui.at(r, r[2] - 8.0 - w, w), r[1] + 7.0, w, r[3] - 14.0], &lifted, None, tint);
        }
    }

    fn crypto_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let coin = cx.opt("coin").unwrap_or(COINS[0]).to_string();
        let data = cx.data.get("crypto");
        ui.label(l(cx.lang, "Криптовалюти", "Криптовалюты", "Crypto"), 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let mut y = r[1] + 28.0;
        for c in COINS {
            let b = [r[0], y, r[2], 34.0];
            if ui.row(b) {
                ui.act(Act::WidgetOption(cx.instance.to_string(), "coin", c.into()));
                ui.act(Act::Quotes(c.into()));
            }
            let on = c == coin;
            if on {
                ui.quad(Quad::new(ui.at(b, 2.0, 3.0), y + 9.0, 3.0, 16.0, cx.theme.accent).radius(1.5));
            }
            ui.label_ltr(c, 13.0, if on { 700 } else { 600 }, ui.at(b, 12.0, 70.0), 70.0, y + 17.0, if cx.rtl { Align::End } else { Align::Start }, cx.theme.text);
            let v = &data["coins"][c];
            if let Some(p) = num(v, "price") {
                let ch = num(v, "change").unwrap_or(0.0);
                ui.label_ltr(&price(cx.lang, p), 13.0, 600, ui.at(b, 80.0, b[2] - 160.0), b[2] - 160.0, y + 17.0, if cx.rtl { Align::Start } else { Align::End }, cx.theme.text);
                ui.label_ltr(&format!("{}{}%", if ch >= 0.0 { "+" } else { "" }, format::decimal(cx.lang, ch, 2)), 12.0, 600, ui.at(b, b[2] - 76.0, 68.0), 68.0, y + 17.0, if cx.rtl { Align::Start } else { Align::End }, if ch >= 0.0 { GREEN } else { RED });
            }
            y += 36.0;
        }
        ui.label("Binance, USDT", 10.5, 400, r[0], r[2], y + 8.0, Align::Start, cx.theme.faint);
        y + 18.0 - r[1]
    }

    fn pair<'a>(cx: &Cx<'a>) -> (&'a str, &'a str) {
        let home = if cx.lang == Lang::Uk { "UAH" } else { "EUR" };
        let pick = |key, default| cx.settings.widget_options.get(cx.instance).and_then(|o| o.get(key)).map_or(default, String::as_str);
        (pick("from", "USD"), pick("to", home))
    }

    fn currency(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if self.due(Duration::from_secs(3600)) {
            ui.act(Act::Rates);
        }
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let (from, to) = Self::pair(cx);
        let one = convert(cx.data.get("rates"), 1.0, from, to);
        let value = one.map_or("--".into(), |v| format::decimal(cx.lang, v, if v >= 0.1 { 2 } else { 4 }));
        let cy = r[1] + r[3] / 2.0;
        let x = if span == Span::One { 0.0 } else { 34.0 };
        if span != Span::One {
            let s = 24.0;
            let gx = ui.at(r, 8.0, s);
            ui.quad(Quad::new(gx, cy - s / 2.0, s, s, with_alpha(GREEN, 0.22)).radius(s / 2.0));
            let sign = match from { "USD" => "$", "EUR" => "€", "UAH" => "₴", "PLN" => "zł", "GBP" => "£", _ => "Kč" };
            ui.label_ltr(sign, if sign.chars().count() > 1 { 10.0 } else { 14.0 }, 700, gx, s, cy, Align::Center, GREEN);
        }
        let b = [if cx.rtl { r[0] } else { r[0] + x }, r[1], r[2] - x, r[3]];
        let al = if span == Span::One { Align::Center } else { Align::Start };
        ui.label(&value, cx.size.font + 1.0, 700, b[0] + 6.0, b[2] - 12.0, cy - super::ls(7.0), al, cx.theme.text);
        ui.label_ltr(&format!("{from} → {to}"), cx.size.small, 500, b[0] + 6.0, b[2] - 12.0, cy + super::ls(9.0), al, cx.theme.muted);
    }

    fn currency_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let (from, to) = Self::pair(cx);
        let rates = cx.data.get("rates");
        let amount = AMOUNTS[self.amount.min(AMOUNTS.len() - 1)];
        let (text_c, muted, accent) = (cx.theme.text, cx.theme.muted, cx.theme.accent);
        let out = convert(rates, amount, from, to).map_or("--".into(), |v| format::decimal(cx.lang, v, 2));
        ui.label(&format!("{} {from}", format::int(cx.lang, amount)), 13.0, 500, r[0], r[2], r[1] + 9.0, Align::Start, muted);
        ui.label(&format!("{out} {to}"), 24.0, 700, r[0], r[2], r[1] + 36.0, Align::Start, text_c);
        let mut y = r[1] + 62.0;
        let mut chips = |ui: &mut Ui, names: &[String], on: usize, y: f32| -> Option<usize> {
            let n = names.len() as f32;
            let w = (r[2] - 5.0 * (n - 1.0)) / n;
            let mut hit = None;
            for (i, name) in names.iter().enumerate() {
                let b = [ui.at(r, i as f32 * (w + 5.0), w), y, w, 28.0];
                let hover = ui.hovered(b);
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], if i == on { accent } else { with_alpha(text_c, if hover { 0.16 } else { 0.08 }) }).radius(9.0));
                ui.label_ltr(name, 11.5, 600, b[0], w, y + 14.0, Align::Center, if i == on { ink_on(accent) } else { text_c });
                if ui.clicked(b) {
                    hit = Some(i);
                }
            }
            hit
        };
        if let Some(i) = chips(ui, &AMOUNTS.map(|a| (a as i64).to_string()), self.amount, y) {
            self.amount = i;
        }
        for (key, now, title) in [("from", from, l(cx.lang, "З", "Из", "From")), ("to", to, l(cx.lang, "У", "В", "To"))] {
            y += 40.0;
            ui.label(title, 11.0, 500, r[0], r[2], y + 2.0, Align::Start, muted);
            y += 12.0;
            let on = CURRENCIES.iter().position(|c| *c == now).unwrap_or(0);
            if let Some(i) = chips(ui, &CURRENCIES.map(String::from), on, y) {
                // The same currency on both sides swaps them.
                if key == "from" && CURRENCIES[i] == to {
                    ui.act(Act::WidgetOption(cx.instance.to_string(), "to", from.into()));
                }
                if key == "to" && CURRENCIES[i] == from {
                    ui.act(Act::WidgetOption(cx.instance.to_string(), "from", to.into()));
                }
                ui.act(Act::WidgetOption(cx.instance.to_string(), key, CURRENCIES[i].into()));
            }
        }
        y += 40.0;
        ui.label(l(cx.lang, "Курси ЄЦБ і НБУ за сьогодні", "Курсы ЕЦБ и НБУ на сегодня", "Today's rates of the ECB and the NBU"), 10.5, 400, r[0], r[2], y, Align::Start, cx.theme.faint);
        y + 10.0 - r[1]
    }

    fn chats(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let notes: Vec<&Value> = list(cx.data.get("notifications"), "notes").iter().filter(|n| is_chat(text(n, "app"))).collect();
        let cy = r[1] + r[3] / 2.0;
        let some = !notes.is_empty();
        ui.glyph('\u{E8BD}', 17.0, ui.at(r, 10.0, 17.0) + 8.5, cy, if some { cx.theme.accent } else { cx.theme.muted });
        if span == Span::One {
            let w = r[2] - 40.0;
            ui.label_ltr(&notes.len().to_string(), cx.size.font, 700, ui.at(r, 32.0, w), w, cy, if cx.rtl { Align::Start } else { Align::End }, cx.theme.text);
            return;
        }
        match notes.first() {
            Some(n) => {
                let top = if notes.len() > 1 { format!("{}  +{}", text(n, "title"), notes.len() - 1) } else { text(n, "title").to_string() };
                two_lines(ui, r, 35.0, &top, text(n, "body").lines().next().unwrap_or_default(), None);
            }
            None => two_lines(ui, r, 35.0, l(cx.lang, "Чати", "Чаты", "Chats"), l(cx.lang, "Усе прочитано", "Всё прочитано", "All read"), None),
        }
    }

    fn chats_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let notes: Vec<&Value> = list(cx.data.get("notifications"), "notes").iter().filter(|n| is_chat(text(n, "app"))).take(7).collect();
        ui.label(l(cx.lang, "Чати", "Чаты", "Chats"), 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let mut y = r[1] + 30.0;
        if notes.is_empty() {
            y += ui.wrapped(l(cx.lang, "Тут збираються непрочитані з Telegram, WhatsApp, Viber, Signal, Discord, Teams та інших. Nyxbar бере їх зі сповіщень Windows.", "Здесь собираются непрочитанные из Telegram, WhatsApp, Viber, Signal, Discord, Teams и других. Nyxbar берёт их из уведомлений Windows.", "Unread messages of Telegram, WhatsApp, Viber, Signal, Discord, Teams and others gather here. Nyxbar reads them from Windows' notifications."), 12.0, 400, r[0], r[2], y, 17.0, cx.theme.muted);
            return y + 4.0 - r[1];
        }
        for n in notes {
            let b = [r[0], y, r[2], 50.0];
            let aumid = text(n, "aumid");
            if ui.row(b) {
                if !aumid.is_empty() {
                    ui.act(Act::Launch(format!(r"shell:AppsFolder\{aumid}")));
                }
                ui.act(Act::NoteDismiss(num(n, "id").unwrap_or(0.0) as u32));
                ui.close_flyout = true;
            }
            let icon = [ui.at(b, 8.0, 26.0), y + 12.0, 26.0, 26.0];
            if aumid.is_empty() {
                ui.glyph('\u{E8BD}', 16.0, icon[0] + 13.0, icon[1] + 13.0, cx.theme.muted);
            } else {
                ui.app_icon(&format!(r"shell:AppsFolder\{aumid}"), icon);
            }
            let w = r[2] - 52.0;
            ui.label(text(n, "title"), 13.0, 600, ui.at(b, 44.0, w), w, y + 17.0, Align::Start, cx.theme.text);
            ui.label(text(n, "body").lines().next().unwrap_or_default(), 12.0, 400, ui.at(b, 44.0, w), w, y + 34.0, Align::Start, cx.theme.muted);
            y += 52.0;
        }
        y - r[1]
    }

    fn media(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        ui.card(r, false);
        let m = cx.data.get("media:state");
        let playing = text(m, "status") == "Playing";
        let d = r[3] - 6.0;
        let cy = r[1] + r[3] / 2.0;
        let c = (if span == Span::One { r[0] + r[2] / 2.0 } else { ui.at(r, 6.0, d) + d / 2.0 }, cy);
        let length = num(m, "durationMs").unwrap_or(0.0);
        let mut at = num(m, "positionMs").unwrap_or(0.0);
        if playing && length > 0.0 {
            at += (cx.now.timestamp_millis() as f64 - num(m, "positionAt").unwrap_or(0.0)).clamp(0.0, length);
            ui.wake_in(1.0);
        }
        let share = if length > 0.0 { (at / length * 100.0).clamp(0.0, 100.0) } else { 0.0 };
        brand::ring(ui, c, d, 3.0, share as f32, cx.theme.accent);
        let b = [c.0 - d / 2.0 + 4.0, cy - d / 2.0 + 4.0, d - 8.0, d - 8.0];
        if ui.icon_button(b, if playing { glyph::PAUSE } else { glyph::PLAY }, d * 0.36, cx.theme.text, Some(with_alpha(cx.theme.text, 0.08))) {
            ui.act(Act::Media(MediaCommand::TogglePlayPause));
        }
        if span != Span::One {
            let title = text(m, "title");
            two_lines(ui, r, d + 15.0, if title.is_empty() { l(cx.lang, "Нічого не грає", "Ничего не играет", "Nothing playing") } else { title }, text(m, "artist"), None);
        }
    }

    fn heart(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let load = cpu(cx.data);
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let beat = if crate::motion::reduced() {
            0.0
        } else {
            let (beat, wake) = self.pulse.step(load);
            ui.wake_in(wake);
            beat
        };
        let cy = r[1] + r[3] / 2.0;
        let s = (r[3] - 12.0) * (0.9 + 0.2 * beat);
        let hx = ui.at(r, 8.0, r[3] - 10.0) + (r[3] - 10.0) / 2.0;
        ui.loaded_icon(&brand::logo_key("heart"), [hx - s / 2.0, cy - s / 2.0, s, s]);
        let bpm = format!("{}", rate(load).round() as i64);
        let x = r[3] + 4.0;
        let w = r[2] - x - 8.0;
        if span == Span::One {
            ui.label_ltr(&bpm, cx.size.font + 2.0, 700, ui.at(r, x, w), w, cy, Align::Center, cx.theme.text);
            return;
        }
        let nw = 46.0;
        ui.label_ltr(&bpm, cx.size.font + 5.0, 700, ui.at(r, x, nw), nw, cy - super::ls(6.0), if cx.rtl { Align::End } else { Align::Start }, cx.theme.text);
        ui.label(l(cx.lang, "уд/хв", "уд/мин", "bpm"), cx.size.small, 500, ui.at(r, x, nw), nw, cy + super::ls(11.0), Align::Start, cx.theme.muted);
        // The line of a cardiogram: flat, then this beat's spike.
        let g = [ui.at(r, x + nw + 4.0, w - nw - 4.0), r[1] + 6.0, w - nw - 4.0, r[3] - 12.0];
        let mid = g[1] + g[3] * 0.56;
        let k = 0.25 + 0.75 * beat;
        let shape = [(0.0, 0.0), (0.24, 0.0), (0.32, -0.14), (0.4, 0.0), (0.46, 0.1), (0.53, -0.95), (0.6, 0.42), (0.66, 0.0), (0.76, -0.2), (0.86, 0.0), (1.0, 0.0)];
        let pts: Vec<(f32, f32)> = shape.iter().map(|(u, v)| (g[0] + g[2] * u, mid + v * g[3] * 0.5 * k)).collect();
        brand::polyline(ui, &pts, 1.7, if load >= 85.0 { RED } else { [1.0, 0.44, 0.57, 1.0] });
    }

    fn heart_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let s = cx.data.sample();
        let load = cpu(cx.data);
        let mood = match load as u32 {
            0..=25 => l(cx.lang, "Спокійний", "Спокойный", "Calm"),
            26..=60 => l(cx.lang, "У роботі", "В работе", "At work"),
            61..=84 => l(cx.lang, "Стараюсь щосили", "Стараюсь изо всех сил", "Working hard"),
            _ => l(cx.lang, "На межі", "На пределе", "At its limit"),
        };
        ui.label(l(cx.lang, "Пульс комп'ютера", "Пульс компьютера", "The PC's pulse"), 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        ui.label(mood, 12.5, 600, r[0], r[2], r[1] + 10.0, Align::End, if load >= 85.0 { RED } else { GREEN });
        let mut y = r[1] + 32.0;
        for (name, v) in [(l(cx.lang, "Процесор", "Процессор", "Processor"), Some(load as f64)), (l(cx.lang, "Пам'ять", "Память", "Memory"), s.and_then(|s| num(s, "ramPercent"))), (l(cx.lang, "Відеокарта", "Видеокарта", "Graphics"), s.and_then(|s| num(s, "gpuPercent")))] {
            let Some(v) = v else { continue };
            ui.label(name, 12.0, 500, r[0], r[2], y + 6.0, Align::Start, cx.theme.muted);
            ui.label_ltr(&format::percent(cx.lang, v), 12.0, 600, r[0], r[2], y + 6.0, if cx.rtl { Align::Start } else { Align::End }, cx.theme.text);
            ui.progress([r[0], y + 18.0, r[2], 6.0], v as f32 / 100.0, if v >= 85.0 { RED } else if v >= 65.0 { AMBER } else { cx.theme.accent });
            y += 36.0;
        }
        y += ui.wrapped(l(cx.lang, "Серце б'ється частіше, коли процесор зайнятий: від 54 ударів у спокої до 154.", "Сердце бьётся чаще, когда процессор занят: от 54 ударов в покое до 154.", "The heart beats faster when the processor is busy: from 54 at rest to 154."), 11.5, 400, r[0], r[2], y, 16.0, cx.theme.faint);
        y + 4.0 - r[1]
    }
}

impl DockWidget for Extra {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        match self.id {
            "pulse" => self.heart(ui, r, span),
            "day-progress" | "month-progress" | "year-progress" => self.progress(ui, r, span),
            "flip-clock" | "segment-clock" | "analog-clock" | "date" | "day-number" | "week" | "world-time" | "clock-weather" => self.clocks(ui, r, span),
            "weather-hours" | "weather-details" => self.weather(ui, r, span),
            "battery-ring" | "battery-cells" | "battery-gauge" | "battery-dots" => self.battery(ui, r, span),
            "ai-limits" | "revenue-total" => self.together(ui, r, span),
            "crypto" => self.crypto(ui, r, span),
            "currency" => self.currency(ui, r, span),
            "chats" => self.chats(ui, r, span),
            "media-mini" => self.media(ui, r, span),
            _ => self.switches(ui, r, span),
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        match self.id {
            "pulse" => Some(290.0),
            "year-progress" => Some(380.0),
            "crypto" => Some(280.0),
            "currency" => Some(330.0),
            "chats" => Some(320.0),
            _ => None,
        }
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        match self.id {
            "pulse" => self.heart_flyout(ui, r),
            "year-progress" => self.year_flyout(ui, r),
            "crypto" => self.crypto_flyout(ui, r),
            "currency" => self.currency_flyout(ui, r),
            "chats" => self.chats_flyout(ui, r),
            _ => 0.0,
        }
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        match self.id {
            "pulse" | "battery-ring" | "battery-cells" | "battery-gauge" | "battery-dots" => vec![Need::Telemetry],
            "weather-hours" | "weather-details" | "clock-weather" | "ai-limits" | "revenue-total" => vec![Need::Providers],
            "chats" => vec![Need::Notifications],
            "media-mini" => vec![Need::Media],
            _ => Vec::new(),
        }
    }

    fn tick(&self, cx: &Cx, _open: bool) -> Option<f32> {
        match self.id {
            "crypto" => Some(60.0),
            "currency" => Some(3600.0),
            "theme" => Some(4.0),
            "pulse" | "battery-ring" | "battery-cells" | "battery-gauge" | "battery-dots" | "ai-limits" | "revenue-total" | "show-desktop" | "touch-keyboard" | "focus" | "screenshot" | "wallpaper" | "chats" | "media-mini" => None,
            _ => Some(super::clock::to_next_minute(cx)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_run_from_midnight_to_midnight() {
        assert_eq!(gone(0, 0, 1, 31, 1, 365), [0.0; 3]);
        let [d, m, y] = gone(12, 0, 16, 31, 350, 365);
        assert!((d - 0.5).abs() < 1e-6 && (m - 0.5).abs() < 1e-6 && y > 0.957 && y < 0.958);
        assert_eq!((days_in(2028, 2), days_in(2026, 2), days_in(2100, 2), days_in(2026, 12)), (29, 28, 28, 31));
    }

    #[test]
    fn digits_light_their_segments() {
        assert_eq!(SEGMENTS.map(|s: u8| s.count_ones()), [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
    }

    #[test]
    fn the_heart_rests_between_beats_and_hurries_with_the_load() {
        assert_eq!((rate(0.0), rate(100.0), rate(250.0)), (54.0, 154.0, 154.0));
        assert!(thump(0.07) > 0.95 && thump(0.16) < 0.1 && thump(0.27) > 0.5 && thump(0.45) < 0.01);
        let mut p = Pulse { at: 0.6, last: Instant::now() };
        let (beat, wake) = p.step(0.0);
        assert!(beat == 0.0 && wake > 0.4 && wake <= 0.52, "{wake}");
    }

    #[test]
    fn chats_are_told_from_other_apps() {
        assert!(is_chat("Telegram Desktop") && is_chat("WhatsApp") && is_chat("Microsoft Teams"));
        assert!(!is_chat("Outlook") && !is_chat(""));
    }
}
