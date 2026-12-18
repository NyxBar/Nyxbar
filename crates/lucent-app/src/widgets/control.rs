//! Nyxbar' own panels: the Control Center (Wi-Fi, Bluetooth, music, brightness, sound, switches, timer and power in one
//! card, each with its page), the Timer, Power (battery, power mode, screen) and the Recycle Bin.
//!
//! The pages reuse the dock's widgets (`audio::Volume`, `audio::Brightness`, `system::radio_list`), so a change made in
//! one place shows in the other. The timer is shared: started in the Control Center, it also runs on the Timer tile.

use std::time::{Duration, Instant};

use lucent_core::i18n::Lang;
use lucent_core::win32::media_smtc::MediaCommand;
use lucent_core::win32::power::{self, PowerAction, PowerMode};
use lucent_render::{Quad, Rgba};
use parking_lot::Mutex;
use serde_json::Value;

use super::audio::{Brightness, Pending, Volume, resolve, wheel_step};
use super::data::{flag, num, text};
use super::system::{Toggles, radio_list};
use super::ui::{AMBER, GREEN, RED, Ui, glyph, inside, text_w};
use super::{Act, Cx, DockWidget, Need, Span, format, span_width};
use crate::dock::{Button, Measure};
use crate::ui::paint::Align;
use crate::ui::theme::{Size, ink_on, with_alpha};

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    Some(match id {
        "control-center" => Box::new(ControlCenter::default()),
        "timer" => Box::new(Timer),
        "power" => Box::new(Power::default()),
        "trash" => Box::new(Trash::default()),
        _ => return None,
    })
}

/// A string of these panels: Ukrainian, Russian, else English.
fn l(lang: Lang, uk: &'static str, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Uk => uk,
        Lang::Ru => ru,
        _ => en,
    }
}

const GAP: f32 = 10.0;
const CARD_R: f32 = 16.0;
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
/// Ink on the white fill of a level slider.
const INK: Rgba = [0.07, 0.07, 0.075, 1.0];
/// A second click within this time runs a restart, a shutdown or the emptying of the bin.
const CONFIRM: Duration = Duration::from_secs(4);

/// The card of one control. True on a click.
fn block(ui: &mut Ui, r: [f32; 4], fill: Option<Rgba>, clickable: bool) -> bool {
    let t = ui.t();
    let hover = clickable && ui.hovered(r);
    let (base, over, edge) = (t.card, t.card_hover, with_alpha(t.text, 0.08));
    let q = Quad::new(r[0], r[1], r[2], r[3], fill.unwrap_or(if hover { over } else { base })).radius(CARD_R).border(1.0, edge);
    ui.quad(q);
    clickable && ui.clicked(r)
}

/// A square button: glyph over its label; `on` fills it with the accent.
fn square(ui: &mut Ui, r: [f32; 4], g: char, label: &str, on: bool) -> bool {
    let accent = ui.t().accent;
    let ink = if on { ink_on(accent) } else { ui.t().text };
    let hit = block(ui, r, on.then_some(accent), true);
    let (mid, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    ui.glyph(g, 17.0, mid, cy - 9.0, ink);
    ui.label(label, 10.5, 500, r[0] + 4.0, r[2] - 8.0, cy + 13.0, Align::Center, ink);
    hit
}

/// A button whose action needs a second click: the first one arms it for `CONFIRM`.
struct Armed<K>(Option<(K, Instant)>);

impl<K> Default for Armed<K> {
    fn default() -> Self {
        Armed(None)
    }
}

impl<K: PartialEq + Copy> Armed<K> {
    fn is(&mut self, k: K) -> bool {
        if self.0.is_some_and(|(_, at)| at.elapsed() > CONFIRM) {
            self.0 = None;
        }
        self.0.is_some_and(|(x, _)| x == k)
    }

    /// The click: true = it was armed, run it.
    fn press(&mut self, k: K) -> bool {
        let go = self.is(k);
        self.0 = if go { None } else { Some((k, Instant::now())) };
        go
    }
}

/// A tall level slider: the fill rises from the bottom with a flat top. The new value while dragged or wheeled.
fn level(ui: &mut Ui, n: u64, r: [f32; 4], value: Option<f32>, g: char) -> Option<f32> {
    let id = ui.id(n);
    let mut out = None;
    if let Some(value) = value {
        if ui.enabled && ui.input.press.is_some_and(|(x, y, b)| b == Button::Left && inside(r, (x, y))) {
            ui.input.active = Some(id);
        }
        if ui.input.active == Some(id) {
            out = Some(((r[1] + r[3] - ui.input.cursor.1) / r[3]).clamp(0.0, 1.0));
        }
        let wheel = ui.wheel(r);
        if wheel != 0.0 && out.is_none() {
            out = Some((value + wheel.signum() * 0.05).clamp(0.0, 1.0));
        }
        if ui.kb_stop(r) && ui.input.kb_step != 0.0 && out.is_none() {
            out = Some((value + ui.input.kb_step * 0.05).clamp(0.0, 1.0));
        }
    }
    block(ui, r, None, false);
    let v = out.or(value).unwrap_or(0.0).clamp(0.0, 1.0);
    let h = r[3] * v;
    if h > 0.5 {
        ui.clipped([r[0], r[1] + r[3] - h, r[2], h], |ui| ui.quad(Quad::new(r[0], r[1], r[2], r[3], with_alpha(WHITE, 0.95)).radius(CARD_R)));
    }
    // The glyph takes the ink of what is behind it.
    let gy = r[1] + r[3] - 20.0;
    let ink = if r[1] + r[3] - h <= gy { INK } else if value.is_none() { ui.t().faint } else { ui.t().text };
    ui.glyph(g, 18.0, r[0] + r[2] / 2.0, gy, ink);
    out.filter(|o| value.is_some_and(|v| (o - v).abs() > 1e-4))
}

// ---------------------------------------------------------------- the shared timer

const TIMER_MINUTES: [u32; 6] = [1, 5, 10, 15, 30, 60];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Countdown {
    minutes: u32,
    /// Running until then; None = paused with `left`.
    ends: Option<Instant>,
    left: Duration,
}

impl Countdown {
    fn new(minutes: u32, now: Instant) -> Countdown {
        let left = Duration::from_secs(minutes as u64 * 60);
        Countdown { minutes, ends: Some(now + left), left }
    }

    fn left(&self, now: Instant) -> Duration {
        self.ends.map_or(self.left, |e| e.saturating_duration_since(now))
    }

    fn toggle(&mut self, now: Instant) {
        self.left = self.left(now);
        self.ends = if self.ends.is_some() { None } else { Some(now + self.left) };
    }

    fn done(&self, now: Instant) -> bool {
        self.ends.is_some_and(|e| now >= e)
    }
}

// shortcut: in memory only, like the Pomodoro: a restart of Nyxbar drops a running timer.
static TIMER: Mutex<Option<Countdown>> = Mutex::new(None);

/// The running timer. Once it ran out, the first tile to look takes it away and shows the toast.
fn timer_now(ui: &mut Ui) -> Option<Countdown> {
    let now = Instant::now();
    let ended = {
        let mut t = TIMER.lock();
        if t.is_some_and(|c| c.done(now)) { t.take() } else { None }
    };
    if let Some(c) = ended {
        let lang = ui.cx.lang;
        let title = l(lang, "Час вийшов", "Время вышло", "Time is up");
        let sub = format!("{} · {} {}", l(lang, "Таймер", "Таймер", "Timer"), c.minutes, l(lang, "хв", "мин", "min"));
        ui.act(Act::Toast(crate::toast::Toast::new(format!("timer-{}", ui.cx.now.timestamp_millis()), "system", title, Some(sub))));
    }
    *TIMER.lock()
}

/// Seconds until the timer's readout changes, if it runs.
fn timer_tick() -> Option<f32> {
    let left = TIMER.lock().as_ref()?.ends?.saturating_duration_since(Instant::now());
    Some(left.as_secs_f32().fract().max(0.02) + 0.01)
}

fn timer_text(c: &Countdown) -> String {
    format::clock(c.left(Instant::now()).as_secs_f64().ceil())
}

const TIMER_H: f32 = 84.0;

/// The timer card: the six durations, or the countdown with pause and cancel.
fn timer_card(ui: &mut Ui, r: [f32; 4]) {
    let lang = ui.cx.lang;
    let (text_c, muted) = (ui.t().text, ui.t().muted);
    let running = timer_now(ui);
    block(ui, r, None, false);
    let top = r[1] + 23.0;
    ui.quad(Quad::new(ui.at(r, 12.0, 28.0), top - 14.0, 28.0, 28.0, with_alpha(AMBER, 0.22)).radius(14.0));
    ui.glyph(glyph::TIMER, 15.0, ui.at(r, 12.0, 28.0) + 14.0, top, AMBER);
    let name = l(lang, "Таймер", "Таймер", "Timer");
    let lw = r[2] - 52.0 - 12.0;
    match running {
        Some(c) => {
            let buttons = 2.0 * 30.0 + 6.0;
            let w = lw - buttons - 8.0;
            let sub = if c.ends.is_some() { l(lang, "Видно біля дока", "Виден рядом с доком", "Shown on the dock") } else { l(lang, "На паузі", "На паузе", "Paused") };
            ui.label(name, 13.0, 600, ui.at(r, 52.0, w), w, top - 7.0, Align::Start, text_c);
            ui.label(sub, 11.0, 400, ui.at(r, 52.0, w), w, top + 9.0, Align::Start, muted);
            let clock = timer_text(&c);
            ui.label_ltr(&clock, 21.0, 700, ui.at(r, 14.0, 110.0), 110.0, r[1] + 60.0, if ui.rtl() { Align::End } else { Align::Start }, AMBER);
            let total = c.minutes as f32 * 60.0;
            let bar = r[2] - 14.0 - 110.0 - 14.0;
            ui.progress([ui.at(r, 124.0, bar), r[1] + 58.0, bar, 4.0], c.left(Instant::now()).as_secs_f32() / total.max(1.0), AMBER);
            let fill = ui.t().card_hover;
            let pause = [ui.at(r, r[2] - 12.0 - buttons, 30.0), top - 15.0, 30.0, 30.0];
            if ui.icon_button(pause, if c.ends.is_some() { glyph::PAUSE } else { glyph::PLAY }, 12.0, text_c, Some(fill)) {
                if let Some(t) = TIMER.lock().as_mut() {
                    t.toggle(Instant::now());
                }
                ui.moving = true;
            }
            let stop = [ui.at(r, r[2] - 12.0 - 30.0, 30.0), top - 15.0, 30.0, 30.0];
            if ui.icon_button(stop, glyph::CLOSE, 11.0, text_c, Some(fill)) {
                *TIMER.lock() = None;
                ui.moving = true;
            }
        }
        None => {
            ui.label(name, 13.0, 600, ui.at(r, 52.0, lw), lw, top - 7.0, Align::Start, text_c);
            ui.label(l(lang, "Обери час у хвилинах", "Выбери время в минутах", "Pick a time in minutes"), 11.0, 400, ui.at(r, 52.0, lw), lw, top + 9.0, Align::Start, muted);
            let inner = [r[0] + 12.0, r[1] + 46.0, r[2] - 24.0, 28.0];
            let w = (inner[2] - 5.0 * 6.0) / 6.0;
            for (i, m) in TIMER_MINUTES.into_iter().enumerate() {
                let b = [ui.at(inner, i as f32 * (w + 6.0), w), inner[1], w, inner[3]];
                let c = if ui.hovered(b) { ui.t().accent } else { ui.t().track };
                let ink = if ui.hovered(b) { ink_on(c) } else { text_c };
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], c).radius(9.0));
                ui.label_ltr(&m.to_string(), 12.0, 600, b[0], b[2], b[1] + b[3] / 2.0, Align::Center, ink);
                if ui.clicked(b) {
                    *TIMER.lock() = Some(Countdown::new(m, Instant::now()));
                    ui.moving = true;
                }
            }
        }
    }
}

struct Timer;

impl DockWidget for Timer {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        let running = timer_now(ui);
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let cy = r[1] + r[3] / 2.0;
        ui.glyph(glyph::TIMER, 16.0, ui.at(r, 10.0, 16.0) + 8.0, cy, AMBER);
        let two = span != Span::One;
        let w = r[2] - 34.0 - if two && running.is_some() { 64.0 } else { 8.0 };
        let x = ui.at(r, 34.0, w);
        let Some(c) = running else {
            ui.label(l(cx.lang, "Таймер", "Таймер", "Timer"), cx.size.font, 600, x, w, cy, Align::Start, cx.theme.text);
            return;
        };
        let color = if c.ends.is_some() { AMBER } else { cx.theme.muted };
        ui.label_ltr(&timer_text(&c), cx.size.font + 2.0, 700, x, w, cy, if cx.rtl { Align::End } else { Align::Start }, color);
        if two {
            if ui.icon_button([ui.at(r, r[2] - 62.0, 26.0), cy - 13.0, 26.0, 26.0], if c.ends.is_some() { glyph::PAUSE } else { glyph::PLAY }, 12.0, cx.theme.text, None) {
                if let Some(t) = TIMER.lock().as_mut() {
                    t.toggle(Instant::now());
                }
                ui.toggle_flyout = false;
            }
            if ui.icon_button([ui.at(r, r[2] - 34.0, 26.0), cy - 13.0, 26.0, 26.0], glyph::CLOSE, 11.0, cx.theme.text, None) {
                *TIMER.lock() = None;
                ui.toggle_flyout = false;
            }
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(320.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        timer_card(ui, [r[0], r[1], r[2], TIMER_H]);
        TIMER_H
    }

    fn tick(&self, _cx: &Cx, _open: bool) -> Option<f32> {
        timer_tick()
    }
}

// ---------------------------------------------------------------- Control Center

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Page {
    #[default]
    Home,
    Wifi,
    Bluetooth,
    Sound,
    Display,
}

#[derive(Default)]
struct ControlCenter {
    page: Page,
    /// When the page changed: its content fades in.
    turned: Option<Instant>,
    radios: Toggles,
    volume: Option<Pending>,
    light: Option<Pending>,
    last_wheel: Option<Instant>,
    dnd: Option<bool>,
    sound: Volume,
    display: Brightness,
    armed: Armed<PowerAction>,
}

impl ControlCenter {
    fn go(&mut self, ui: &mut Ui, page: Page) {
        self.page = page;
        self.turned = Some(Instant::now());
        ui.input.scroll.clear();
        ui.moving = true;
    }

    /// The level shown and whether the sound is off; None = no output device.
    fn sound_now(&mut self, cx: &Cx) -> Option<(f64, bool)> {
        let s = cx.data.get("audio:state");
        flag(s, "available").then(|| (resolve(&mut self.volume, num(s, "volume"), 1.5).unwrap_or(0.0), flag(s, "muted")))
    }

    fn set_volume(&mut self, ui: &mut Ui, v: f64) {
        self.volume = Some(Pending { value: v, at: Instant::now() });
        ui.act(Act::Volume(v as u32));
    }

    /// Wi-Fi / Bluetooth: the icon switches it, the rest opens its list.
    fn radio(&mut self, ui: &mut Ui, r: [f32; 4], i: usize) {
        let cx = ui.cx;
        let on = self.radios.state(cx, i);
        let ethernet = i == 0 && cx.data.sample().is_some_and(|s| text(s, "networkType") == "ethernet");
        let hit = block(ui, r, None, true);
        let cy = r[1] + r[3] / 2.0;
        let dot = [ui.at(r, 10.0, 32.0), cy - 16.0, 32.0, 32.0];
        let lit = on == Some(true) || ethernet;
        let accent = cx.theme.accent;
        let g = if ethernet { glyph::ETHERNET } else if i == 0 { glyph::WIFI } else { glyph::BLUETOOTH };
        let switch = ui.icon_button(dot, g, 15.0, if lit { ink_on(accent) } else { cx.theme.text }, Some(if lit { accent } else { cx.theme.track }));
        let current = cx.data.get(if i == 0 { "wifi" } else { "bluetooth" }).as_array().and_then(|a| a.iter().find(|n| flag(n, "connected")));
        let title = if ethernet { "Ethernet" } else if i == 0 { "Wi-Fi" } else { "Bluetooth" };
        let off = l(cx.lang, "Вимкнено", "Выключено", "Off");
        let sub: String = match (on, current) {
            _ if ethernet => l(cx.lang, "Підключено", "Подключено", "Connected").into(),
            (Some(false), _) => off.into(),
            (None, _) => l(cx.lang, "Немає адаптера", "Нет адаптера", "No adapter").into(),
            (_, Some(n)) if i == 0 => format!("{} · {}%", text(n, "ssid"), num(n, "signal").unwrap_or(0.0).round()),
            (_, Some(n)) => text(n, "name").into(),
            _ => l(cx.lang, "Увімкнено", "Включено", "On").into(),
        };
        let w = r[2] - 52.0 - 10.0;
        let x = ui.at(r, 52.0, w);
        ui.label(title, 13.0, 600, x, w, cy - 7.0, Align::Start, cx.theme.text);
        ui.label(&sub, 11.0, 400, x, w, cy + 9.0, Align::Start, cx.theme.muted);
        if switch && on.is_some() {
            self.radios.flip(ui, i);
        } else if hit && !switch && on.is_some() {
            self.go(ui, if i == 0 { Page::Wifi } else { Page::Bluetooth });
        }
    }

    fn music(&mut self, ui: &mut Ui, r: [f32; 4]) {
        let cx = ui.cx;
        block(ui, r, None, false);
        let m = cx.data.get("media:state");
        let known = flag(m, "available") && !text(m, "title").is_empty();
        let art = [ui.at(r, 10.0, 42.0), r[1] + 10.0, 42.0, 42.0];
        let thumb = text(m, "thumbnail");
        ui.quad(Quad::new(art[0], art[1], art[2], art[3], cx.theme.card_hover).radius(10.0));
        if !known || thumb.is_empty() || !ui.picture(&crate::island::cover_key(thumb), thumb, art, true, 10.0) {
            ui.glyph(glyph::MUSIC, 17.0, art[0] + 21.0, art[1] + 21.0, cx.theme.muted);
        }
        let w = r[2] - 62.0 - 10.0;
        let x = ui.at(r, 62.0, w);
        let title = if known { text(m, "title") } else { cx.t("media.notPlaying") };
        ui.label(title, 13.0, 600, x, w, art[1] + 13.0, Align::Start, cx.theme.text);
        if known {
            ui.label(text(m, "artist"), 11.0, 400, x, w, art[1] + 30.0, Align::Start, cx.theme.muted);
        }
        let (mid, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] - 26.0);
        let ink = |can: bool| if known && can { cx.theme.text } else { cx.theme.faint };
        let playing = text(m, "status") == "Playing";
        // Transport never mirrors.
        let keys = [(-44.0, glyph::PREV, 14.0, flag(m, "canPrevious"), MediaCommand::Previous), (0.0, if playing { glyph::PAUSE } else { glyph::PLAY }, 18.0, true, MediaCommand::TogglePlayPause), (44.0, glyph::NEXT, 14.0, flag(m, "canNext"), MediaCommand::Next)];
        for (dx, g, size, can, cmd) in keys {
            if ui.icon_button([mid + dx - 16.0, cy - 16.0, 32.0, 32.0], g, size, ink(can), None) && known && can {
                ui.act(Act::Media(cmd));
            }
        }
    }

    fn home(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let lang = cx.lang;
        let mut y = r[1];
        // Wi-Fi and Bluetooth beside the music.
        let half = (r[2] - GAP) / 2.0;
        let cell = 52.0;
        self.radio(ui, [ui.at(r, 0.0, half), y, half, cell], 0);
        self.radio(ui, [ui.at(r, 0.0, half), y + cell + GAP, half, cell], 1);
        self.music(ui, [ui.at(r, half + GAP, half), y, half, 2.0 * cell + GAP]);
        y += 2.0 * cell + 2.0 * GAP;

        // Brightness and sound, then four buttons.
        let (h, lw) = (2.0 * 60.0 + GAP, 62.0);
        let first = cx.data.get("brightness").as_array().and_then(|a| a.first()).and_then(|d| num(d, "percent"));
        let light = first.and_then(|p| resolve(&mut self.light, Some(p), 2.0));
        if let Some(v) = level(ui, 901, [ui.at(r, 0.0, lw), y, lw, h], light.map(|v| v as f32 / 100.0), glyph::SUN) {
            let v = (v * 100.0).round() as f64;
            self.light = Some(Pending { value: v, at: Instant::now() });
            ui.act(Act::BrightnessAll(v as i32, false));
        }
        let sound = self.sound_now(cx);
        let muted = sound.is_some_and(|(_, m)| m);
        let shown = sound.map(|(v, m)| if m && self.volume.is_none() { 0.0 } else { v as f32 / 100.0 });
        if let Some(v) = level(ui, 902, [ui.at(r, lw + GAP, lw), y, lw, h], shown, if muted { glyph::MUTE } else { glyph::VOLUME[2] }) {
            self.set_volume(ui, (v * 100.0).round() as f64);
        }
        let left = 2.0 * (lw + GAP);
        let bw = (r[2] - left - GAP) / 2.0;
        let at = |ui: &Ui, col: f32, row: f32| [ui.at(r, left + col * (bw + GAP), bw), y + row * (60.0 + GAP), bw, 60.0];
        let b = at(ui, 0.0, 0.0);
        if square(ui, b, '\u{E722}', l(lang, "Знімок", "Снимок", "Capture"), false) {
            ui.act(Act::Open("ms-screenclip:".into()));
            ui.close_flyout = true;
        }
        let b = at(ui, 1.0, 0.0);
        if square(ui, b, glyph::MUTE, l(lang, "Без звуку", "Без звука", "Mute"), muted) && sound.is_some() {
            self.volume = None;
            ui.act(Act::Mute(!muted));
        }
        let b = at(ui, 0.0, 1.0);
        if square(ui, b, glyph::LIST, l(lang, "Звук", "Звук", "Sound"), false) {
            self.go(ui, Page::Sound);
        }
        let b = at(ui, 1.0, 1.0);
        if square(ui, b, glyph::GPU, l(lang, "Екран", "Экран", "Display"), false) {
            self.go(ui, Page::Display);
        }
        y += h + GAP;

        // Switches.
        let w = (r[2] - 3.0 * GAP) / 4.0;
        let dnd = self.dnd.unwrap_or(cx.settings.do_not_disturb);
        let (mic, dark) = (self.radios.extra(cx, 0), self.radios.extra(cx, 2));
        let awake = power::keep_awake();
        let items = [
            (glyph::MOON, l(lang, "Тиша", "Тишина", "Focus"), dnd),
            ('\u{E793}', l(lang, "Темна тема", "Тёмная тема", "Dark"), dark == Some(true)),
            (glyph::MIC, l(lang, "Мікрофон", "Микрофон", "Mic"), mic == Some(true)),
            ('\u{E7B3}', l(lang, "Не гасити", "Не гасить", "Stay on"), awake),
        ];
        for (i, (g, label, on)) in items.into_iter().enumerate() {
            let b = [ui.at(r, i as f32 * (w + GAP), w), y, w, 56.0];
            if !square(ui, b, g, label, on) {
                continue;
            }
            match i {
                0 => {
                    self.dnd = Some(!dnd);
                    ui.act(Act::Dnd(!dnd));
                }
                1 => self.radios.press_extra(ui, 2),
                2 if mic.is_some() => self.radios.press_extra(ui, 0),
                2 => {}
                _ => {
                    ui.act(Act::KeepAwake(!awake));
                    ui.wake_in(0.15);
                }
            }
        }
        y += 56.0 + GAP;

        timer_card(ui, [r[0], y, r[2], TIMER_H]);
        y += TIMER_H + GAP;

        // Power: lock and sleep at once, restart and shut down on a second click.
        let items = [
            (PowerAction::Lock, glyph::LOCK, l(lang, "Блокувати", "Блокировка", "Lock")),
            (PowerAction::Sleep, glyph::MOON, l(lang, "Сон", "Сон", "Sleep")),
            (PowerAction::Restart, glyph::REFRESH, l(lang, "Перезапуск", "Перезапуск", "Restart")),
            (PowerAction::Shutdown, glyph::POWER, l(lang, "Вимкнути", "Выключить", "Shut down")),
        ];
        for (i, (a, g, label)) in items.into_iter().enumerate() {
            let b = [ui.at(r, i as f32 * (w + GAP), w), y, w, 56.0];
            let armed = self.armed.is(a);
            let hit = block(ui, b, armed.then_some(RED), true);
            let ink = if armed { WHITE } else { cx.theme.text };
            ui.glyph(g, 16.0, b[0] + w / 2.0, y + 20.0, ink);
            ui.label(if armed { l(lang, "Точно?", "Точно?", "Sure?") } else { label }, 10.5, 500, b[0] + 3.0, w - 6.0, y + 41.0, Align::Center, ink);
            if armed {
                ui.wake_in(CONFIRM.as_secs_f32());
            }
            if hit && (matches!(a, PowerAction::Lock | PowerAction::Sleep) || self.armed.press(a)) {
                ui.act(Act::Power(a));
                ui.close_flyout = true;
            } else if hit {
                ui.moving = true;
            }
        }
        y += 56.0 + 8.0;

        // Last line: the battery of a laptop, and the settings.
        let cy = y + 11.0;
        let last = cx.data.sample();
        if let Some(p) = last.filter(|s| flag(s, "hasBattery")).and_then(|s| num(s, "batteryPercent")) {
            let charging = last.is_some_and(|s| flag(s, "charging"));
            ui.glyph(if charging { glyph::CHARGING } else { glyph::BATTERY }, 15.0, ui.at(r, 4.0, 16.0) + 8.0, cy, battery_color(p, charging));
            ui.label_ltr(&format!("{}%", p.round()), 11.5, 600, ui.at(r, 26.0, 60.0), 60.0, cy, if cx.rtl { Align::End } else { Align::Start }, cx.theme.muted);
        }
        if ui.icon_button([ui.at(r, r[2] - 26.0, 26.0), cy - 13.0, 26.0, 26.0], glyph::SETTINGS, 15.0, cx.theme.muted, None) {
            ui.act(Act::LucentSettings);
            ui.close_flyout = true;
        }
        y + 22.0 - r[1]
    }

    /// « ‹ Title » with the radio's switch at the end. The y under it.
    fn header(&mut self, ui: &mut Ui, r: [f32; 4], title: &str, radio: Option<usize>) -> f32 {
        let cx = ui.cx;
        let cy = r[1] + 14.0;
        let row = [r[0], r[1], r[2] - if radio.is_some() { 44.0 } else { 0.0 }, 28.0];
        let row = if cx.rtl { [r[0] + r[2] - row[2], row[1], row[2], row[3]] } else { row };
        let back = ui.row(row);
        ui.glyph(if cx.rtl { glyph::CHEVRON_RIGHT } else { glyph::CHEVRON_LEFT }, 12.0, ui.at(r, 6.0, 12.0) + 6.0, cy, cx.theme.text);
        ui.label(title, 14.0, 600, ui.at(r, 26.0, r[2] - 80.0), r[2] - 80.0, cy, Align::Start, cx.theme.text);
        if let Some(i) = radio {
            if let Some(on) = self.radios.state(cx, i) {
                if ui.toggle(ui.at(r, r[2] - 34.0, 34.0), cy, on) {
                    self.radios.flip(ui, i);
                }
            }
        }
        if back {
            self.go(ui, Page::Home);
        }
        r[1] + 38.0
    }
}

impl DockWidget for ControlCenter {
    fn width(&mut self, cx: &Cx, m: &mut dyn Measure, span: Span, size: &Size) -> f32 {
        match span {
            // The small tile grows by the countdown while a timer runs (digits as wide as zeros: it does not jitter).
            Span::One => {
                let clock = TIMER.lock().map(|c| timer_text(&c).chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>());
                10.0 + 17.0 + 10.0 + 17.0 + 10.0 + clock.map_or(0.0, |t| text_w(m, &t, size.font, 600) + 10.0)
            }
            _ => (10.0 + 17.0 + 10.0 + 17.0 + 8.0 + text_w(m, "100%", size.font, 600) + 12.0).min(span_width(size, span)).max(if cx.rtl { 100.0 } else { 0.0 }),
        }
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        // The timer ends on time even while only this tile is on the bar.
        let running = timer_now(ui);
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let sound = self.sound_now(cx);
        let lines = ui.wheel(r);
        if let (true, Some((v, _))) = (lines != 0.0, sound) {
            let step = wheel_step(lines, &mut self.last_wheel, cx.settings.volume_step) as f64;
            self.set_volume(ui, (v + step).clamp(0.0, 100.0));
        }
        let ethernet = cx.data.sample().is_some_and(|s| text(s, "networkType") == "ethernet");
        let online = ethernet || self.radios.state(cx, 0) == Some(true);
        let cy = r[1] + r[3] / 2.0;
        ui.glyph(if ethernet { glyph::ETHERNET } else { glyph::WIFI }, 17.0, ui.at(r, 10.0, 17.0) + 8.5, cy, if online { cx.theme.text } else { cx.theme.faint });
        let quiet = sound.is_none_or(|(v, m)| m || v <= 0.0);
        ui.glyph(if quiet { glyph::MUTE } else { glyph::VOLUME[2] }, 17.0, ui.at(r, 37.0, 17.0) + 8.5, cy, if quiet { RED } else { cx.theme.text });
        if span == Span::One && running.is_none() {
            return;
        }
        let w = r[2] - 62.0 - 8.0;
        let side = if cx.rtl { Align::End } else { Align::Start };
        match running {
            Some(c) => ui.label_ltr(&timer_text(&c), cx.size.font, 600, ui.at(r, 62.0, w), w, cy, side, AMBER),
            None => ui.label_ltr(&format!("{}%", sound.map_or(0.0, |(v, m)| if m { 0.0 } else { v }).round()), cx.size.font, 600, ui.at(r, 62.0, w), w, cy, side, cx.theme.text),
        };
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(364.0)
    }

    fn opened(&mut self, _acts: &mut Vec<Act>) {
        self.page = Page::Home;
        self.turned = None;
        self.armed = Armed(None);
        self.dnd = None;
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let lang = ui.cx.lang;
        if let Some(at) = self.turned {
            let t = at.elapsed().as_secs_f32() / 0.16;
            if t < 1.0 && !crate::motion::reduced() {
                ui.alpha *= t.max(0.05);
                ui.moving = true;
            } else {
                self.turned = None;
            }
        }
        match self.page {
            Page::Home => self.home(ui, r),
            Page::Wifi | Page::Bluetooth => {
                let i = usize::from(self.page == Page::Bluetooth);
                let y = self.header(ui, r, if i == 0 { "Wi-Fi" } else { "Bluetooth" }, Some(i));
                let on = self.radios.state(ui.cx, i);
                radio_list(ui, r, y, i, on) - r[1]
            }
            Page::Sound => {
                let y = self.header(ui, r, l(lang, "Звук", "Звук", "Sound"), None);
                y - r[1] + self.sound.flyout(ui, [r[0], y, r[2], r[3] - (y - r[1])])
            }
            Page::Display => {
                let mut y = self.header(ui, r, l(lang, "Екран", "Экран", "Display"), None);
                y += self.display.flyout(ui, [r[0], y, r[2], r[3] - (y - r[1])]) + GAP;
                let w = (r[2] - GAP) / 2.0;
                let links = [(glyph::SUNRISE, l(lang, "Нічне світло", "Ночной свет", "Night light"), "ms-settings:nightlight"), (glyph::GPU, l(lang, "HDR і роздільність", "HDR и разрешение", "HDR and resolution"), "ms-settings:display")];
                for (i, (g, label, target)) in links.into_iter().enumerate() {
                    if square(ui, [ui.at(r, i as f32 * (w + GAP), w), y, w, 58.0], g, label, false) {
                        ui.act(Act::Open(target.into()));
                        ui.close_flyout = true;
                    }
                }
                y + 58.0 - r[1]
            }
        }
    }

    fn needs(&self, open: bool) -> Vec<Need> {
        let mut v = vec![Need::Telemetry, Need::Audio];
        if open {
            v.extend([Need::Media, Need::Brightness, Need::Mic, Need::Wifi, Need::Bluetooth]);
            if self.page == Page::Sound {
                v.push(Need::Mixer);
            }
        }
        v
    }

    fn tick(&self, _cx: &Cx, _open: bool) -> Option<f32> {
        timer_tick()
    }
}

// ---------------------------------------------------------------- Power

fn battery_color(percent: f64, charging: bool) -> Rgba {
    match percent {
        _ if charging => GREEN,
        p if p <= 15.0 => RED,
        p if p <= 30.0 => AMBER,
        _ => GREEN,
    }
}

#[derive(Default)]
struct Power {
    /// The mode in force, re-read at most once a second.
    read: Option<(Option<PowerMode>, Instant)>,
    picked: Option<(PowerMode, Instant)>,
    switches: Toggles,
}

impl Power {
    fn mode(&mut self) -> Option<PowerMode> {
        if self.read.is_none_or(|(_, at)| at.elapsed().as_secs() >= 1) {
            self.read = Some((power::mode(), Instant::now()));
        }
        let real = self.read.and_then(|(m, _)| m);
        match self.picked {
            Some((m, at)) if real != Some(m) && at.elapsed().as_secs() < 3 => Some(m),
            _ => {
                self.picked = None;
                real
            }
        }
    }

    fn name(lang: Lang, m: PowerMode) -> &'static str {
        match m {
            PowerMode::Efficiency => l(lang, "Економія", "Экономия", "Efficiency"),
            PowerMode::Balanced => l(lang, "Баланс", "Баланс", "Balanced"),
            PowerMode::Performance => l(lang, "Швидкість", "Скорость", "Performance"),
        }
    }

    fn glyph(m: PowerMode) -> char {
        match m {
            PowerMode::Efficiency => '\u{E8BE}',
            PowerMode::Balanced => '\u{EC4A}',
            PowerMode::Performance => glyph::FIRE,
        }
    }
}

/// Charge and whether it is plugged in; None on a desktop PC.
fn battery(cx: &Cx) -> Option<(f64, bool)> {
    let s = cx.data.sample().filter(|s| flag(s, "hasBattery"))?;
    Some((num(s, "batteryPercent")?, flag(s, "charging")))
}

/// A wide row: round icon, title, sub line and a switch. True when it was flipped.
fn switch_row(ui: &mut Ui, r: [f32; 4], g: char, title: &str, sub: &str, on: bool) -> bool {
    let (text_c, muted, accent, track) = (ui.t().text, ui.t().muted, ui.t().accent, ui.t().track);
    block(ui, r, None, false);
    let cy = r[1] + r[3] / 2.0;
    let x = ui.at(r, 10.0, 32.0);
    ui.quad(Quad::new(x, cy - 16.0, 32.0, 32.0, if on { accent } else { track }).radius(16.0));
    ui.glyph(g, 15.0, x + 16.0, cy, if on { ink_on(accent) } else { text_c });
    let w = r[2] - 52.0 - 56.0;
    ui.label(title, 13.0, 600, ui.at(r, 52.0, w), w, cy - 7.0, Align::Start, text_c);
    ui.label(sub, 11.0, 400, ui.at(r, 52.0, w), w, cy + 9.0, Align::Start, muted);
    ui.toggle(ui.at(r, r[2] - 46.0, 34.0), cy, on)
}

impl DockWidget for Power {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let cy = r[1] + r[3] / 2.0;
        let d = (r[3] - 10.0).clamp(18.0, 32.0);
        let c = (ui.at(r, 8.0, d) + d / 2.0, cy);
        let mode = self.mode();
        let label = match battery(cx) {
            // A laptop: the charge in a ring, the mode as a word.
            Some((p, charging)) => {
                super::brand::ring(ui, c, d, 3.0, p as f32, battery_color(p, charging));
                let number = format!("{}", p.round());
                ui.label_ltr(&number, d * 0.36, 700, c.0 - d / 2.0, d, cy, Align::Center, cx.theme.text);
                if charging { l(cx.lang, "Заряджається", "Заряжается", "Charging") } else { mode.map_or("", |m| Power::name(cx.lang, m)) }
            }
            None => {
                ui.glyph(mode.map_or(glyph::BOLT, Power::glyph), 17.0, c.0, cy, cx.theme.text);
                mode.map_or(l(cx.lang, "Живлення", "Питание", "Power"), |m| Power::name(cx.lang, m))
            }
        };
        let x = 8.0 + d + 8.0;
        let w = r[2] - x - 8.0;
        let font = if span == Span::One { cx.size.small } else { cx.size.font };
        ui.label(label, font, 600, ui.at(r, x, w), w, cy, Align::Start, cx.theme.text);
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(332.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let lang = cx.lang;
        let (text_c, muted) = (cx.theme.text, cx.theme.muted);
        let mut y = r[1];
        let charge = battery(cx);
        // Head: the charge on a laptop, the PC's load on a desktop.
        block(ui, [r[0], y, r[2], 76.0], None, false);
        let c = (ui.at(r, 14.0, 48.0) + 24.0, y + 38.0);
        let (big, sub) = match charge {
            Some((p, charging)) => {
                super::brand::ring(ui, c, 48.0, 5.0, p as f32, battery_color(p, charging));
                ui.glyph(if charging { glyph::CHARGING } else { glyph::BATTERY }, 18.0, c.0, c.1, text_c);
                (format!("{}%", p.round()), if charging { l(lang, "Від мережі", "От сети", "Plugged in") } else { l(lang, "Від батареї", "От батареи", "On battery") })
            }
            None => {
                let cpu = cx.data.sample().and_then(|s| num(s, "cpuPercent")).unwrap_or(0.0);
                super::brand::ring(ui, c, 48.0, 5.0, cpu as f32, cx.theme.accent);
                ui.glyph(glyph::CPU, 18.0, c.0, c.1, text_c);
                (format!("{}%", cpu.round()), l(lang, "Навантаження процесора", "Нагрузка процессора", "Processor load"))
            }
        };
        let w = r[2] - 76.0 - 14.0;
        ui.label_ltr(&big, 22.0, 700, ui.at(r, 76.0, w), w, y + 29.0, if cx.rtl { Align::End } else { Align::Start }, text_c);
        ui.label(sub, 11.5, 400, ui.at(r, 76.0, w), w, y + 52.0, Align::Start, muted);
        y += 76.0 + GAP;

        // Windows' power mode.
        let mode = self.mode();
        let bw = (r[2] - 2.0 * GAP) / 3.0;
        if mode.is_some() {
            for (i, m) in PowerMode::ALL.into_iter().enumerate() {
                let b = [ui.at(r, i as f32 * (bw + GAP), bw), y, bw, 60.0];
                if square(ui, b, Power::glyph(m), Power::name(lang, m), mode == Some(m)) && mode != Some(m) {
                    self.picked = Some((m, Instant::now()));
                    self.read = None;
                    ui.act(Act::PowerMode(m));
                }
            }
            ui.wake_in(1.0);
            y += 60.0 + GAP;
        }

        // The graphics card, as the system monitor names it.
        let details = cx.data.get("details");
        let gpu = text(details, "gpuName");
        if !gpu.is_empty() {
            block(ui, [r[0], y, r[2], 52.0], None, false);
            let gx = ui.at(r, 10.0, 32.0);
            ui.quad(Quad::new(gx, y + 10.0, 32.0, 32.0, cx.theme.track).radius(16.0));
            ui.glyph(glyph::GPU, 15.0, gx + 16.0, y + 26.0, text_c);
            let load = cx.data.sample().and_then(|s| num(s, "gpuPercent"));
            let w = r[2] - 52.0 - 60.0;
            ui.label(gpu, 13.0, 600, ui.at(r, 52.0, w), w, y + 19.0, Align::Start, text_c);
            ui.label(l(lang, "Відеокарта", "Видеокарта", "Graphics"), 11.0, 400, ui.at(r, 52.0, w), w, y + 35.0, Align::Start, muted);
            if let Some(p) = load {
                ui.label_ltr(&format!("{}%", p.round()), 12.0, 600, ui.at(r, r[2] - 58.0, 46.0), 46.0, y + 26.0, if cx.rtl { Align::Start } else { Align::End }, muted);
            }
            y += 52.0 + GAP;
        }

        if charge.is_some() {
            let on = self.switches.extra(cx, 1) == Some(true);
            let sub = l(lang, "Діє під час роботи від батареї", "Действует при работе от батареи", "Applies while on battery");
            if switch_row(ui, [r[0], y, r[2], 52.0], '\u{E8BE}', l(lang, "Енергозбереження", "Энергосбережение", "Energy saver"), sub, on) {
                self.switches.press_extra(ui, 1);
            }
            y += 52.0 + GAP;
        }
        let awake = power::keep_awake();
        let sub = l(lang, "Поки Nyxbar запущена", "Пока Nyxbar запущена", "While Nyxbar is running");
        if switch_row(ui, [r[0], y, r[2], 52.0], '\u{E7B3}', l(lang, "Не вимикати екран", "Не выключать экран", "Keep the screen on"), sub, awake) {
            ui.act(Act::KeepAwake(!awake));
            ui.wake_in(0.15);
        }
        y += 52.0 + 6.0;

        if ui.row([r[0], y, r[2], 30.0]) {
            ui.act(Act::Open("ms-settings:powersleep".into()));
            ui.close_flyout = true;
        }
        ui.label(cx.t("battery.settings"), 12.0, 600, r[0] + 8.0, r[2] - 16.0, y + 15.0, Align::Start, cx.theme.accent);
        y + 30.0 - r[1]
    }

    fn needs(&self, open: bool) -> Vec<Need> {
        if open { vec![Need::Telemetry, Need::Details] } else { vec![Need::Telemetry] }
    }
}

// ---------------------------------------------------------------- Recycle Bin

#[derive(Default)]
struct Trash {
    armed: Armed<()>,
}

/// « 3 об'єкти » with the Ukrainian / Russian plural.
fn objects(lang: Lang, n: i64) -> String {
    let form = match (n % 10, n % 100) {
        (_, 11..=14) => 2,
        (1, _) => 0,
        (2..=4, _) => 1,
        _ => 2,
    };
    match lang {
        Lang::Uk => format!("{n} {}", ["об'єкт", "об'єкти", "об'єктів"][form]),
        Lang::Ru => format!("{n} {}", ["объект", "объекта", "объектов"][form]),
        _ => format!("{n} {}", if n == 1 { "item" } else { "items" }),
    }
}

fn size_text(lang: Lang, bytes: f64) -> String {
    const K: f64 = 1024.0;
    let (v, uk, en) = match bytes {
        b if b >= K * K * K => (b / (K * K * K), "ГБ", "GB"),
        b if b >= K * K => (b / (K * K), "МБ", "MB"),
        b => (b / K, "КБ", "KB"),
    };
    let unit = if matches!(lang, Lang::Uk | Lang::Ru) { uk } else { en };
    if v >= 10.0 || unit == uk && uk == "КБ" { format!("{v:.0} {unit}") } else { format!("{v:.1} {unit}") }
}

impl Trash {
    fn read(v: &Value) -> Option<(i64, f64)> {
        Some((num(v, "items")? as i64, num(v, "bytes")?))
    }
}

impl DockWidget for Trash {
    fn width(&mut self, _cx: &Cx, _m: &mut dyn Measure, span: Span, size: &Size) -> f32 {
        if span == Span::One { super::tile_height(size).max(30.0) } else { span_width(size, span) }
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let bin = Trash::read(cx.data.get("bin"));
        let full = bin.is_some_and(|(n, _)| n > 0);
        let cy = r[1] + r[3] / 2.0;
        let gx = if span == Span::One { r[0] + r[2] / 2.0 } else { ui.at(r, 10.0, 18.0) + 9.0 };
        ui.glyph(glyph::DELETE, 18.0, gx, cy, if full { cx.theme.text } else { cx.theme.muted });
        if full {
            ui.quad(Quad::new(gx + 6.0, cy - 11.0, 6.0, 6.0, cx.theme.accent).radius(3.0));
        }
        if span != Span::One {
            let sub = bin.map_or_else(|| "–".to_string(), |(n, b)| if n == 0 { l(cx.lang, "Порожній", "Пустая", "Empty").into() } else { size_text(cx.lang, b) });
            super::utility::two_lines(ui, r, 36.0, r[2] - 46.0, l(cx.lang, "Кошик", "Корзина", "Recycle Bin"), &sub);
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(290.0)
    }

    fn opened(&mut self, acts: &mut Vec<Act>) {
        self.armed = Armed(None);
        acts.push(Act::Poke(Need::Bin));
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let lang = cx.lang;
        let bin = Trash::read(cx.data.get("bin"));
        let full = bin.is_some_and(|(n, _)| n > 0);
        ui.label(l(lang, "Кошик", "Корзина", "Recycle Bin"), 14.0, 600, r[0], r[2], r[1] + 10.0, Align::Start, cx.theme.text);
        let sub = match bin {
            Some((0, _)) => l(lang, "Порожній", "Пустая", "Empty").to_string(),
            Some((n, b)) => format!("{} · {}", objects(lang, n), size_text(lang, b)),
            None => cx.t("common.loading").to_string(),
        };
        ui.label(&sub, 12.0, 400, r[0], r[2], r[1] + 30.0, Align::Start, cx.theme.muted);
        let y = r[1] + 48.0;
        let w = (r[2] - GAP) / 2.0;
        if square(ui, [ui.at(r, 0.0, w), y, w, 58.0], glyph::OPEN, l(lang, "Відкрити", "Открыть", "Open"), false) {
            ui.act(Act::OpenTarget("recycle-bin".into()));
            ui.close_flyout = true;
        }
        let b = [ui.at(r, w + GAP, w), y, w, 58.0];
        let armed = full && self.armed.is(());
        let hit = block(ui, b, armed.then_some(RED), full);
        let ink = if armed { WHITE } else if full { cx.theme.text } else { cx.theme.faint };
        ui.glyph(glyph::DELETE, 17.0, b[0] + w / 2.0, y + 20.0, ink);
        let label = if armed { l(lang, "Видалити назавжди?", "Удалить навсегда?", "Delete for good?") } else { l(lang, "Очистити", "Очистить", "Empty") };
        ui.label(label, 10.5, 500, b[0] + 4.0, w - 8.0, y + 42.0, Align::Center, ink);
        if armed {
            ui.wake_in(CONFIRM.as_secs_f32());
        }
        if hit {
            if self.armed.press(()) {
                ui.act(Act::EmptyBin);
            }
            ui.moving = true;
        }
        48.0 + 58.0
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        vec![Need::Bin]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timer_pauses_keeps_its_time_and_ends() {
        let t0 = Instant::now();
        let mut c = Countdown::new(5, t0);
        let t1 = t0 + Duration::from_secs(4);
        assert_eq!(c.left(t1), Duration::from_secs(296));
        c.toggle(t1);
        assert!(c.ends.is_none() && c.left(t1 + Duration::from_secs(60)) == Duration::from_secs(296));
        let t2 = t1 + Duration::from_secs(60);
        c.toggle(t2);
        assert!(!c.done(t2 + Duration::from_secs(295)) && c.done(t2 + Duration::from_secs(296)));
    }

    #[test]
    fn a_dangerous_button_needs_two_clicks_on_the_same_button() {
        let mut a = Armed::<PowerAction>::default();
        assert!(!a.press(PowerAction::Restart));
        assert!(!a.press(PowerAction::Shutdown), "another button: armed anew");
        assert!(a.press(PowerAction::Shutdown));
        assert!(!a.is(PowerAction::Shutdown), "spent");
    }

    #[test]
    fn counts_take_the_right_plural() {
        let uk = |n| objects(Lang::Uk, n);
        assert_eq!([uk(1), uk(3), uk(5), uk(11), uk(21), uk(112)], ["1 об'єкт", "3 об'єкти", "5 об'єктів", "11 об'єктів", "21 об'єкт", "112 об'єктів"]);
        assert_eq!(objects(Lang::En, 1), "1 item");
        assert_eq!(size_text(Lang::Uk, 1536.0 * 1024.0), "1.5 МБ");
        assert_eq!(size_text(Lang::En, 2048.0), "2.0 KB");
    }
}
