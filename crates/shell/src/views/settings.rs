//! Settings. Each page is a list of rows, with pictures of what a choice does; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::scenes::Scene;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::widgets::{Kind as W, Piece, Style, Widget};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const WIDTH: f32 = 930.0;
pub const HEIGHT: f32 = 680.0;
/// From one widget to the next in the list of the left island.
pub const WIDGET: f32 = 58.0;
const NAV: f32 = 226.0;
/// The picture of the bar at the top of some pages.
const STAGE: f32 = 150.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str, u32) {
    match p {
        Page::General => (g::SETTINGS, tr("General"), 0x8a8f9c),
        Page::Look => (g::BRUSH, tr("Appearance"), 0xb06cf0),
        Page::Islands => (g::SHAPES, tr("Islands"), 0x3d8bfd),
        Page::Bar => (g::DOCK, tr("Bar"), 0x3a5bd9),
        Page::Left => (g::WIDGETS, tr("Left island"), 0x17a589),
        Page::Home => (g::HOME, tr("Home panel"), 0xf08c3a),
        Page::Search => (g::SEARCH, tr("Start and search"), 0x2f9fd8),
        Page::Alerts => (g::BELL, tr("Notifications"), 0xe5484d),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts"), 0x6b7280),
        Page::Ai => (g::BOLT, tr("AI limits"), 0xd9a514),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts"), 0x2ea8c9),
        Page::Privacy => (g::SHIELD, tr("Privacy"), 0x3fa45b),
        Page::About => (g::INFO, tr("About"), 0x8a8f9c),
    }
}
/// A glyph on a small coloured tile.
fn tile(ui: &Ui, r: Rect, glyph: char, col: u32) {
    let c = rgb(col);
    ui.p.fill_gradient(r, r.h * 0.28, &[(0.0, c.mix(Color::WHITE, 0.14)), (1.0, c)], false);
    ui.p.icon(glyph, r, r.h * 0.56, Color::WHITE);
}
/// Which picture stands above a page.
fn stage(p: Page) -> Option<Scene> {
    match p {
        Page::Bar => Some(Scene::Desk),
        Page::Islands => Some(Scene::Row),
        _ => None,
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    // Where nothing else is, its upper edge moves it. The buttons lie above.
    ui.spot(rect(a.x, a.y, a.w, 60.0), tr("Move this window"), 0.0, Act::Carry).glow = None;
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::NAME, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(43.0).inset(0.0, 2.0);
        let on = x == p;
        let (gl, name, col) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        tile(ui, q.cut_left(24.0).center(24.0, 24.0), gl, col);
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(36.0).center(32.0, 32.0), g::MINIMIZE, tr("Minimise"), Act::Minimize);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    if let Some(s) = stage(p) {
        ui.out.scenes.push((a.cut_top(if s == Scene::Row { STAGE + 30.0 } else { STAGE }), s));
        a.cut_top(8.0);
    }
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, glyph: None };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false, glyph: None }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Stands before the next row.
    glyph: Option<char>,
}

/// A choice with a picture: what it is called, whether it is the one, what choosing it does.
type Card = (String, bool, Act, Scene);

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    /// A sign for the row that follows.
    fn with(&mut self, glyph: char) -> &mut Self {
        self.glyph = Some(glyph);
        self
    }
    /// Choices side by side, each with a picture of what it does. It moves while it is pointed at.
    fn cards(&mut self, title: &str, sub: &str, items: &[Card]) {
        const PICTURE: f32 = 92.0;
        let head = if sub.is_empty() { 26.0 } else { 44.0 };
        let mut all = self.a.cut_top(head + PICTURE + 46.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        let top = all.cut_top(head);
        self.ui.text(title, rect(top.x + 4.0, top.y + 2.0, top.w - 8.0, 20.0), 13.5, 600, c.text);
        if !sub.is_empty() {
            self.ui.text(sub, rect(top.x + 4.0, top.y + 22.0, top.w - 8.0, 18.0), 12.0, 400, c.dim);
        }
        // Two are not made wider than three.
        for ((name, on, act, scene), r) in items.iter().zip(all.columns(items.len().max(3), 10.0)) {
            let r = rect(r.x, r.y, r.w, PICTURE + 36.0);
            self.ui.p.fill(r, 14.0, if *on { c.accent.alpha(0.16) } else { c.card });
            if *on {
                self.ui.p.stroke(r, 14.0, 2.0, c.accent);
            }
            let s = self.ui.spot(r, name, 14.0, act.clone());
            (s.role, s.detail) = (Role::Radio(*on), title.into());
            self.ui.out.scenes.push((rect(r.x + 6.0, r.y + 6.0, r.w - 12.0, PICTURE - 6.0), *scene));
            let mut label = rect(r.x + 12.0, r.y + PICTURE + 1.0, r.w - 24.0, 32.0);
            if *on {
                self.ui.p.icon(g::CHECK, label.cut_right(16.0), 12.0, c.accent);
            }
            self.ui.text(name, label, 12.5, if *on { 600 } else { 400 }, c.text);
        }
    }
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let glyph = self.glyph.take();
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let mut q = r.inset(ROW_PAD, 0.0);
        if let Some(gl) = glyph {
            self.ui.p.icon(gl, q.cut_left(20.0), 16.0, c.dim);
            q.cut_left(12.0);
        }
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.dim);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// `now`: the value in words, beside the slider and for those who cannot see it.
    fn slide(&mut self, title: &str, sub: &str, now: &str, v: f32, slide: Slide) {
        if let Some(q) = self.row(title, sub, 262.0) {
            self.ui.slider(rect(q.right() - 262.0, q.cy() - 14.0, 200.0, 28.0), v, None, title, slide);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = now.into();
            }
            self.ui.right(now, rect(q.right() - 56.0, q.y, 56.0, q.h), 12.5, 400, self.ui.c.text);
        }
    }
    /// Says what an agent needs to know, and hands it over.
    fn wish(&mut self) {
        let st = self.ui.st;
        let copied = st.requested.as_deref() == Some(st.draft(Field::Wish).trim()) && st.requested.is_some();
        let how = if copied {
            tr("Copied. Paste it into your agent, for example Copilot, Claude or Codex. The island changes when the agent saves the file, and you can undo it at the top of this page.")
        } else {
            tr("levigo writes a complete request with your words in it. You paste it into the AI agent you use, as an app or in a terminal, and the agent arranges the island. levigo itself sends nothing.")
        };
        let own = smooth_core::agent::gives_away(&st.left, &crate::left::path().to_string_lossy());
        let mut all = own.iter().take(4).cloned().collect::<Vec<_>>().join("  ·  ");
        if own.len() > 4 {
            all += "  …";
        }
        let gives = format!("{} {all}", tr("Your agent will also read what is on the island now, the readings of this PC, and:"));
        let w = self.a.w - 2.0 * ROW_PAD;
        let high = |s: &str| self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let (a, b) = (high(how), high(&gives));
        let r = self.a.cut_top(150.0 + a + b).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let mut q = r.inset(ROW_PAD, 12.0);
        self.ui.text(tr("What should the island show?"), q.cut_top(22.0), 13.5, 400, c.text);
        q.cut_top(6.0);
        self.ui.field(q.cut_top(36.0), Field::Wish, tr("CPU temperature in orange, and the time in Tokyo"), None, 13.0);
        if let Some(s) = self.ui.out.spots.last_mut() {
            s.detail = tr("What should the island show?").into();
        }
        q.cut_top(8.0);
        self.ui.para(how, q.cut_top(a), 12.5, if copied { c.text } else { c.dim });
        q.cut_top(6.0);
        self.ui.para(&gives, q.cut_top(b), 12.5, c.dim);
        q.cut_top(8.0);
        let mut line = q.cut_top(32.0);
        for (label, act, kind) in [(tr("Copy the request"), Act::Request(true), Kind::Primary), (tr("Read it first"), Act::Request(false), Kind::Normal)] {
            let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
            self.ui.button(line.cut_right(w), None, label, kind, act);
            line.cut_right(8.0);
        }
    }
    /// The list as it would be if the row on the pointer were let go now.
    fn widgets(&mut self) {
        let st = self.ui.st;
        let list = &st.left.widgets;
        let Some(m) = st.moving.filter(|m| m.from < list.len() && m.to < list.len()) else {
            for (n, w) in list.iter().enumerate() {
                self.widget(n, w, list.len());
            }
            return;
        };
        let c = self.ui.c;
        let mut order: Vec<usize> = (0..list.len()).collect();
        smooth_core::layout::move_item(&mut order, m.from, m.to);
        for n in order {
            if n == m.from {
                let r = self.a.cut_top(WIDGET).inset(0.0, 3.0);
                if !self.dry {
                    self.ui.p.fill(r, ROW_RADIUS, c.accent.alpha(0.14));
                    self.ui.p.stroke(r, ROW_RADIUS, 1.5, c.accent);
                }
            } else {
                self.widget(n, &list[n], list.len());
            }
        }
        if !self.dry {
            let rest = self.a;
            self.a = rect(rest.x, m.y - 3.0, rest.w, WIDGET);
            let r = self.a.inset(0.0, 3.0);
            self.ui.p.fill(r.offset(0.0, 3.0), ROW_RADIUS, Color::BLACK.alpha(0.25));
            self.ui.p.fill(r, ROW_RADIUS, c.solid);
            self.widget(m.from, &list[m.from], list.len());
            self.ui.p.stroke(r, ROW_RADIUS, 1.5, c.accent);
            self.a = rest;
        }
    }
    /// A widget of the left island as it is there, and when it is picked, everything about it.
    fn widget(&mut self, n: usize, w: &Widget, all: usize) {
        let (st, c) = (self.ui.st, self.ui.c);
        let on = st.picked == Some(n);
        let row = self.a.cut_top(WIDGET).inset(0.0, 3.0);
        let open = if on { self.a.cut_top(self.about(w)) } else { Rect::default() };
        if self.dry {
            return;
        }
        let whole = if on { rect(row.x, row.y, row.w, open.bottom() - row.y - 3.0) } else { row };
        self.ui.p.fill(whole, ROW_RADIUS, c.card);
        if on {
            self.ui.p.stroke(whole, ROW_RADIUS, 1.5, c.accent.alpha(0.7));
        }
        let (gl, name, _, col) = kind(w.kind);
        let name = if w.kind == W::Sensor { w.sensor() } else { name };
        let missing = missing(st, w.kind);
        let s = self.ui.spot(row, name, ROW_RADIUS, Act::Widget((!on).then_some(n)));
        (s.role, s.detail) = (Role::Radio(on), w.label.clone());
        let mut q = row.inset(8.0, 0.0);
        self.ui.p.icon(g::GRIP, q.cut_left(18.0), 14.0, c.dim);
        q.cut_left(6.0);
        tile(self.ui, q.cut_left(30.0).center(30.0, 30.0), gl, col);
        q.cut_left(12.0);
        for (glyph, label, act, can) in [(g::DELETE, tr("Remove"), Edit::Remove(n), true), (g::DOWN, tr("Move down"), Edit::Move(n, 1), n + 1 < all), (g::UP, tr("Move up"), Edit::Move(n, -1), n > 0)]
        {
            let b = q.cut_right(30.0).center(28.0, 28.0);
            if can {
                let s = self.ui.icon_button(b, glyph, label, Act::Left(act));
                (s.detail, s.tip) = (name.into(), Some(label.into()));
            }
        }
        q.cut_right(8.0);
        if let Some((label, page)) = missing {
            // Until then it is not on the bar at all.
            let w = self.ui.p.measure(label, 13.0, 600) + 28.0;
            self.ui.button(q.cut_right(w).center(w, 30.0), None, label, Kind::Normal, Act::Open(What::Settings(page))).detail = name.into();
            q.cut_right(8.0);
        }
        // As it is on the bar, as far as there is room.
        let wide = super::bar::width(st, self.ui.p.shared(), w).min(q.w * 0.6) * missing.is_none() as u8 as f32;
        let sample = q.cut_right(wide);
        q.cut_right(10.0);
        self.ui.text(if w.label.is_empty() { name } else { &w.label }, q, 13.5, 600, c.text);
        if wide > 1.0 {
            self.ui.p.clip(sample);
            let c = self.ui.c;
            self.ui.p.inner(sample, |p| {
                let mut ui = Ui::new(p, st, self.ui.ctx);
                ui.c = c;
                super::bar::sample(&mut ui, w);
            });
            self.ui.p.unclip();
        }
        if on {
            self.options(n, w, open.inset(16.0, 0.0));
        }
    }
    /// How high the part below is.
    fn about(&self, w: &Widget) -> f32 {
        let rows = !w.pieces().is_empty() as u8
            + warns(w) as u8
            + own_colour(w.kind) as u8
            + named(w.kind) as u8
            + content(w.kind).is_some() as u8
            + choices(self.ui.st, w).is_some() as u8
            + (w.kind == W::Disk) as u8;
        let sensors = if w.kind == W::Sensor { self.sensors(w, self.a.w - 32.0).1 } else { 0.0 };
        // Without anything to set it says so.
        8.0 + rows.max(1) as f32 * 42.0 + sensors
    }
    fn options(&mut self, n: usize, w: &Widget, mut a: Rect) {
        let (st, c) = (self.ui.st, self.ui.c);
        a.cut_top(2.0);
        if w.kind == W::Sensor {
            let (list, h) = self.sensors(w, a.w);
            let r = a.cut_top(h);
            if list.is_empty() {
                self.ui.para(tr(MEASURED), rect(r.x, r.y + 8.0, r.w, h - 8.0), 12.5, c.dim);
            }
            for (name, q) in list {
                let (q, on) = (q.offset(r.x, r.y), name.eq_ignore_ascii_case(w.sensor()));
                self.ui.p.fill(q, 14.0, if on { c.accent } else { c.track });
                self.ui.center(&name, q, 12.0, if on { 600 } else { 400 }, if on { c.on_accent } else { c.text });
                let own = name.clone();
                self.ui.spot(q, &name, 14.0, Act::Left(Edit::Change(n, Rc::new(move |w| w.sensor.clone_from(&own))))).role = Role::Radio(on);
            }
        }
        let change = |f: Rc<dyn Fn(&mut Widget)>| Act::Left(Edit::Change(n, f));
        let mut line = |ui: &mut Ui, title: &str| {
            let mut r = a.cut_top(42.0);
            ui.text(title, r.cut_left(120.0), 12.5, 400, c.dim);
            r
        };
        if !w.pieces().is_empty() {
            let mut r = line(self.ui, tr("Shows"));
            for p in w.pieces().iter().copied() {
                let (name, on) = (piece(p), w.shows(p));
                let width = self.ui.p.measure(name, 12.5, 600) + 26.0;
                let b = r.cut_left(width).center(width, 30.0);
                r.cut_left(6.0);
                self.ui.p.fill(b, 15.0, if on { c.accent } else { c.track });
                self.ui.center(name, b, 12.5, if on { 600 } else { 400 }, if on { c.on_accent } else { c.text });
                self.ui.spot(b, name, 15.0, change(Rc::new(move |w| w.flip(p)))).role = Role::Toggle(on);
            }
        }
        if let Some((title, list)) = choices(st, w) {
            let r = line(self.ui, title);
            let items: Vec<(String, bool, Act)> = list.into_iter().map(|(name, on, f)| (name, on, change(f))).collect();
            let wide = (items.len() as f32 * 92.0).min(r.w);
            self.ui.segments(rect(r.x, r.cy() - 16.0, wide, 32.0), &items);
        }
        if w.kind == W::Disk {
            let r = line(self.ui, tr("Tells"));
            let now = w.what.unwrap_or(DiskShows::Free);
            let one = |name: &str, d: DiskShows| (name.to_string(), now == d, change(Rc::new(move |w: &mut Widget| w.what = Some(d))));
            self.ui.segments(rect(r.x, r.cy() - 16.0, 240.0, 32.0), &[one(tr("Free space"), DiskShows::Free), one(tr("Activity"), DiskShows::Activity)]);
        }
        if named(w.kind) {
            let r = line(self.ui, tr("Name"));
            self.ui.field(rect(r.x, r.cy() - 16.0, 220.0, 32.0), Field::Label, if w.kind == W::Sensor { smooth_core::sensors::short(w.sensor()) } else { kind(w.kind).1 }, None, 13.0);
        }
        if let Some((title, hint)) = content(w.kind) {
            let r = line(self.ui, title);
            self.ui.field(rect(r.x, r.cy() - 16.0, r.w, 32.0), Field::Content, hint, None, 13.0);
        }
        if warns(w) {
            let r = line(self.ui, tr("Stands out"));
            let heat = !matches!(w.kind, W::Memory | W::Disk);
            let now = w.limit().unwrap_or(0.0);
            let mut steps = if heat { vec![0.0, 70.0, 80.0, 85.0, 90.0] } else { vec![0.0, 70.0, 80.0, 90.0, 95.0] };
            // One that was written into the file.
            if !steps.contains(&now) {
                steps.push(now);
                steps.sort_by(f32::total_cmp);
            }
            let items: Vec<(String, bool, Act)> = steps
                .into_iter()
                .map(|v| {
                    let name = if v == 0.0 { tr("Never").to_string() } else { tr("from {}").replace("{}", &if heat { format!("{v} °C") } else { format!("{v} %") }) };
                    (name, v == now, change(Rc::new(move |w: &mut Widget| w.alert = Some(v))))
                })
                .collect();
            let wide = (items.len() as f32 * 88.0).min(r.w);
            self.ui.segments(rect(r.x, r.cy() - 16.0, wide, 32.0), &items);
        }
        if own_colour(w.kind) {
            let r = line(self.ui, tr("Colour"));
            let mut x = r.x;
            for hex in std::iter::once("").chain(COLOURS.map(|x| x.0)) {
                let b = rect(x, r.cy() - 13.0, 26.0, 26.0);
                x += 31.0;
                self.ui.p.circle(b.cx(), b.cy(), 10.0, Color::parse(hex).unwrap_or(c.accent));
                let on = w.color == hex;
                if on {
                    self.ui.p.ring(b.cx(), b.cy(), 12.6, 1.8, 1.0, c.text, c.text);
                }
                let s = self.ui.spot(b, colour_name(hex), 13.0, change(Rc::new(move |w| w.color = hex.into())));
                (s.role, s.detail, s.tip) = (Role::Radio(on), tr("Colour").into(), Some(colour_name(hex).into()));
            }
        }
        if w.kind.pieces().is_empty() && !own_colour(w.kind) && !named(w.kind) && content(w.kind).is_none() {
            let r = a.cut_top(42.0);
            self.ui.text(tr("There is nothing to set here"), r, 12.5, 400, c.dim);
        }
    }
    /// All that is measured now, each on a button with its place, and how high they are together.
    fn sensors(&self, w: &Widget, width: f32) -> (Vec<(String, Rect)>, f32) {
        let mut names: Vec<String> = self.ui.st.sensors.iter().map(|r| r.name.clone()).collect();
        // Of two dozen cores one after the other nobody chooses here; the file can name them.
        if names.len() > 24 {
            names.retain(|n| !smooth_core::sensors::single(n));
        }
        if names.is_empty() {
            return (vec![], 48.0);
        }
        if !names.iter().any(|n| n.eq_ignore_ascii_case(w.sensor())) {
            names.insert(0, w.sensor().to_string());
        }
        let (mut x, mut y) = (0.0, 6.0);
        let mut out = vec![];
        for n in names {
            let wide = self.ui.p.measure(&n, 12.0, 600) + 24.0;
            if x > 0.0 && x + wide > width {
                (x, y) = (0.0, y + 34.0);
            }
            out.push((n, rect(x, y, wide, 28.0)));
            x += wide + 6.0;
        }
        (out, y + 34.0)
    }
    /// Everything that can be put there.
    fn gallery(&mut self) {
        let c = self.ui.c;
        const COLUMNS: usize = 3;
        for row in W::ALL.chunks(COLUMNS) {
            let line = self.a.cut_top(66.0).inset(0.0, 4.0);
            if self.dry {
                continue;
            }
            for (k, r) in row.iter().zip(line.columns(COLUMNS, 8.0)) {
                let (gl, name, what, col) = kind(*k);
                let there = k.once() && self.ui.st.has(*k);
                self.ui.p.fill(r, ROW_RADIUS, c.card);
                let mut q = r.inset(12.0, 0.0);
                tile(self.ui, q.cut_left(30.0).center(30.0, 30.0), gl, col);
                q.cut_left(10.0);
                let sign = q.cut_right(18.0);
                self.ui.p.icon(if there { g::CHECK } else { g::ADD }, sign, 12.0, if there { c.good } else { c.dim });
                self.ui.text(name, rect(q.x, r.y + 11.0, q.w, 18.0), 13.0, 600, c.text);
                self.ui.text(what, rect(q.x, r.y + 30.0, q.w, 16.0), 11.5, 400, c.dim);
                if !there {
                    self.ui.spot(r, name, ROW_RADIUS, Act::Left(Edit::Add(*k))).detail = tr("Add").into();
                }
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Performance => tr("Performance"),
    }
}
/// A sign, a name, a few words and a colour for each kind of widget.
fn kind(k: W) -> (char, &'static str, &'static str, u32) {
    match k {
        W::Cpu => (g::CPU, tr("Processor"), tr("Load and its last minute"), 0x3d8bfd),
        W::Gpu => (g::SCREEN, tr("Graphics card"), tr("Load and temperature"), 0x3fa45b),
        W::Memory => (g::MEMORY, tr("Memory"), tr("How much is in use"), 0xb06cf0),
        W::Disk => (g::DISK, tr("Disk"), tr("Free space or activity"), 0xf08c3a),
        W::Network => (g::NETWORK, tr("Network"), tr("What comes and goes"), 0x2ea8c9),
        W::Sensor => (g::TEMPERATURE, tr("Sensor"), tr("Temperature, power, FPS"), 0xe0673a),
        W::Weather => (g::SUN, tr("Weather"), tr("The sky over your town"), 0x2f9fd8),
        W::Media => (g::PLAY, tr("Music"), tr("Songs, timers and news"), 0xe5487d),
        W::Clock => (g::CLOCK, tr("Clock"), tr("Here or in another zone"), 0x6b7280),
        W::Text => (g::TEXT, tr("Text"), tr("Whatever you write"), 0x8a8f9c),
        W::File => (g::FILE, tr("Line of a file"), tr("For scripts of your own"), 0x17a589),
        W::Launch => (g::LINK, tr("Shortcut"), tr("An app, file or address"), 0x3a5bd9),
        W::Ai => (g::BOLT, tr("AI limits"), tr("What is left of your plans"), 0xd9a514),
        W::Github => (g::CODE, "GitHub", tr("Your last seven days"), 0x57606a),
        W::ScreenTime => (g::TIMER, tr("Screen time"), tr("Today, by app"), 0xe5484d),
        W::Wallpaper => (g::PICTURE, tr("Wallpaper"), tr("A click changes it"), 0xc05fd0),
        W::Divider => (g::LINE, tr("Line"), tr("Between two widgets"), 0x8a8f9c),
        W::Space => (g::SPACE, tr("Space"), tr("Sets things apart"), 0x8a8f9c),
    }
}
/// What a widget is called in the list.
pub fn widget_name(w: &Widget) -> &str {
    if w.kind == W::Sensor {
        w.sensor()
    } else {
        kind(w.kind).1
    }
}
/// What has to be done elsewhere before it shows anything.
pub fn missing(st: &State, k: W) -> Option<(&'static str, Page)> {
    match k {
        W::Weather if st.cfg.weather.town.is_none() => Some((tr("Choose a town"), Page::Feeds)),
        W::Github if st.cfg.feeds.github.is_empty() => Some((tr("Enter a user name"), Page::Feeds)),
        W::Ai if st.accounts.is_empty() => Some((tr("Connect a plan"), Page::Ai)),
        _ => None,
    }
}
const COLOURS: [(&str, &str); 8] =
    [("#7aa2f7", "Blue"), ("#a78bfa", "Purple"), ("#f472b6", "Pink"), ("#fb7185", "Red"), ("#fb923c", "Orange"), ("#facc15", "Yellow"), ("#4ade80", "Green"), ("#2dd4bf", "Teal")];
fn colour_name(hex: &str) -> &str {
    match hex {
        "" => tr("Accent colour"),
        "windows" => tr("As in Windows"),
        _ => COLOURS.iter().find(|x| x.0 == hex).map_or(hex, |x| tr(x.1)),
    }
}
pub fn kind_name(k: W) -> &'static str {
    kind(k).1
}
fn piece(p: Piece) -> &'static str {
    match p {
        Piece::Icon => tr("Icon"),
        Piece::Label => tr("Name"),
        Piece::Value => tr("Value"),
        Piece::Detail => tr("Details"),
        Piece::Chart => tr("Chart"),
    }
}
fn own_colour(k: W) -> bool {
    matches!(k, W::Cpu | W::Gpu | W::Memory | W::Disk | W::Network | W::Text | W::File | W::Sensor)
}
/// A value of it can take a colour when it is high.
fn warns(w: &Widget) -> bool {
    match w.kind {
        W::Sensor => w.sensor().to_lowercase().contains("temp"),
        W::Cpu => w.senses(),
        W::Gpu => w.style().is_some() && w.shows(Piece::Detail),
        W::Memory => w.style().is_some(),
        W::Disk => w.style().is_some() && w.what != Some(DiskShows::Activity),
        _ => false,
    }
}
fn named(k: W) -> bool {
    k.pieces().contains(&Piece::Label)
}
/// What a widget is about, if that is typed: the title of the field and an example.
fn content(k: W) -> Option<(&'static str, &'static str)> {
    Some(match k {
        W::Text => (tr("Text"), tr("Whatever you write")),
        W::File => (tr("File"), "C:\\…\\status.txt"),
        W::Launch => (tr("Opens"), tr("An address, a file or a program")),
        W::Clock => (tr("Hours from UTC"), tr("Empty for the time here; +9, -3:30")),
        _ => return None,
    })
}
type Choice = (String, bool, Rc<dyn Fn(&mut Widget)>);
/// Which of several disks or graphics cards.
fn choices(st: &State, w: &Widget) -> Option<(&'static str, Vec<Choice>)> {
    match w.kind {
        W::Disk if st.stats.disks.len() > 1 => {
            let now = w.drive.chars().next().map_or(st.stats.disks[0].letter, |c| c.to_ascii_uppercase());
            let one = |l: char| (format!("{l}:"), l == now, Rc::new(move |w: &mut Widget| w.drive = l.into()) as Rc<dyn Fn(&mut Widget)>);
            Some((tr("Disk"), st.stats.disks.iter().take(5).map(|d| one(d.letter)).collect()))
        }
        W::Gpu if st.gpus.len() > 1 => {
            let now = st.gpu_of(&w.card).map(|g| g.0);
            let one = |(i, g): (usize, &smooth_platform::perf::Gpu)| {
                let name = g.name.clone();
                (format!("GPU {i}"), now == Some(i), Rc::new(move |w: &mut Widget| w.card.clone_from(&name)) as Rc<dyn Fn(&mut Widget)>)
            };
            Some((tr("Graphics card"), st.gpus.iter().enumerate().map(one).collect()))
        }
        _ => None,
    }
}
const MEASURED: &str = "Temperatures, clocks, power, fans and FPS come from MSI Afterburner or from an overlay of RTSS. Neither is measuring right now.";
/// A choice among the settings as a card.
fn card(name: &str, on: bool, s: Scene, f: impl Fn(&mut Config) + 'static) -> Card {
    (name.into(), on, Act::Set(Rc::new(f)), s)
}
fn pixels(v: f32) -> String {
    format!("{v:.0} px")
}
fn percent(v: f32) -> String {
    format!("{:.0} %", v * 100.0)
}
fn start_name(m: StartMenu) -> &'static str {
    match m {
        StartMenu::Windows => "Windows 11",
        StartMenu::StartAllBack => "StartAllBack",
        StartMenu::Smooth => smooth_core::NAME,
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Like Windows"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Like Windows")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.with(g::GLOBE).select(tr("Language"), "", label, widest, Menu::Language);
            l.with(g::PERSON).field(tr("What to call you"), tr("For the greeting in the home panel"), Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.with(g::TEXT).pick(
                tr("Size"),
                tr("Bar, panels and this window"),
                picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger),
            );
            l.with(g::CLOCK).pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.with(g::CALENDAR).toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.with(g::POWER).switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.with(g::DOCK).toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.with(g::GAME)
                .toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Colours"));
            let now = cfg.look.theme;
            l.cards(
                tr("Theme"),
                "",
                &[(tr("Dark"), Theme::Dark), (tr("Light"), Theme::Light), (tr("Like Windows"), Theme::Auto)].map(|(n, t)| card(n, now == t, Scene::Theme(t), move |c| c.look.theme = t)),
            );
            accent(l);
            let now = cfg.look.glass;
            l.cards(
                tr("Background"),
                tr("What shows through the islands. The wallpaper needs less power than what is behind them"),
                &[(tr("What is behind"), Glass::Live), (tr("Wallpaper"), Glass::Wallpaper), (tr("Nothing, solid"), Glass::Solid)]
                    .map(|(n, x)| card(n, now == x, Scene::Glass(x), move |c| c.look.glass = x)),
            );
            l.with(g::TEXT).field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            let now = cfg.look.style;
            l.cards(
                tr("When something opens"),
                "",
                &[(tr("Springy"), MotionStyle::Springy), (tr("Calm"), MotionStyle::Calm)].map(|(n, s)| card(n, now == s, Scene::Style(s), move |c| c.look.style = s)),
            );
            let now = cfg.look.events;
            l.cards(
                tr("When something happens"),
                tr("Songs, copies, screenshots and notifications on the left island"),
                &[(tr("Subtle"), Events::Subtle), (tr("Lively"), Events::Lively)].map(|(n, e)| card(n, now == e, Scene::Events(e), move |c| c.look.events = e)),
            );
            l.with(g::TIMER).pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.with(g::TEXT).toggle(tr("Scroll long titles"), tr("Of songs that do not fit on the island"), cfg.look.marquee, |c| c.look.marquee ^= true);
            l.with(g::PICTURE).toggle(tr("Colour from the album cover"), tr("While music plays, the accent takes the colour of its cover"), cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Islands => {
            l.section(tr("Space"));
            l.with(g::SPACE).slide(tr("Between the islands"), "", &pixels(cfg.bar.gap), cfg.bar.gap / Bar::GAP_MAX, Slide::Gap);
            l.with(g::DOCK).slide(
                if cfg.bar.edge == Edge::Bottom { tr("To the bottom of the screen") } else { tr("To the top of the screen") },
                "",
                &pixels(cfg.bar.margin),
                cfg.bar.margin / Bar::MARGIN_MAX,
                Slide::Margin,
            );
            if cfg.bar.stick {
                l.with(g::SIDES).slide(tr("To the sides of the screen"), "", &pixels(cfg.bar.side()), cfg.bar.side() / Bar::MARGIN_MAX, Slide::Side);
            }
            l.with(g::FIT).slide(tr("Inside the islands"), tr("Also makes the bar lower or higher"), &percent(cfg.bar.padding), cfg.bar.padding / Bar::PADDING_MAX, Slide::Padding);
            l.section(tr("Roundness"));
            let round = &cfg.bar.round;
            let same = round.left == round.middle && round.middle == round.right && round.right == round.panels;
            let each = st.round_each || !same;
            if each {
                for (name, gl, i, v) in [
                    (tr("Left island"), g::WIDGETS, Island::Pill, round.left),
                    (tr("Apps"), g::APPS, Island::Apps, round.middle),
                    (tr("Right island"), g::CLOCK, Island::Status, round.right),
                    (tr("Panels"), g::WINDOW, Island::Performance, round.panels),
                ] {
                    l.with(gl).slide(name, "", &percent(v), v, Slide::Round(i));
                }
            } else {
                l.with(g::SHAPES).slide(tr("Corners"), tr("Of all islands and panels"), &percent(round.middle), round.middle, Slide::RoundAll);
            }
            l.with(g::EDIT).switch(tr("Set each one by itself"), "", each, Act::RoundEach(!each));
            l.section(tr("Light and shadow"));
            if cfg.look.glass == Glass::Solid || !st.look.transparency {
                l.note(if cfg.look.glass == Glass::Solid {
                    tr("The background is solid, so nothing shows through. You can change that under Appearance.")
                } else {
                    tr("Transparency effects are switched off in Windows, so the islands are solid.")
                });
            } else {
                l.with(g::BRUSH).slide(tr("Background strength"), tr("Less lets more of what is behind show through"), &percent(cfg.look.tint), (cfg.look.tint - 0.3) / 0.65, Slide::Tint);
            }
            l.with(g::SHADOW).slide(tr("Shadow"), tr("Below the islands and panels"), &percent(cfg.bar.shadow), cfg.bar.shadow / 2.0, Slide::Shadow);
            l.with(g::OUTLINE).slide(tr("Outline"), tr("The thin line around them"), &percent(cfg.bar.rim), cfg.bar.rim / 2.0, Slide::Rim);
            l.section(tr("Everything on this page"));
            let (b, d) = (&cfg.bar, Bar::default());
            let plain = (&b.round, b.shadow, b.rim, b.gap, b.margin, b.side, b.padding, cfg.look.tint) == (&d.round, d.shadow, d.rim, d.gap, d.margin, d.side, d.padding, Look::default().tint);
            if plain && st.islands_before.is_some() {
                l.with(g::UNDO).button(tr("The original look is back"), tr("Undo brings back what you had"), tr("Undo"), Act::PlainIslands(false));
            } else if plain {
                l.with(g::CHECK).row(tr("This is the original look"), "", 0.0);
            } else {
                l.with(g::RESTART).button(tr("Back to the original look"), tr("Spacing, corners, background, shadow and outline"), tr("Reset"), Act::PlainIslands(true));
            }
        }
        Page::Left => {
            if let Some(e) = &st.left_error {
                l.with(g::INFO).button(tr("There is a mistake in the file"), e, tr("Open"), Act::Url(crate::left::path().to_string_lossy().into_owned()));
                l.with(g::UNDO).button(tr("The bar shows how it was before"), tr("Go back writes that into the file and keeps yours beside it"), tr("Go back"), Act::Left(Edit::Repair));
            }
            for (at, _, why) in &st.left.odd {
                l.with(g::INFO).row(&tr("Widget {} was left out").replace("{}", &(at + 1).to_string()), why, 0.0);
            }
            l.section(tr("On the bar, from left to right"));
            // Always as high, so that the list stays where it is.
            match &st.left_before {
                Some((_, what)) => l.with(g::UNDO).button(what, tr("Undo brings back how it was before"), tr("Undo"), Act::Left(Edit::Undo)),
                None => drop(l.with(g::GRIP).row(tr("Drag a row to move it"), tr("Or press Ctrl with ↑ or ↓. Click one to change what it shows"), 0.0)),
            }
            l.widgets();
            if st.left.widgets.is_empty() {
                l.note(tr("There is nothing here yet. Notifications, timers and the volume appear there all the same, for as long as they last."));
            }
            let now = st.left.style();
            let one = |name: &str, s: Option<Style>| (name.to_string(), now == s, Act::Left(Edit::Group(s)));
            l.with(g::CPU).choose(
                tr("Computer readings"),
                tr("As one quiet group"),
                &[one(tr("Each by itself"), None), one(tr("One line"), Some(Style::Line)), one(tr("Names above"), Some(Style::Stacked)), one(tr("On a plate"), Some(Style::Plate))],
            );
            l.section(tr("Add a widget"));
            l.gallery();
            if st.sensors.iter().any(|r| r.name != "Framerate" && r.name != "Frametime") {
                l.with(g::TEMPERATURE).button(tr("Everything your overlay measures"), tr("One widget for each reading of RTSS or MSI Afterburner"), tr("Add"), Act::Left(Edit::Overlay));
            } else {
                l.note(tr(MEASURED));
            }
            l.section(tr("Let your AI agent do it"));
            l.wish();
            l.section(tr("The file"));
            l.with(g::EDIT).button("left-island.json", tr("Changes there show at once"), tr("Open"), Act::Url(crate::left::path().to_string_lossy().into_owned()));
            l.with(g::RESTART).button(tr("Back to the first widgets"), tr("Replaces the whole list; you can undo it"), tr("Reset"), Act::Left(Edit::Reset));
        }
        Page::Bar => {
            l.section(tr("Position"));
            let now = cfg.bar.edge;
            l.cards(tr("Place on the screen"), "", &[(tr("Bottom"), Edge::Bottom), (tr("Top"), Edge::Top)].map(|(n, e)| card(n, now == e, Scene::Edge(e), move |c| c.bar.edge = e)));
            let now = cfg.bar.stick;
            l.cards(tr("Left and right island"), "", &[(tr("Next to the apps"), false), (tr("At the sides"), true)].map(|(n, on)| card(n, now == on, Scene::Sides(on), move |c| c.bar.stick = on)));
            let now = cfg.bar.hide;
            l.cards(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                &[(tr("Never"), Hide::Never), (tr("When in the way"), Hide::Covered), (tr("Always"), Hide::Always)].map(|(n, h)| card(n, now == h, Scene::Hide(h), move |c| c.bar.hide = h)),
            );
            match cfg.bar.hide {
                Hide::Never => {
                    let now = !cfg.bar.reserve_space;
                    l.cards(
                        tr("Maximised windows"),
                        tr("The space between the islands is empty either way: clicks go to what is behind"),
                        &[(tr("Stop above the islands"), false), (tr("Fill the screen"), true)].map(|(n, on)| card(n, now == on, Scene::Behind(on), move |c| c.bar.reserve_space = !on)),
                    );
                }
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The left island still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The left island still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Screens"));
            l.with(g::PROJECT).toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens && st.monitors > 1 {
                let now = cfg.bar.apps_on;
                l.cards(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    &[(tr("All"), AppsOn::Everywhere), (tr("All on main"), AppsOn::MainAndOwn), (tr("Only its own"), AppsOn::Own)]
                        .map(|(n, a)| card(n, now == a, Scene::AppsOn(a), move |c| c.bar.apps_on = a)),
                );
            }
            l.section(tr("Right island"));
            l.with(g::UP).button(tr("Tray icons"), tr("Which stay on the bar and which wait behind the arrow"), tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            let on = cfg.bar.order.contains(&Island::ShowDesktop);
            let flip = move |c: &mut Config| if on { c.bar.order.retain(|x| *x != Island::ShowDesktop) } else { c.bar.order.push(Island::ShowDesktop) };
            l.with(g::SCREEN).switch(island_name(Island::ShowDesktop), tr("A narrow button at the end of the bar"), on, Act::Set(Rc::new(flip)));
            l.section(tr("Apps"));
            l.with(g::CLOSE).toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            let size = cfg.bar.icon_size;
            l.with(g::APPS).slide(tr("App icon size"), "", &pixels(size), (size - Bar::ICON_SIZE_MIN) / (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN), Slide::IconSize);
            l.with(g::SEARCH).toggle(tr("Magnify icons"), tr("They grow under the pointer"), cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.with(g::TEXT).toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the clock opens"));
            l.with(g::PLAY).toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.with(g::TIMER).toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.with(g::STASH).toggle(
                tr("Stash"),
                if cfg.feeds.clipboard { tr("What you copied, and what you put aside") } else { tr("For what you copied it needs “Remember what I copy”, under Privacy") },
                cfg.home.stash,
                |c| c.home.stash ^= true,
            );
            l.with(g::TODO).toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.with(g::BELL).toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.with(g::CALENDAR).toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.with(g::FOCUS).pick(
                tr("Length"),
                tr("Of a focus session"),
                picks!(cfg.home.focus_minutes, home.focus_minutes; "15 min" => 15, "25 min" => 25, "45 min" => 45, "60 min" => 60, "90 min" => 90),
            );
        }
        Page::Search => {
            let now = st.start_menu();
            let mut all = vec![StartMenu::Windows, StartMenu::StartAllBack, StartMenu::Smooth];
            all.retain(|m| *m != StartMenu::StartAllBack || st.startallback.is_some());
            l.cards(
                tr("Start menu"),
                tr("For the button and the Windows key"),
                &all.into_iter().map(|m| (start_name(m).to_string(), m == now, Act::StartMenu(m), Scene::Start(m))).collect::<Vec<_>>(),
            );
            if now != StartMenu::Smooth {
                l.note(tr("The Start menu of levigo has a search and a few settings of its own. They appear here when you choose it."));
                return;
            }
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.with(g::FILE).toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.with(g::CLOCK).toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.with(g::APPS).toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            if st.notes_denied {
                l.with(g::INFO).button(
                    tr("Windows is not sharing notifications"),
                    tr("Nothing on this page works before you allow it"),
                    tr("Open settings"),
                    Act::Url("ms-settings:privacy-notifications".into()),
                );
            }
            l.with(g::MOON).toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.with(g::BELL).toggle(tr("Show on the left island"), tr("Each new one, for a moment"), cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill {
                l.with(g::TIMER).pick(tr("How long it stays"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            }
            let now = cfg.alerts.badges;
            l.cards(
                tr("On app icons"),
                tr("How many wait there, also badges and progress of the apps themselves"),
                &[(tr("Number"), Badges::Count), (tr("Dot"), Badges::Dot), (tr("Off"), Badges::Off)].map(|(n, b)| card(n, now == b, Scene::Badge(b), move |c| c.alerts.badges = b)),
            );
            l.with(g::KEY).toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.with(g::CAMERA).toggle(tr("Screenshots"), tr("They wait on the left island for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            l.button(tr("You see each one twice?"), tr("Windows shows banners of its own; you can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.with(g::DOCK).toggle(tr("Windows key"), tr("Win+1–9, Win+A, Win+N, Win+B, and the Start menu you chose"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.with(g::WINDOW).toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.with(g::VOLUME[3]).toggle(tr("Volume keys"), tr("The left island shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.with(g::PASTE).toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            let win = cfg.general.win_key;
            for (k, t, ours) in [
                ("Win", tr("Start menu"), win),
                ("Win + 1…9", tr("Open or switch to an app on the bar"), win),
                ("Win + Shift + 1…9", tr("New window of that app"), win),
                ("Win + A", tr("Quick settings"), win),
                ("Win + N", tr("Notifications"), win),
                ("Win + B", tr("Apps in the background"), win),
                ("Win + V", tr("What you copied"), cfg.general.clips_key && cfg.feeds.clipboard),
                ("Win + Ctrl + V", tr("Sound"), win),
                ("Alt + Tab", tr("Switch windows"), cfg.general.alt_tab),
                ("Ctrl + ↵", tr("Open a result as administrator"), true),
                ("Esc", tr("Close"), true),
            ] {
                if let Some(q) = l.row(t, if ours { "" } else { tr("Switched off above, so Windows answers it") }, 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.switch(tr("Show on the left island"), "", st.has(W::Ai), Act::Left(st.left.widgets.iter().position(|w| w.kind == W::Ai).map_or(Edit::Add(W::Ai), Edit::Remove)));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.with(g::SUN).button(&t.name, &t.region, tr("Change"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.with(g::SUN).field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.with(g::TEMPERATURE).pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.with(g::CALENDAR).field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.with(g::CODE).field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when levigo closes, unless you pin one. Notifications are only read while the home panel, app icons, the left island or login codes need them."));
            l.with(g::PASTE).toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.with(g::FOLDER).button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::NAME);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            l.with(g::DOWNLOAD);
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &crate::install::named(tr("Smooth {} is here")).replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Check again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Check again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Check for updates"), Act::LookForUpdate),
            }
            l.with(g::REFRESH).toggle(tr("Check by itself"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Made from Smooth by fursonek and its contributors. Free software under the GPL 3.0 licence, not connected with Microsoft."));
            l.with(g::POWER).button(tr("Quit levigo"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = &st.cfg.look.accent;
    let now = match cur.as_str() {
        "" => tr("From the wallpaper"),
        x => colour_name(x),
    };
    let Some(q) = l.with(g::PICKER).row(tr("Accent"), now, 321.0) else { return };
    let c = l.ui.c;
    let mut x = q.right();
    for hex in ["", "windows"].into_iter().chain(COLOURS.map(|x| x.0)).rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let own = st.look.accent.filter(|_| hex == "windows").map(|c| smooth_core::color::readable(rgb(c)));
        let col = own.or(Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        let ink = rgb(0x101014);
        match hex {
            "" => l.ui.p.icon(g::PICTURE, r, 11.0, ink),
            // Its four panes.
            "windows" => {
                for (dx, dy) in [(-4.4, -4.4), (0.4, -4.4), (-4.4, 0.4), (0.4, 0.4)] {
                    l.ui.p.fill(rect(r.cx() + dx, r.cy() + dy, 4.0, 4.0), 0.5, ink);
                }
            }
            _ => {}
        }
        let on = hex == cur;
        if on {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let name = if hex.is_empty() { tr("From the wallpaper") } else { colour_name(hex) };
        let s = l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = hex.into())));
        (s.role, s.detail, s.tip) = (Role::Radio(on), tr("Accent").into(), Some(name.into()));
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
