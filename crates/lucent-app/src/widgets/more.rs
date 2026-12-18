//! Nyxbar's Lumabar-parity widgets: a stock watchlist, the revenue chart, quick commands, the audio output switch,
//! and the Downloads and Screenshots folders. They follow the same rules as the others: a tile, an optional flyout,
//! nothing read more often than it changes.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lucent_core::i18n::Lang;
use lucent_core::providers::stocks;
use lucent_render::Quad;
use serde_json::Value;

use super::data::{flag, list, num, text};
use super::ui::{GREEN, RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Need, Span, format};
use crate::ui::paint::Align;
use crate::ui::theme::with_alpha;

pub const IDS: [&str; 6] = ["stocks", "revenue-chart", "commands", "audio-output", "downloads", "screenshots"];

/// The stores the revenue widgets read, in the order the chart stacks them.
pub const STORES: [&str; 8] = ["stripe", "polar", "dodo", "shopify", "lemonsqueezy", "paddle", "gumroad", "datafast"];

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    IDS.into_iter().find(|i| *i == id).map(|id| Box::new(More { id, asked: None, files: None }) as Box<dyn DockWidget>)
}

fn l(lang: Lang, uk: &'static str, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Uk => uk,
        Lang::Ru => ru,
        _ => en,
    }
}

/// One quick command: its words, the program and its arguments.
struct Command {
    uk: &'static str,
    ru: &'static str,
    en: &'static str,
    exe: &'static str,
    args: &'static str,
    icon: char,
}

const COMMANDS: [Command; 8] = [
    Command { uk: "Диспетчер завдань", ru: "Диспетчер задач", en: "Task Manager", exe: "taskmgr.exe", args: "", icon: glyph::CPU },
    Command { uk: "Термінал", ru: "Терминал", en: "Terminal", exe: "wt.exe", args: "", icon: glyph::CODE },
    Command { uk: "Заблокувати ПК", ru: "Заблокировать ПК", en: "Lock PC", exe: "rundll32.exe", args: "user32.dll,LockWorkStation", icon: glyph::LOCK },
    Command { uk: "Знімок області", ru: "Снимок области", en: "Snip an area", exe: "ms-screenclip:", args: "", icon: glyph::PHOTO },
    Command { uk: "Калькулятор", ru: "Калькулятор", en: "Calculator", exe: "calc.exe", args: "", icon: glyph::LIST },
    Command { uk: "Диспетчер пристроїв", ru: "Диспетчер устройств", en: "Device Manager", exe: "devmgmt.msc", args: "", icon: glyph::USB },
    Command { uk: "Очистити кеш DNS", ru: "Очистить кэш DNS", en: "Flush DNS", exe: "cmd.exe", args: "/c ipconfig /flushdns", icon: glyph::GLOBE },
    Command { uk: "Параметри Windows", ru: "Параметры Windows", en: "Windows Settings", exe: "ms-settings:", args: "", icon: glyph::SETTINGS },
];

/// A folder's newest files, read at most every 20 s.
struct Files {
    at: Instant,
    count: usize,
    newest: Vec<(String, PathBuf)>,
}

fn folder(id: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    Some(match id {
        "downloads" => home.join("Downloads"),
        _ => home.join("Pictures").join("Screenshots"),
    })
}

fn read_folder(dir: &PathBuf) -> (usize, Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, Vec::new()) };
    let mut all: Vec<(SystemTime, String, PathBuf)> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // Half-done downloads and the folder's own files are not shown.
            if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") || name.ends_with(".crdownload") || name.ends_with(".part") || name.ends_with(".tmp") {
                return None;
            }
            Some((e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), name, e.path()))
        })
        .collect();
    let count = all.len();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    (count, all.into_iter().take(6).map(|(_, n, p)| (n, p)).collect())
}

struct More {
    id: &'static str,
    asked: Option<Instant>,
    files: Option<Files>,
}

impl More {
    fn due(&mut self, every: Duration) -> bool {
        let due = self.asked.is_none_or(|t| t.elapsed() >= every);
        if due {
            self.asked = Some(Instant::now());
        }
        due
    }

    fn files(&mut self) -> &Files {
        if self.files.as_ref().is_none_or(|f| f.at.elapsed() >= Duration::from_secs(20)) {
            let (count, newest) = folder(self.id).map(|d| read_folder(&d)).unwrap_or_default();
            self.files = Some(Files { at: Instant::now(), count, newest });
        }
        self.files.as_ref().expect("read above")
    }

    fn tickers(cx: &Cx) -> String {
        cx.opt("tickers").map(str::to_string).unwrap_or_else(|| stocks::DEFAULT.join(","))
    }

    // ---- Stock Watchlist ---------------------------------------------------------------------

    fn stocks(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let list_s = Self::tickers(cx);
        if self.due(Duration::from_secs(120)) {
            ui.act(Act::Stocks(list_s.clone()));
        }
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let data = cx.data.get("stocks");
        let order = stocks::parse(&list_s);
        let pick = cx.opt("ticker").map(str::to_string).filter(|t| order.contains(t)).unwrap_or_else(|| order[0].clone());
        let q = &data["quotes"][pick.as_str()];
        let cy = r[1] + r[3] / 2.0;
        let (text_c, muted, small) = (cx.theme.text, cx.theme.muted, cx.size.small);
        let Some(p) = num(q, "price") else {
            ui.label_ltr(&pick, cx.size.font, 700, ui.at(r, 10.0, r[2] - 20.0), r[2] - 20.0, cy - super::ls(7.0), Align::Start, text_c);
            ui.label(cx.t("common.loading"), small, 400, ui.at(r, 10.0, r[2] - 20.0), r[2] - 20.0, cy + super::ls(9.0), Align::Start, muted);
            return;
        };
        let ch = num(q, "change").unwrap_or(0.0);
        let tint = if ch >= 0.0 { GREEN } else { RED };
        let line: Vec<f32> = list(q, "line").iter().filter_map(Value::as_f64).map(|v| v as f32).collect();
        let room = if span == Span::One || line.len() < 3 { r[2] - 18.0 } else { (r[2] - 20.0) * 0.52 };
        let al = if cx.rtl { Align::End } else { Align::Start };
        ui.label_ltr(&format::decimal(cx.lang, p, 2), cx.size.font, 700, ui.at(r, 9.0, room), room, cy - super::ls(7.0), al, text_c);
        let tw = ui.label_ltr(&pick, small, 700, ui.at(r, 9.0, room), room, cy + super::ls(9.0), al, muted) + 6.0;
        let pct = format!("{}{}%", if ch >= 0.0 { "+" } else { "" }, format::decimal(cx.lang, ch, 2));
        ui.label_ltr(&pct, small, 600, ui.at(r, 9.0 + tw, room - tw), room - tw, cy + super::ls(9.0), al, tint);
        if room < r[2] - 18.0 {
            let low = line.iter().copied().fold(f32::MAX, f32::min);
            let lifted: Vec<f32> = line.iter().map(|v| v - low).collect();
            let w = r[2] - room - 26.0;
            ui.spark([ui.at(r, r[2] - 9.0 - w, w), r[1] + 7.0, w, r[3] - 14.0], &lifted, None, tint);
        }
    }

    fn stocks_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let list_s = Self::tickers(cx);
        let order = stocks::parse(&list_s);
        let pick = cx.opt("ticker").map(str::to_string).filter(|t| order.contains(t)).unwrap_or_else(|| order[0].clone());
        let data = cx.data.get("stocks");
        ui.label(l(cx.lang, "Акції", "Акции", "Stock Watchlist"), 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let mut y = r[1] + 28.0;
        for t in &order {
            let b = [r[0], y, r[2], 34.0];
            if ui.row(b) {
                ui.act(Act::WidgetOption(cx.instance.to_string(), "ticker", t.clone()));
            }
            let on = *t == pick;
            if on {
                ui.quad(Quad::new(ui.at(b, 2.0, 3.0), y + 9.0, 3.0, 16.0, cx.theme.accent).radius(1.5));
            }
            let al = if cx.rtl { Align::End } else { Align::Start };
            ui.label_ltr(t, 13.0, if on { 700 } else { 600 }, ui.at(b, 12.0, 80.0), 80.0, y + 17.0, al, cx.theme.text);
            let q = &data["quotes"][t.as_str()];
            if let Some(p) = num(q, "price") {
                let ch = num(q, "change").unwrap_or(0.0);
                let end = if cx.rtl { Align::Start } else { Align::End };
                ui.label_ltr(&format!("{} {}", format::decimal(cx.lang, p, 2), text(q, "currency")), 13.0, 600, ui.at(b, 90.0, b[2] - 170.0), b[2] - 170.0, y + 17.0, end, cx.theme.text);
                let pct = format!("{}{}%", if ch >= 0.0 { "+" } else { "" }, format::decimal(cx.lang, ch, 2));
                ui.label_ltr(&pct, 12.0, 600, ui.at(b, b[2] - 76.0, 68.0), 68.0, y + 17.0, end, if ch >= 0.0 { GREEN } else { RED });
            }
            y += 36.0;
        }
        let hint = l(cx.lang, "Тікери змінюються в налаштуваннях віджета. Дані: Yahoo Finance, із затримкою.", "Тикеры меняются в настройках виджета. Данные: Yahoo Finance, с задержкой.", "Change the tickers in the widget's settings. Data: Yahoo Finance, delayed.");
        y += ui.wrapped(hint, 10.5, 400, r[0], r[2], y + 2.0, 14.0, cx.theme.faint);
        y + 8.0 - r[1]
    }

    // ---- Revenue Chart -----------------------------------------------------------------------

    /// The last 30 days of every connected store in the first one's currency, day by day.
    fn revenue_days(cx: &Cx) -> (Vec<f32>, String, usize) {
        let (mut days, mut cur, mut n) = (vec![0.0f32; 30], String::new(), 0);
        for id in STORES {
            let Some(d) = super::provider::view(cx, id).data else { continue };
            if cur.is_empty() {
                cur = text(d, "currency").to_string();
            }
            if text(d, "currency") != cur {
                continue;
            }
            n += 1;
            for (i, v) in list(d, "daily").iter().filter_map(Value::as_f64).enumerate().take(30) {
                days[i] += v as f32;
            }
        }
        (days, cur, n)
    }

    fn revenue_chart(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            for id in STORES {
                ui.act(Act::Refresh(id.into()));
            }
        }
        let (days, cur, n) = Self::revenue_days(cx);
        let (text_c, muted, small) = (cx.theme.text, cx.theme.muted, cx.size.small);
        let cy = r[1] + r[3] / 2.0;
        if n == 0 {
            ui.label(l(cx.lang, "Підключіть магазин", "Подключите магазин", "Connect a store"), small, 500, r[0] + 10.0, r[2] - 20.0, cy, Align::Center, muted);
            return;
        }
        let total: f32 = days.iter().sum();
        let big = format::money(cx.lang, total as f64, &cur, true);
        let left = if span == Span::One { r[2] - 20.0 } else { (ui.measure(&big, cx.size.font + 2.0, 700) + 4.0).max(54.0) };
        let al = if cx.rtl { Align::End } else { Align::Start };
        ui.label_ltr(&big, cx.size.font + 2.0, 700, ui.at(r, 10.0, left), left, cy - super::ls(7.0), al, text_c);
        ui.label(l(cx.lang, "30 днів", "30 дней", "30 days"), small, 400, ui.at(r, 10.0, left), left, cy + super::ls(9.0), Align::Start, muted);
        if span == Span::One {
            return;
        }
        // Bars: one a day, today brightest; the chart keeps 10 px on each side.
        let x0 = 10.0 + left + 10.0;
        let w = r[2] - x0 - 10.0;
        if w < 30.0 {
            return;
        }
        let max = days.iter().copied().fold(0.0f32, f32::max).max(1.0);
        let gap = 2.0;
        let bw = ((w - gap * 29.0) / 30.0).max(1.0);
        let (top, h) = (r[1] + 8.0, r[3] - 16.0);
        for (i, v) in days.iter().enumerate() {
            let bh = (v / max * h).max(2.0);
            let x = ui.at(r, x0 + i as f32 * (bw + gap), bw);
            let c = with_alpha(cx.theme.accent, if i == 29 { 1.0 } else { 0.35 + 0.45 * i as f32 / 29.0 });
            ui.quad(Quad::new(x, top + h - bh, bw, bh, c).radius((bw / 2.0).min(2.0)));
        }
    }

    // ---- Commands ----------------------------------------------------------------------------

    fn commands(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let cy = r[1] + r[3] / 2.0;
        if span == Span::One {
            ui.glyph(glyph::CODE, 18.0, r[0] + r[2] / 2.0, cy, cx.theme.text);
            return;
        }
        ui.glyph(glyph::CODE, 16.0, ui.at(r, 12.0, 16.0) + 8.0, cy, cx.theme.accent);
        ui.label(l(cx.lang, "Команди", "Команды", "Commands"), cx.size.font, 600, ui.at(r, 36.0, r[2] - 44.0), r[2] - 44.0, cy - super::ls(7.0), Align::Start, cx.theme.text);
        ui.label(l(cx.lang, "8 швидких дій", "8 быстрых действий", "8 quick actions"), cx.size.small, 400, ui.at(r, 36.0, r[2] - 44.0), r[2] - 44.0, cy + super::ls(9.0), Align::Start, cx.theme.muted);
    }

    fn commands_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        ui.label(l(cx.lang, "Команди", "Команды", "Commands"), 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let mut y = r[1] + 28.0;
        for c in &COMMANDS {
            let b = [r[0], y, r[2], 32.0];
            if ui.row(b) {
                ui.act(Act::Run(c.exe.into(), c.args.into()));
                ui.close_flyout = true;
            }
            ui.glyph(c.icon, 14.0, ui.at(b, 10.0, 14.0) + 7.0, y + 16.0, cx.theme.muted);
            ui.label(l(cx.lang, c.uk, c.ru, c.en), 13.0, 500, ui.at(b, 34.0, b[2] - 40.0), b[2] - 40.0, y + 16.0, Align::Start, cx.theme.text);
            y += 33.0;
        }
        y + 4.0 - r[1]
    }

    // ---- Audio Output ------------------------------------------------------------------------

    fn audio_output(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let s = cx.data.get("audio:state");
        let devices = list(s, "devices");
        let now = devices.iter().position(|d| flag(d, "isDefault"));
        // A click moves the sound to the next speaker, round and round.
        if ui.card(r, devices.len() > 1) && devices.len() > 1 {
            let next = &devices[(now.unwrap_or(0) + 1) % devices.len()];
            ui.act(Act::AudioDevice(text(next, "id").to_string()));
        }
        let name = now.map(|i| text(&devices[i], "name")).filter(|n| !n.is_empty()).unwrap_or(cx.t("volume.unknownDevice"));
        let cy = r[1] + r[3] / 2.0;
        let (text_c, muted, small) = (cx.theme.text, cx.theme.muted, cx.size.small);
        if span == Span::One {
            ui.glyph('\u{E7F5}', 18.0, r[0] + r[2] / 2.0, cy - super::ls(5.0), text_c);
            let n = format!("{}/{}", now.map_or(0, |i| i + 1), devices.len());
            ui.label_ltr(&n, small - 1.0, 600, r[0], r[2], cy + super::ls(11.0), Align::Center, muted);
            return;
        }
        ui.glyph('\u{E7F5}', 16.0, ui.at(r, 12.0, 16.0) + 8.0, cy, cx.theme.accent);
        let w = r[2] - 44.0;
        ui.label(name, cx.size.font - 1.0, 600, ui.at(r, 36.0, w), w, cy - super::ls(7.0), Align::Start, text_c);
        let hint = if devices.len() > 1 { l(cx.lang, "Натисніть, щоб змінити", "Нажмите, чтобы сменить", "Click to switch") } else { l(cx.lang, "Єдиний вихід", "Единственный выход", "The only output") };
        ui.label(hint, small, 400, ui.at(r, 36.0, w), w, cy + super::ls(9.0), Align::Start, muted);
    }

    // ---- Downloads / Screenshots -------------------------------------------------------------

    fn folder_tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let id = self.id;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let (count, newest) = {
            let f = self.files();
            (f.count, f.newest.first().map(|n| n.0.clone()))
        };
        let icon = if id == "downloads" { glyph::DOWNLOAD } else { glyph::PHOTO };
        let cy = r[1] + r[3] / 2.0;
        if span == Span::One {
            ui.glyph(icon, 18.0, r[0] + r[2] / 2.0, cy - super::ls(5.0), cx.theme.text);
            ui.label_ltr(&format::count(cx.lang, count as f64), cx.size.small - 1.0, 600, r[0], r[2], cy + super::ls(11.0), Align::Center, cx.theme.muted);
            return;
        }
        ui.glyph(icon, 16.0, ui.at(r, 12.0, 16.0) + 8.0, cy, cx.theme.accent);
        let title = if id == "downloads" { l(cx.lang, "Завантаження", "Загрузки", "Downloads") } else { l(cx.lang, "Знімки екрана", "Снимки экрана", "Screenshots") };
        let w = r[2] - 44.0;
        ui.label(title, cx.size.font - 1.0, 600, ui.at(r, 36.0, w), w, cy - super::ls(7.0), Align::Start, cx.theme.text);
        let sub = newest.unwrap_or_else(|| l(cx.lang, "Порожньо", "Пусто", "Empty").to_string());
        ui.label(&sub, cx.size.small, 400, ui.at(r, 36.0, w), w, cy + super::ls(9.0), Align::Start, cx.theme.muted);
    }

    fn folder_flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let id = self.id;
        let title = if id == "downloads" { l(cx.lang, "Завантаження", "Загрузки", "Downloads") } else { l(cx.lang, "Знімки екрана", "Снимки экрана", "Screenshots") };
        ui.label(title, 14.0, 700, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let newest: Vec<(String, PathBuf)> = self.files().newest.clone();
        let mut y = r[1] + 28.0;
        for (name, path) in &newest {
            let b = [r[0], y, r[2], 30.0];
            if ui.row(b) {
                ui.act(Act::Open(path.to_string_lossy().into_owned()));
                ui.close_flyout = true;
            }
            ui.glyph(glyph::DOC, 13.0, ui.at(b, 10.0, 13.0) + 6.5, y + 15.0, cx.theme.muted);
            ui.label(name, 12.5, 500, ui.at(b, 32.0, b[2] - 38.0), b[2] - 38.0, y + 15.0, Align::Start, cx.theme.text);
            y += 31.0;
        }
        if newest.is_empty() {
            ui.label(l(cx.lang, "Тут поки нічого немає", "Здесь пока ничего нет", "Nothing here yet"), 12.5, 400, r[0], r[2], y + 10.0, Align::Start, cx.theme.muted);
            y += 24.0;
        }
        let b = [r[0], y + 4.0, r[2], 30.0];
        if ui.row(b) {
            if let Some(dir) = folder(id) {
                ui.act(Act::OpenPath(dir.to_string_lossy().into_owned()));
            }
            ui.close_flyout = true;
        }
        ui.glyph(glyph::FOLDER, 13.0, ui.at(b, 10.0, 13.0) + 6.5, b[1] + 15.0, cx.theme.accent);
        ui.label(l(cx.lang, "Відкрити папку", "Открыть папку", "Open folder"), 12.5, 600, ui.at(b, 32.0, b[2] - 38.0), b[2] - 38.0, b[1] + 15.0, Align::Start, cx.theme.accent);
        b[1] + 34.0 - r[1]
    }
}

impl DockWidget for More {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        match self.id {
            "stocks" => self.stocks(ui, r, span),
            "revenue-chart" => self.revenue_chart(ui, r, span),
            "commands" => self.commands(ui, r, span),
            "audio-output" => self.audio_output(ui, r, span),
            _ => self.folder_tile(ui, r, span),
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        match self.id {
            "stocks" => Some(300.0),
            "commands" => Some(260.0),
            "downloads" | "screenshots" => Some(300.0),
            _ => None,
        }
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        match self.id {
            "stocks" => self.stocks_flyout(ui, r),
            "commands" => self.commands_flyout(ui, r),
            "downloads" | "screenshots" => self.folder_flyout(ui, r),
            _ => 0.0,
        }
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        match self.id {
            "revenue-chart" => vec![Need::Providers],
            "audio-output" => vec![Need::Audio],
            _ => Vec::new(),
        }
    }

    fn tick(&self, _cx: &Cx, _open: bool) -> Option<f32> {
        match self.id {
            "stocks" => Some(120.0),
            "downloads" | "screenshots" => Some(20.0),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_words_and_a_program() {
        for c in &COMMANDS {
            assert!(!c.uk.is_empty() && !c.ru.is_empty() && !c.en.is_empty() && !c.exe.is_empty());
        }
    }

    #[test]
    fn a_missing_folder_reads_as_empty() {
        let (n, v) = read_folder(&PathBuf::from("/no/such/folder/nyxbar"));
        assert_eq!((n, v.len()), (0, 0));
    }
}
