//! Quick settings, laid out like those of Windows 11, and the tray icons that are not on the bar.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 360.0;
const PAD: f32 = 16.0;
/// The measures of Windows: three tiles in a row, each with its name below, two rows to a page.
const EDGE: f32 = 24.0;
const TILE: f32 = 48.0;
const STEP: f32 = 96.0;
const PER_PAGE: usize = 6;
const TILES: f32 = EDGE + 2.0 * STEP;
const SLIDER: f32 = 72.0;
const FOOT: f32 = 48.0;
/// A tray icon in the panel behind the arrow.
const CELL: f32 = 40.0;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, parts: 99, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            // As in Windows, only a built-in screen has a slider here.
            let bright = st.battery.is_some() && brightness(st, ctx).is_some();
            TILES + SLIDER + if bright { 44.0 } else { 0.0 } + FOOT
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if modes(st) { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None, What::Overflow);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None, MAIN);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

const MAIN: What = What::Quick(Quick::Main);
fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>, back: What) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(back));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// One tile. With `more` it leads further: as a second half next to a switch, or as a whole.
struct Tile<'x> {
    glyph: char,
    name: &'x str,
    on: Option<bool>,
    act: Act,
    more: Option<Act>,
}
fn tiles(st: &State) -> Vec<Tile<'_>> {
    let n = &st.net;
    let page = |q| Act::Open(What::Quick(q));
    let url = |u: &str| Act::Url(u.into());
    let tile = |glyph, name, act| Tile { glyph, name, on: None, act, more: None };
    let mut v = vec![];
    v.push(match n.wifi {
        Some(on) => Tile {
            glyph: if on && n.wireless { net_glyph(st) } else { g::WIFI[4] },
            name: match on {
                true if n.wireless && !n.name.is_empty() => &n.name,
                true => tr("Available"),
                false => "Wi-Fi",
            },
            on: Some(on),
            act: Act::Wifi(!on),
            more: Some(page(Quick::Wifi)),
        },
        None => Tile { on: Some(n.online), ..tile(net_glyph(st), if n.name.is_empty() { tr("Not connected") } else { &n.name }, url("ms-settings:network")) },
    });
    if let Some(on) = n.bluetooth {
        let device = n.devices.iter().find(|d| on && d.connected).map_or("Bluetooth", |d| &d.name);
        v.push(Tile { glyph: g::BLUETOOTH, name: device, on: Some(on), act: Act::Bluetooth(!on), more: Some(page(Quick::Bluetooth)) });
    }
    v.push(Tile { on: Some(n.airplane), ..tile(g::AIRPLANE, tr("Airplane mode"), Act::Airplane(!n.airplane)) });
    v.push(Tile { more: Some(url("ms-settings:easeofaccess")), ..tile(g::ACCESS, tr("Accessibility"), Act::None) });
    v.push(Tile { more: Some(page(Quick::Power)), ..tile(st.battery.as_ref().map_or(g::BATTERY[5], battery_glyph), tr("Power"), Act::None) });
    v.push(Tile { on: Some(st.captions), ..tile(g::CAPTIONS, tr("Live captions"), Act::Captions) });
    // The second page.
    v.push(tile(g::NIGHT, tr("Night light"), url("ms-settings:nightlight")));
    v.push(tile(g::HOTSPOT, tr("Mobile hotspot"), url("ms-settings:network-mobilehotspot")));
    v.push(tile(g::SHARE, tr("Nearby sharing"), url("ms-settings:crossdevice")));
    v.push(tile(g::CAST, tr("Cast"), url("ms-settings-connectabledevices:devicediscovery")));
    v.push(tile(g::PROJECT, tr("Project"), url("DisplaySwitch.exe")));
    v.push(tile(g::PICKER, tr("Colour picker"), Act::ColorPicker));
    v
}
pub fn pages(st: &State) -> u8 {
    tiles(st).len().div_ceil(PER_PAGE) as u8
}

fn draw_tile(ui: &mut Ui, r: Rect, t: Tile) {
    let c = ui.c;
    let lit = t.on == Some(true);
    let ink = if lit { c.on_accent } else { c.text };
    let b = rect(r.x, r.y, r.w, TILE);
    ui.p.fill(b, 13.0, if lit { c.accent } else { c.card });
    if !lit {
        ui.p.stroke(b, 13.0, 1.0, c.line);
    }
    let whole = |ui: &mut Ui, act| {
        let s = ui.spot(b, t.name, 13.0, act);
        if let Some(on) = t.on {
            s.role = Role::Toggle(on);
        }
    };
    match (t.more, t.on) {
        // A switch, and next to it the way further.
        (Some(more), Some(_)) => {
            let mut left = b;
            let right = left.cut_right(b.w / 2.0);
            whole(ui, t.act);
            ui.p.fill(rect(right.x, b.y + 1.0, 1.0, b.h - 2.0), 0.0, ink.alpha(0.16));
            ui.p.icon(t.glyph, left, 17.0, ink);
            ui.p.icon(g::RIGHT, right, 12.0, ink);
            ui.spot(right, &format!("{}: {}", t.name, tr("more")), 13.0, more);
        }
        (Some(more), None) => {
            whole(ui, more);
            ui.p.icon(t.glyph, rect(b.cx() - 20.0, b.y, 22.0, b.h), 17.0, ink);
            ui.p.icon(g::RIGHT, rect(b.cx() + 5.0, b.y, 14.0, b.h), 11.0, ink);
        }
        (None, _) => {
            whole(ui, t.act);
            ui.p.icon(t.glyph, b, 17.0, ink);
        }
    }
    ui.center(t.name, rect(r.x - 5.0, b.bottom() + 8.0, r.w + 10.0, 18.0), 12.0, 400, c.text);
}
/// A thin slider with a knob, as Windows has them.
fn slider(ui: &mut Ui, r: Rect, v: f32, label: &str, slide: Slide) {
    let c = ui.c;
    let line = r.center(r.w, 4.0);
    let x = line.x + 9.0 + (line.w - 18.0) * v.clamp(0.0, 1.0);
    ui.p.fill(line, 2.0, c.track);
    ui.p.fill(rect(line.x, line.y, x - line.x, line.h), 2.0, c.accent);
    ui.p.circle(x, line.cy(), 9.0, c.raised);
    ui.p.circle(x, line.cy(), 9.0, c.accent.alpha(0.3));
    ui.p.circle(x, line.cy(), 5.5, c.accent);
    let s = ui.spot(r, label, 0.0, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

/// Those that wait behind the arrow, as many in a row as Windows would put there, and one place to choose.
fn overflow_columns(st: &State) -> usize {
    ((st.tray_behind().count() + 1) as f32).sqrt().ceil().clamp(3.0, 6.0) as usize
}
pub fn overflow_size(st: &State) -> (f32, f32) {
    let cols = overflow_columns(st);
    (cols as f32 * CELL + 16.0, (st.tray_behind().count() + 1).div_ceil(cols) as f32 * CELL + 16.0)
}
pub fn overflow(ui: &mut Ui) {
    let cols = overflow_columns(ui.st);
    let icons: Vec<_> = ui.st.tray_behind().collect();
    let at = |n: usize| rect(8.0 + (n % cols) as f32 * CELL, 8.0 + (n / cols) as f32 * CELL, CELL, CELL);
    for (n, i) in icons.iter().enumerate() {
        tray_icon(ui, *i, at(n).inset(1.0, 1.0));
    }
    let r = at(icons.len()).inset(1.0, 1.0);
    ui.p.icon(g::PIN, r, 14.0, ui.c.dim);
    let s = ui.spot(r, tr("Pin icons"), 11.0, Act::Open(What::Quick(Quick::Tray)));
    s.tip = Some(tr("Show on the bar").into());
}

/// Whether Windows has power modes here. Under a plan that does not use them none is chosen, and choosing one brings the plan along.
fn modes(st: &State) -> bool {
    st.mode.is_some() || st.plans.iter().any(|p| p.id == smooth_platform::power::BALANCED)
}
pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let top = a.cut_top(TILES);
    let page = st.quick_page.min(pages(st) - 1);
    let w = (W - 2.0 * EDGE - 2.0 * 12.0) / 3.0;
    for (n, t) in tiles(st).into_iter().skip(page as usize * PER_PAGE).take(PER_PAGE).enumerate() {
        draw_tile(ui, rect(EDGE + (n % 3) as f32 * (w + 12.0), EDGE + (n / 3) as f32 * STEP, w, TILE), t);
    }
    // The dots of the pages, with an arrow to the next one.
    let all = pages(st);
    let x = top.right() - EDGE / 2.0;
    let mut y = top.cy() - 16.0;
    for n in 0..all {
        let r = rect(x - 8.0, y, 16.0, 14.0);
        ui.p.circle(r.cx(), r.cy(), if n == page { 3.2 } else { 2.0 }, if n == page { c.dim } else { c.faint });
        ui.spot(r, &tr("Page {}").replace("{}", &(n + 1).to_string()), 7.0, Act::QuickPage(n)).role = Role::Radio(n == page);
        y += 13.0;
    }
    let last = page + 1 == all;
    let r = rect(x - 8.0, y, 16.0, 16.0);
    ui.p.icon(if last { g::UP } else { g::DOWN }, r, 9.0, c.dim);
    ui.spot(r, if last { tr("Previous page") } else { tr("Next page") }, 8.0, Act::QuickPage(if last { page.saturating_sub(1) } else { page + 1 }));

    ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    if let Some(s) = brightness(st, ui.ctx).filter(|_| st.battery.is_some()) {
        let mut row = a.cut_top(44.0).inset(EDGE, 0.0);
        row = rect(row.x, row.y + 10.0, row.w, 34.0);
        ui.p.icon(g::SUN, row.cut_left(22.0), 17.0, c.text);
        row.cut_left(10.0);
        slider(ui, row.center(row.w, 24.0), s.level, tr("Brightness"), Slide::Brightness(s.monitor));
    }
    let mut row = a.cut_top(SLIDER).inset(EDGE, 0.0);
    let mute = row.cut_left(22.0);
    ui.p.icon(volume_glyph(st), mute, 17.0, c.text);
    let s = ui.spot(mute.center(32.0, 32.0), if st.sound.muted { tr("Unmute") } else { tr("Mute") }, 10.0, Act::Mute);
    s.role = Role::Toggle(st.sound.muted);
    s.alt = Act::VolumeMenu(f32::MIN, f32::MAX);
    row.cut_left(10.0);
    let out = row.cut_right(34.0);
    row.cut_right(10.0);
    slider(ui, row.center(row.w, 24.0), if st.sound.muted { 0.0 } else { st.sound.volume }, tr("Volume"), Slide::Volume);
    ui.p.icon(g::MIXER, rect(out.x, out.y, 20.0, out.h), 17.0, c.text);
    ui.p.icon(g::RIGHT, rect(out.right() - 12.0, out.y, 12.0, out.h), 10.0, c.text);
    let s = ui.spot(out.center(42.0, 32.0), tr("Sound output and volume mixer"), 10.0, Act::Open(What::Quick(Quick::Sound)));
    s.tip = Some(tr("Sound output and volume mixer").into());

    let mut foot = a;
    ui.p.fill(rect(foot.x, foot.y, foot.w, 1.0), 0.0, c.line);
    foot = foot.inset(EDGE, 0.0);
    let gear = foot.cut_right(20.0).center(34.0, 34.0);
    ui.p.icon(g::SETTINGS, gear, 16.0, c.text);
    ui.spot(gear, tr("Windows settings"), 11.0, Act::Url("ms-settings:".into())).tip = Some(tr("Windows settings").into());
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        ui.text(&smooth_core::i18n::percent(b.percent), foot, 12.5, 400, c.text);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))), MAIN);
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))), MAIN);
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None, MAIN);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if modes(st) {
        let line = a.cut_top(28.0).inset(4.0, 0.0);
        ui.text(tr("Mode"), line, 12.5, 600, c.dim);
        if st.mode.is_none() {
            ui.right(tr("Changes the plan to Balanced"), line, 11.5, 400, c.faint);
        }
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), Some(x) == st.mode, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_tiles_is_like_that_of_windows() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.net.wifi = Some(true);
        st.net.bluetooth = Some(true);
        st.net.devices.push(smooth_platform::net::Bluetooth { name: "Keyboard".into(), connected: true, battery: None });
        let names: Vec<_> = tiles(&st).iter().map(|t| t.name.to_string()).collect();
        assert_eq!(names[..PER_PAGE], ["Available", "Keyboard", "Airplane mode", "Accessibility", "Power", "Live captions"]);
        assert_eq!((names.len(), pages(&st)), (12, 2));
        // By cable and without a radio there still is something to say about the network.
        (st.net.wifi, st.net.bluetooth, st.net.name) = (None, None, "Cable".into());
        assert_eq!((tiles(&st)[0].name, pages(&st)), ("Cable", 2));
    }
}
