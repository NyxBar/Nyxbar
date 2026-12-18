//! The second panel, on the upper edge of the main screen: what plays, the time, the processor and memory, sound,
//! network and battery. « auto »: it slides in when the cursor touches the edge and leaves with it. « always »: it
//! stays, and only steps back for a fullscreen app.

use std::sync::Arc;
use std::time::{Duration, Instant};

use lucent_core::storage::settings::Settings;
use lucent_core::win32::dock;
use lucent_core::win32::media_smtc::MediaCommand;
use lucent_render::Gpu;
use parking_lot::Mutex;
use windows::Win32::Foundation::{POINT, RECT};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};

use crate::panel::{Frame, Panel, Style};
use crate::ui::paint::Align;
use crate::widgets::data::{Data, flag, num, text};
use crate::widgets::format;
use crate::widgets::ui::{Ui, glyph};
use crate::widgets::Act;
use crate::{UserEvent, overlay};

/// The capture behind the panel (live glass), as the screen capture names it.
pub const LABEL: &str = "topbar";

/// Card height, CSS px: a capsule, or a strip along the whole edge.
const FLOATING_H: f32 = 38.0;
const FULL_H: f32 = 32.0;
/// Gap above the capsule, its side margins, and its widest.
const GAP: f32 = 8.0;
const SIDE: f32 = 12.0;
const WIDEST: f32 = 860.0;
/// How long a slide takes.
const SLIDE: f32 = 0.18;

// ---------------------------------------------------------------- when it shows

/// How long the cursor rests on the edge before the panel comes, and stays away before it goes.
const DWELL: Duration = Duration::from_millis(110);
const GRACE: Duration = Duration::from_millis(450);

/// Screen px: the main screen, and the panel at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zone {
    pub screen: RECT,
    pub panel: RECT,
    pub always: bool,
}

/// Shown or not, and since when the cursor asks for the other.
#[derive(Clone, Copy, Debug, Default)]
struct Gate {
    shown: bool,
    since: Option<Instant>,
}

impl Gate {
    /// The panel's new state when it changes. `busy`: a fullscreen app is in front; `held`: a button is down, so a
    /// window being dragged to the edge does not call the panel.
    fn step(&mut self, zone: &Zone, at: POINT, busy: bool, held: bool, now: Instant) -> Option<bool> {
        let (s, p) = (zone.screen, zone.panel);
        let across = at.x >= s.left && at.x < s.right;
        let want = if busy {
            false
        } else if zone.always {
            true
        } else if self.shown {
            let m = 10;
            across && at.y >= s.top && at.y < p.bottom + m && at.x >= p.left - m && at.x < p.right + m
        } else {
            !held && at.x >= p.left && at.x < p.right && at.y >= s.top && at.y <= s.top + 1
        };
        if want == self.shown {
            self.since = None;
            return None;
        }
        let wait = if busy || zone.always { Duration::ZERO } else if want { DWELL } else { GRACE };
        if now.duration_since(*self.since.get_or_insert(now)) < wait {
            return None;
        }
        self.since = None;
        self.shown = want;
        Some(want)
    }
}

/// The thread that watches the cursor for the panel; it ends when this is dropped.
struct Watch {
    zone: Arc<Mutex<Option<Zone>>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        *self.zone.lock() = None;
    }
}

fn watch(proxy: EventLoopProxy<UserEvent>, zone: Zone) -> Watch {
    let shared = Arc::new(Mutex::new(Some(zone)));
    let seen = shared.clone();
    let _ = std::thread::Builder::new().name("nyxbar-topbar".into()).spawn(move || {
        let mut gate = Gate::default();
        let (mut busy, mut looked) = (false, None::<Instant>);
        loop {
            let Some(zone) = *seen.lock() else { return };
            let now = Instant::now();
            if looked.is_none_or(|t| now.duration_since(t) > Duration::from_millis(300)) {
                looked = Some(now);
                let front = dock::foreground_info(unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() });
                busy = dock::should_hide_for(front.as_ref(), zone.screen, dock::d3d_fullscreen());
            }
            if let Some((x, y)) = overlay::cursor() {
                if let Some(on) = gate.step(&zone, POINT { x, y }, busy, crate::watch::left_down(), now) {
                    if proxy.send_event(UserEvent::TopBar(on)).is_err() {
                        return;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(if zone.always { 250 } else { 40 }));
        }
    });
    Watch { zone: shared }
}

// ---------------------------------------------------------------- the panel

pub struct TopBar {
    pub panel: Panel,
    watch: Watch,
    /// Wanted on screen, and how much of it is (0 = above the edge, 1 = at rest).
    wanted: bool,
    t: f32,
    drawn: Instant,
    /// The card's place at rest, screen px.
    rest: (i32, i32),
    pub wake: Option<Instant>,
}

/// Card size (CSS px) and place (screen px) on a screen.
fn layout(shape: &str, screen: RECT, scale: f64) -> ((f32, f32), (i32, i32), f32) {
    let w = ((screen.right - screen.left) as f64 / scale) as f32;
    if shape == "full" {
        return ((w, FULL_H), (screen.left, screen.top), 0.0);
    }
    let card = (w - 2.0 * SIDE).min(WIDEST);
    let x = screen.left + (((w - card) / 2.0) as f64 * scale).round() as i32;
    ((card, FLOATING_H), (x, screen.top + (GAP as f64 * scale).round() as i32), FLOATING_H / 2.0)
}

/// The panel is on: it needs the upper edge for itself.
pub fn wanted(s: &Settings) -> bool {
    s.top_bar != "off" && s.position != "top"
}

impl TopBar {
    pub fn new(event_loop: &ActiveEventLoop, gpus: &mut Vec<Gpu>, proxy: EventLoopProxy<UserEvent>, s: &Settings, lang: lucent_core::i18n::Lang, screen: RECT, scale: f64, exclude: bool) -> Result<TopBar, String> {
        let (card, rest, radius) = layout(&s.top_bar_shape, screen, scale);
        let mut panel = Panel::new(event_loop, gpus, rest, card, radius, lang, "NyxbarTopBar", exclude)?;
        panel.instance = "topbar".into();
        let zone = Self::zone(&panel, screen, s.top_bar == "always");
        Ok(TopBar { panel, watch: watch(proxy, zone), wanted: false, t: 0.0, drawn: Instant::now(), rest, wake: None })
    }

    fn zone(panel: &Panel, screen: RECT, always: bool) -> Zone {
        Zone { screen, panel: panel.card_screen(), always }
    }

    /// New settings or another screen: placed again.
    pub fn place(&mut self, s: &Settings, screen: RECT, scale: f64) {
        let (card, rest, radius) = layout(&s.top_bar_shape, screen, scale);
        self.panel.scale = scale;
        self.panel.card = card;
        self.panel.radius = radius;
        self.rest = rest;
        self.panel.place(rest);
        *self.watch.zone.lock() = Some(Self::zone(&self.panel, screen, s.top_bar == "always"));
        self.slide(0.0);
        self.panel.redraw();
    }

    pub fn show(&mut self, on: bool) {
        if self.wanted == on {
            return;
        }
        self.wanted = on;
        self.drawn = Instant::now();
        if on {
            self.slide(0.0);
            self.panel.show();
        }
        self.panel.redraw();
    }

    pub fn shown(&self) -> bool {
        self.wanted || self.t > 0.0
    }

    /// Advance the slide by `dt` seconds. True while it moves.
    fn slide(&mut self, dt: f32) -> bool {
        let goal = if self.wanted { 1.0 } else { 0.0 };
        let step = if crate::motion::reduced() { 1.0 } else { dt / SLIDE };
        self.t = if self.t < goal { (self.t + step).min(goal) } else { (self.t - step).max(goal) };
        // Out fast, settling at the end.
        let e = 1.0 - (1.0 - self.t).powi(3);
        let r = self.panel.card_screen();
        let away = (r.bottom - r.top) + ((GAP + 4.0) as f64 * self.panel.scale) as i32;
        let pos = (self.rest.0, self.rest.1 - ((1.0 - e) * away as f32).round() as i32);
        if pos != self.panel.pos {
            self.panel.place(pos);
        }
        self.panel.alpha = e;
        self.panel.opacity = e;
        self.t != goal
    }

    /// Draw one frame. The second value: the gear was clicked.
    pub fn draw(&mut self, style: &Style, data: &Data) -> (Frame, bool) {
        let dt = self.drawn.elapsed().as_secs_f32().min(0.05);
        self.drawn = Instant::now();
        let moving = self.slide(dt);
        let mut gear = false;
        let full = style.settings.top_bar_shape == "full";
        let mut frame = self.panel.draw(style, data, |ui, r| gear = paint(ui, r, full));
        frame.moving |= moving;
        self.wake = frame.wake.map(|w| Instant::now() + Duration::from_secs_f32(w));
        if !moving && !self.wanted {
            self.panel.hide();
            self.panel.set_live(None);
            self.wake = None;
        }
        (frame, gear)
    }
}

/// The content. True when the gear was clicked.
pub fn paint(ui: &mut Ui, r: [f32; 4], full: bool) -> bool {
    let cx = ui.cx;
    let s = cx.settings;
    let (ink, muted) = (cx.theme.text, cx.theme.muted);
    let cy = r[1] + r[3] / 2.0;
    let pad = if full { 14.0 } else { 16.0 };
    let rtl = ui.rtl();

    // The clock in the middle: everything else keeps clear of it.
    let time = format::time(cx.lang, &cx.settings.time_format, &cx.now);
    let date = format::medium_date(cx.lang, cx.now.date_naive());
    let (tw, dw) = (ui.measure(&time, 13.5, 600), ui.measure(&date, 12.0, 400));
    let cw = tw + 10.0 + dw;
    let cxx = r[0] + (r[2] - cw) / 2.0;
    let (tx, dx) = if rtl { (cxx + dw + 10.0, cxx) } else { (cxx, cxx + tw + 10.0) };
    ui.text(&time, 13.5, 600, tx, cy, ink);
    ui.text(&date, 12.0, 400, dx, cy, muted);
    ui.wake_in(60.0 - chrono::Timelike::second(&cx.now) as f32 + 0.05);
    let room = (r[2] - cw) / 2.0 - pad - 18.0;

    // Reading end: gear, battery, network, sound, memory, processor, as far as they fit.
    let mut off = 0.0;
    let place = |ui: &Ui, off: f32, w: f32| ui.at([r[0] + pad, r[1], r[2] - 2.0 * pad, r[3]], r[2] - 2.0 * pad - off - w, w);
    let gx = place(ui, off, 26.0);
    let gear = ui.icon_button([gx, cy - 13.0, 26.0, 26.0], glyph::SETTINGS, 13.0, muted, None);
    off += 26.0 + 6.0;
    if s.top_bar_status {
        if let Some(b) = cx.data.sample().filter(|v| flag(v, "hasBattery")).and_then(|v| Some((num(v, "batteryPercent")?, crate::widgets::system::battery_glyph(Some(v))))) {
            off = reading(ui, &place, off, room, cy, b.1, &format::percent(cx.lang, b.0));
        }
        if let Some(v) = cx.data.sample() {
            let g = match text(v, "networkType") {
                "ethernet" => glyph::ETHERNET,
                _ => glyph::WIFI,
            };
            let on = text(v, "networkType") != "disconnected";
            if off + 24.0 <= room {
                let x = place(ui, off, 18.0);
                ui.glyph(g, 14.0, x + 9.0, cy, if on { ink } else { cx.theme.faint });
                off += 24.0;
            }
        }
        let audio = cx.data.get("audio:state");
        if let Some(v) = num(audio, "volume") {
            let off_sound = flag(audio, "muted") || v < 0.5;
            let g = if off_sound { glyph::MUTE } else { glyph::VOLUME[((v / 34.0) as usize + 1).min(3)] };
            let label = format::percent(cx.lang, v);
            let w = 24.0 + ui.measure(&label, 12.0, 500);
            if off + w <= room {
                let hit = [place(ui, off, w), r[1], w, r[3]];
                off = reading(ui, &place, off, room, cy, g, &label);
                let notch = ui.wheel(hit);
                if notch != 0.0 {
                    ui.act(Act::VolumeStep((notch * s.volume_step as f32).round() as i32));
                }
                if ui.clicked(hit) {
                    ui.act(Act::Mute(!flag(audio, "muted")));
                }
            }
        }
    }
    if s.top_bar_system {
        if let Some(v) = cx.data.sample() {
            if let (Some(used), Some(total)) = (num(v, "ramUsedGb"), num(v, "ramTotalGb").filter(|t| *t > 0.0)) {
                off = reading(ui, &place, off, room, cy, glyph::RAM, &format::percent(cx.lang, used / total * 100.0));
            }
            if let Some(cpu) = num(v, "cpuPercent") {
                reading(ui, &place, off, room, cy, glyph::CPU, &format::percent(cx.lang, cpu));
            }
        }
    }

    // Reading start: the track and its three buttons.
    if s.top_bar_media {
        let m = cx.data.get("media:state");
        let (title, artist) = (text(m, "title"), text(m, "artist"));
        let start = [r[0] + pad, r[1], r[2] - 2.0 * pad, r[3]];
        if title.is_empty() {
            ui.label("Nyxbar", 13.0, 600, ui.at(start, 0.0, room), room, cy, Align::Start, ink);
        } else {
            let playing = text(m, "status") == "Playing";
            let mut x = 0.0;
            let order = if rtl { [glyph::NEXT, glyph::PREV] } else { [glyph::PREV, glyph::NEXT] };
            for (g, command) in [(order[0], MediaCommand::Previous), (if playing { glyph::PAUSE } else { glyph::PLAY }, MediaCommand::TogglePlayPause), (order[1], MediaCommand::Next)] {
                let b = [ui.at(start, x, 26.0), cy - 13.0, 26.0, 26.0];
                if ui.icon_button(b, g, 12.0, ink, None) {
                    ui.act(Act::Media(command));
                }
                x += 28.0;
            }
            let line = if artist.is_empty() { title.to_string() } else { format!("{title} · {artist}") };
            let w = (room - x - 6.0).max(0.0);
            ui.label(&line, 12.5, 500, ui.at(start, x + 6.0, w), w, cy, Align::Start, ink);
        }
    }
    gear
}

/// An icon and its number, `off` px from the reading end. The next offset; nothing is drawn where it would reach the
/// clock.
fn reading(ui: &mut Ui, place: &dyn Fn(&Ui, f32, f32) -> f32, off: f32, room: f32, cy: f32, g: char, label: &str) -> f32 {
    let (ink, muted) = (ui.t().text, ui.t().muted);
    let w = 20.0 + ui.measure(label, 12.0, 500);
    if off + w > room {
        return off;
    }
    let x = place(ui, off, w);
    let (gx, lx) = if ui.rtl() { (x + w - 8.0, x) } else { (x + 8.0, x + 20.0) };
    ui.glyph(g, 13.5, gx, cy, muted);
    ui.text(label, 12.0, 500, lx, cy, ink);
    off + w + 12.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_calls_the_panel_and_leaving_sends_it_away() {
        let zone = Zone { screen: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, panel: RECT { left: 530, top: 8, right: 1390, bottom: 46 }, always: false };
        let at = |x, y| POINT { x, y };
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut g = Gate::default();
        assert_eq!(g.step(&zone, at(900, 0), false, false, ms(0)), None, "a touch is not enough");
        assert_eq!(g.step(&zone, at(900, 300), false, false, ms(50)), None);
        assert_eq!(g.step(&zone, at(900, 0), false, false, ms(100)), None, "the wait starts again");
        assert_eq!(g.step(&zone, at(900, 0), false, false, ms(220)), Some(true));
        assert_eq!(g.step(&zone, at(900, 40), false, false, ms(300)), None, "over the panel it stays");
        assert_eq!(g.step(&zone, at(900, 400), false, false, ms(400)), None);
        assert_eq!(g.step(&zone, at(900, 400), false, false, ms(900)), Some(false));
        // The corners belong to the windows' own buttons, a dragged window to Snap, a game to itself.
        assert_eq!(g.step(&zone, at(1900, 0), false, false, ms(2000)), None);
        assert_eq!(g.step(&zone, at(1900, 0), false, false, ms(2500)), None);
        g.step(&zone, at(900, 0), false, true, ms(3000));
        assert_eq!(g.step(&zone, at(900, 0), false, true, ms(3500)), None);
        g.step(&zone, at(900, 0), true, false, ms(4000));
        assert_eq!(g.step(&zone, at(900, 0), true, false, ms(4500)), None);
        let always = Zone { always: true, ..zone };
        assert_eq!(g.step(&always, at(5, 900), false, false, ms(5000)), Some(true));
        assert_eq!(g.step(&always, at(5, 900), true, false, ms(5010)), Some(false));
    }

    #[test]
    fn the_capsule_is_centred_and_the_strip_spans_the_screen() {
        let screen = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        let (card, pos, radius) = layout("floating", screen, 1.25);
        assert_eq!((card, radius), ((860.0, FLOATING_H), FLOATING_H / 2.0));
        assert_eq!(pos, (-1920 + ((1536.0 - 860.0) / 2.0 * 1.25f64).round() as i32, 10));
        assert_eq!(layout("full", screen, 1.25), ((1536.0, FULL_H), (-1920, 0), 0.0));
        let s = Settings { top_bar: "auto".into(), ..Settings::default() };
        assert!(wanted(&s) && !wanted(&Settings { position: "top".into(), ..s }) && !wanted(&Settings::default()));
    }
}
