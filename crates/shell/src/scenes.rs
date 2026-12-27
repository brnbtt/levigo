//! The small moving pictures in the settings. Each shows what a choice does, drawn from the same few shapes as the bar itself.
//!
//! A picture is a function of a phase from 0 to 1. At 0 it stands still and has to be understood without moving: that is how it rests, and
//! all there is with calm or reduced motion. The pictures at the top of a page are the settings as they are, and glide when those change.
use crate::layout;
use crate::state::State;
use crate::ui::{mark, Ctx, Ui};
use smooth_compose::{Align, Painter};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::*;
use smooth_core::{rect, Rect};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// The lower part of this desktop, or the upper one, with the bar where it is.
    Desk,
    /// The islands from close up.
    Row,
    Theme(Theme),
    Glass(Glass),
    Style(MotionStyle),
    Speed(MotionSpeed),
    Edge(Edge),
    Sides(bool),
    /// Whether windows go behind the islands.
    Behind(bool),
    Hide(Hide),
    AppsOn(AppsOn),
    Badge(Badges),
    Start(StartMenu),
}
impl Scene {
    /// Shows the settings as they are.
    pub fn live(self) -> bool {
        matches!(self, Scene::Desk | Scene::Row)
    }
}

/// How the bar looks, in numbers, so that one state can glide into another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look([f32; 20]);
impl Look {
    pub fn of(st: &State, sh: &smooth_compose::painter::Shared, ctx: Ctx) -> Look {
        let b = &st.cfg.bar;
        let mut ctx = ctx;
        let mut x = [0.0; 6];
        for (i, r) in layout::islands(st, sh, &mut ctx) {
            let n = match i {
                Island::Pill => 0,
                Island::Apps => 2,
                _ => 4,
            };
            (x[n], x[n + 1]) = (r.x, r.w);
        }
        let on = |b: bool| b as u8 as f32;
        Look([
            on(b.edge == Edge::Top),
            b.round.left,
            b.round.middle,
            b.round.right,
            b.round.panels,
            b.shadow,
            b.rim,
            b.gap,
            b.margin,
            st.cfg.look.tint,
            on(!b.reserve_space || b.hide != Hide::Never),
            b.icon_size,
            on(b.hide == Hide::Always),
            0.0,
            x[0],
            x[1],
            x[2],
            x[3],
            x[4],
            x[5],
        ])
    }
    /// `t` of the way to another one, slow at both ends.
    pub fn towards(&self, to: &Look, t: f32) -> Look {
        let t = t.clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        Look(std::array::from_fn(|i| self.0[i] + (to.0[i] - self.0[i]) * t))
    }
}

/// 0 at both ends, 1 in the middle.
fn hump(t: f32) -> f32 {
    (PI * t).sin().powi(2)
}
/// Goes from 0 to 1 between `a` and `b`, slow at both ends.
fn step(t: f32, a: f32, b: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// There, a stay, and back: 0 at both ends of the phase.
fn visit(t: f32) -> f32 {
    step(t, 0.05, 0.35) - step(t, 0.65, 0.95)
}

/// What stands behind everything: the wallpaper, or colours of the accent.
fn backdrop(p: &Painter, st: &State, r: Rect, q: f32) {
    match &st.wallpaper {
        Some(b) => p.image(b, r, q, 1.0),
        None => {
            let a = st.pal.accent;
            p.fill_gradient(r, q, &[(0.0, a.mix(rgb(0x1b2036), 0.45)), (1.0, a.mix(rgb(0xb0688c), 0.6))], true);
        }
    }
}
struct Tones {
    glass: Color,
    ink: Color,
    faint: Color,
    window: Color,
    title: Color,
}
fn tones(dark: bool) -> Tones {
    if dark {
        Tones { glass: rgb(0x1c1c24), ink: Color::WHITE.alpha(0.85), faint: Color::WHITE.alpha(0.28), window: rgb(0x2a2b35), title: rgb(0x373946) }
    } else {
        Tones { glass: rgb(0xf6f6fa), ink: rgb(0x20222b).alpha(0.85), faint: rgb(0x20222b).alpha(0.22), window: Color::WHITE, title: rgb(0xe3e5ee) }
    }
}
fn window(p: &Painter, r: Rect, q: f32, t: &Tones) {
    if r.h < 6.0 {
        return;
    }
    p.fill(r, q, t.window);
    p.fill(rect(r.x, r.y, r.w, 9.0f32.min(r.h)), q, t.title);
    for i in 0..3 {
        p.circle(r.right() - 6.0 - i as f32 * 5.0, r.y + 4.5, 1.3, t.faint);
    }
    for (i, w) in [0.62, 0.8, 0.45, 0.7, 0.55].iter().enumerate() {
        let y = r.y + 16.0 + i as f32 * 8.0;
        if y + 4.0 < r.bottom() - 4.0 {
            p.fill(rect(r.x + 8.0, y, (r.w - 16.0) * w, 3.0), 1.5, t.faint);
        }
    }
}
/// The three islands as they are in the small pictures. `apart`: 0 side by side, 1 at the sides.
fn bar(p: &Painter, c: &Palette, r: Rect, y: f32, apart: f32, t: &Tones) {
    let h = 11.0;
    let w = [r.w * 0.25, r.w * 0.22, r.w * 0.15];
    let gap = 3.0;
    let all = w.iter().sum::<f32>() + gap * 2.0;
    let x = r.cx() - all / 2.0;
    let near = [x, x + w[0] + gap, x + w[0] + w[1] + 2.0 * gap];
    let far = [r.x + 4.0, r.cx() - w[1] / 2.0, r.right() - 4.0 - w[2]];
    for i in 0..3 {
        let q = rect(near[i] + (far[i] - near[i]) * apart, y, w[i], h);
        p.fill(q, h / 2.0, t.glass.alpha(0.95));
        match i {
            0 => {
                p.circle(q.x + 6.0, q.cy(), 2.2, c.accent);
                p.fill(rect(q.x + 11.0, q.cy() - 1.0, q.w - 18.0, 2.0), 1.0, t.faint);
            }
            1 => {
                for (n, x) in dots(q, 4).into_iter().enumerate() {
                    p.fill(rect(x - 2.0, q.cy() - 2.0, 4.0, 4.0), 1.2, [c.accent, c.good, c.warn, t.ink][n]);
                }
            }
            _ => p.fill(rect(q.x + 6.0, q.cy() - 1.0, q.w - 12.0, 2.0), 1.0, t.ink),
        }
    }
}
fn dots(q: Rect, n: usize) -> Vec<f32> {
    (0..n).map(|i| q.cx() + (i as f32 - (n as f32 - 1.0) / 2.0) * 7.0).collect()
}
fn pointer(p: &Painter, x: f32, y: f32) {
    p.circle(x, y, 4.2, Color::BLACK.alpha(0.35));
    p.circle(x, y, 3.2, Color::WHITE);
}

fn shadow(p: &Painter, r: Rect, q: f32, much: f32, reach: f32) {
    let n = 12;
    for i in (1..=n).rev() {
        let d = i as f32 / n as f32 * reach;
        let a = (1.0 - i as f32 / (n + 1) as f32).powi(2) * 0.10 * much;
        p.fill(r.inset(-d, -d).offset(0.0, reach * 0.18), q + d, Color::BLACK.alpha(a.min(1.0)));
    }
}
/// One island with everything that can be set about it.
fn island(p: &Painter, c: &Palette, r: Rect, round: f32, l: &Look, k: f32) {
    let q = (r.h / 2.0) * round;
    shadow(p, r, q, l.0[5], 24.0 * k);
    let solid = if c.dark { rgb(0x1c1c24) } else { rgb(0xf6f6fa) };
    p.fill(r, q, solid.alpha(0.25 + 0.75 * l.0[9]));
    if l.0[6] > 0.01 {
        p.stroke(r, q, 1.0, c.rim.alpha((c.rim.a * l.0[6] * 1.4).min(1.0)));
    }
}

/// `t`: the phase. `look`: the bar as it is, for the pictures that show it.
pub fn draw(p: &mut Painter, st: &State, s: Scene, t: f32, look: &Look, ctx: Ctx) {
    let r = p.area();
    let c = st.pal;
    let here = tones(c.dark);
    let q = 10.0;
    if !matches!(s, Scene::Theme(_) | Scene::Style(_) | Scene::Speed(_) | Scene::Badge(_)) {
        backdrop(p, st, r, if s.live() { 18.0 } else { q });
    }
    match s {
        Scene::Desk => desk(p, &c, r, look, ctx, &here),
        Scene::Row => row(p, st, r, look, ctx),
        Scene::Theme(m) => {
            let half = |p: &mut Painter, part: Rect, dark: bool| {
                let t = tones(dark);
                p.clip(part);
                p.fill(r, q, if dark { rgb(0x12131a) } else { rgb(0xdfe3f0) });
                window(p, rect(r.x + 16.0, r.y + 12.0, r.w - 32.0, r.h - 34.0), 5.0, &t);
                bar(p, &c, r, r.bottom() - 16.0, 0.0, &t);
                p.unclip();
            };
            match m {
                Theme::Dark | Theme::Light => half(p, r, m == Theme::Dark),
                Theme::Auto => {
                    // The day goes over the picture and comes back.
                    let x = r.x + r.w * (0.5 + 0.42 * (TAU * t).sin());
                    half(p, rect(r.x, r.y, x - r.x, r.h), false);
                    half(p, rect(x, r.y, r.right() - x, r.h), true);
                    p.fill(rect(x - 0.75, r.y, 1.5, r.h), 0.0, c.accent);
                }
            }
        }
        Scene::Glass(g) => {
            let ball = (r.x + r.w * (0.5 + 0.38 * (TAU * t).sin()), r.cy() + 4.0);
            let pane = r.center(r.w * 0.62, r.h * 0.5);
            p.circle(ball.0, ball.1, 13.0, c.accent);
            p.circle(ball.0, ball.1, 13.0, Color::WHITE.alpha(0.25));
            match g {
                Glass::Live => {
                    // What is behind shows, blurred.
                    p.fill(pane, 14.0, here.glass.alpha(0.55));
                    p.clip(pane.inset(3.0, 3.0));
                    for i in 0..6 {
                        p.circle(ball.0, ball.1, 26.0 - i as f32 * 3.6, c.accent.alpha(0.13));
                    }
                    p.unclip();
                }
                Glass::Wallpaper => p.fill(pane, 14.0, here.glass.mix(c.accent, 0.35)),
                Glass::Solid => p.fill(pane, 14.0, here.glass),
            }
            p.stroke(pane, 14.0, 1.0, here.faint);
            p.fill(rect(pane.x + 14.0, pane.cy() - 5.0, pane.w * 0.5, 3.0), 1.5, here.ink);
            p.fill(rect(pane.x + 14.0, pane.cy() + 2.0, pane.w * 0.34, 3.0), 1.5, here.faint);
        }
        Scene::Style(m) => {
            p.fill(r, q, c.well);
            let f = |x: f32| match m {
                // Past where it is going, and back.
                MotionStyle::Springy => 1.0 - (-6.0 * x).exp() * (11.0 * x).cos(),
                MotionStyle::Calm => 1.0 - (1.0 - x).powi(4),
            };
            let a = r.inset(18.0, 20.0);
            let line: Vec<f32> = (0..=16).map(|i| f(i as f32 / 16.0) / 1.35).collect();
            p.fill(rect(a.x, a.bottom() - a.h / 1.35, a.w, 1.0), 0.0, c.line);
            p.chart(a, &line, 2.0, c.accent, true);
            let x = if t == 0.0 { 1.0 } else { (t * 1.25).min(1.0) };
            p.circle(a.x + a.w * x, a.bottom() - a.h * f(x) / 1.35, 5.5, c.text);
        }
        Scene::Speed(m) => {
            p.fill(r, q, c.well);
            let fast = match m {
                MotionSpeed::Relaxed => 1.0,
                MotionSpeed::Normal => 1.6,
                MotionSpeed::Snappy => 2.8,
            };
            let a = r.inset(18.0, 0.0);
            let x = 1.0 - (1.0 - (t * fast).min(1.0)).powi(3);
            let x = if t == 0.0 { 0.72 } else { x };
            let head = a.x + 14.0 + (a.w - 28.0) * x;
            p.fill(rect(a.x, r.cy() - 1.0, a.w, 2.0), 1.0, c.line);
            // The faster, the longer its trail.
            let n = (fast * 3.0) as usize;
            for i in (1..=n).rev() {
                let d = i as f32 * 6.0;
                p.fill(rect(head - 13.0 - d, r.cy() - 8.0, 26.0, 16.0), 8.0, c.accent.alpha(0.30 * (1.0 - i as f32 / (n + 1) as f32)));
            }
            p.fill(rect(head - 13.0, r.cy() - 8.0, 26.0, 16.0), 8.0, c.accent);
        }
        Scene::Edge(e) => {
            let bottom = e == Edge::Bottom;
            window(p, rect(r.x + 24.0, r.y + if bottom { 12.0 } else { 26.0 }, r.w - 48.0, r.h - 38.0), 5.0, &here);
            // Over the edge and in again.
            let away = hump(t) * 18.0;
            bar(p, &c, r, if bottom { r.bottom() - 15.0 + away } else { r.y + 4.0 - away }, 0.0, &here);
        }
        Scene::Sides(on) => {
            window(p, rect(r.x + 30.0, r.y + 12.0, r.w - 60.0, r.h - 38.0), 5.0, &here);
            let v = visit(t);
            bar(p, &c, r, r.bottom() - 15.0, if on { 1.0 - v } else { v }, &here);
        }
        Scene::Behind(on) => {
            // A window grows until it is as large as it may be.
            let k = 1.0 - visit(t);
            let end = if on { r.bottom() } else { r.bottom() - 19.0 };
            let (w, h) = (r.w * (0.5 + 0.5 * k), (end - r.y) * (0.5 + 0.5 * k));
            window(p, rect(r.x + (r.w - w) / 2.0, r.y + (1.0 - k) * 12.0, w, h), if k > 0.99 { q } else { 5.0 }, &here);
            bar(p, &c, r, r.bottom() - 15.0, 0.0, &here);
        }
        Scene::Hide(h) => {
            let v = visit(t);
            let win = |p: &Painter, low: f32| window(p, rect(r.x + 26.0, r.y + 10.0, r.w - 52.0, r.h - 40.0 + low), 5.0, &here);
            let place = r.bottom() - 15.0;
            match h {
                Hide::Never => {
                    win(p, v * 26.0);
                    bar(p, &c, r, place, 0.0, &here);
                }
                Hide::Covered => {
                    // Half out of the way, which says it best without moving.
                    let down = if t == 0.0 { 0.55 } else { 1.0 - step(t, 0.05, 0.3) + step(t, 0.6, 0.9) - 0.45 * (1.0 - step(t, 0.0, 0.05)) - 0.45 * step(t, 0.95, 1.0) };
                    win(p, down.clamp(0.0, 1.0) * 26.0);
                    bar(p, &c, r, place + down.clamp(0.0, 1.0) * 17.0, 0.0, &here);
                }
                Hide::Always => {
                    win(p, 24.0);
                    bar(p, &c, r, place + 15.0 * (1.0 - v), 0.0, &here);
                    pointer(p, r.cx() + 20.0, r.bottom() - 26.0 + 20.0 * step(t, 0.0, 0.1) - 20.0 * step(t, 0.9, 1.0));
                }
            }
        }
        Scene::AppsOn(a) => {
            // Two screens. The colours are the apps, and a window of the last one is on the second.
            let cells = r.inset(8.0, 14.0).columns(2, 8.0);
            let col = [c.accent, c.good, c.warn];
            for (n, s) in cells.into_iter().enumerate() {
                p.fill(s, 6.0, here.window);
                p.fill(rect(s.x + 8.0, s.y + 8.0, s.w - 16.0, s.h - 26.0), 3.0, col[if n == 0 { 0 } else { 2 }].alpha(0.55));
                let list: &[usize] = match (a, n) {
                    (AppsOn::Everywhere, _) | (AppsOn::MainAndOwn, 0) => &[0, 1, 2],
                    (AppsOn::Own, 0) => &[0, 1],
                    _ => &[2],
                };
                let b = rect(s.cx() - 18.0, s.bottom() - 14.0, 36.0, 10.0);
                p.fill(b, 5.0, here.glass);
                for (x, i) in dots(b, list.len()).into_iter().zip(list) {
                    let hop = hump((t * 1.4 - *i as f32 * 0.2).clamp(0.0, 1.0)) * 3.0;
                    p.fill(rect(x - 2.2, b.cy() - 2.2 - hop, 4.4, 4.4), 1.3, col[*i]);
                }
            }
        }
        Scene::Badge(b) => {
            p.fill(r, q, c.well);
            let i = r.center(38.0, 38.0);
            // It comes with a small jump.
            let hop = hump((t * 2.0).min(1.0)) * 8.0;
            let i = i.offset(0.0, -hop);
            p.fill_gradient(i, 10.0, &[(0.0, c.accent), (1.0, c.accent.mix(Color::BLACK, 0.25))], false);
            p.circle(i.cx(), i.cy(), 8.0, Color::WHITE.alpha(0.9));
            if t == 0.0 || t > 0.3 {
                let n = if t == 0.0 { 3 } else { 1 + ((t - 0.3) * 4.2) as u32 };
                match b {
                    Badges::Count => mark(p, &c, &crate::state::Mark::Count(n.min(3)), i),
                    Badges::Dot => mark(p, &c, &crate::state::Mark::Dot, i),
                    Badges::Off => {}
                }
            }
            p.fill(rect(r.cx() - 2.5, r.bottom() - 12.0, 5.0, 5.0), 2.5, c.dim);
        }
        Scene::Start(m) => {
            let up = 1.0 - hump(t);
            let (dim, floor) = (here.faint, r.bottom() - 19.0);
            p.clip(rect(r.x, r.y, r.w, floor - r.y + 2.0));
            let rise = |a: Rect| a.offset(0.0, (1.0 - up) * (a.h + 6.0));
            match m {
                StartMenu::Windows => {
                    let a = rise(rect(r.cx() - 34.0, floor - 50.0, 68.0, 50.0));
                    p.fill(a, 6.0, here.glass);
                    p.fill(rect(a.x + 7.0, a.y + 6.0, a.w - 14.0, 5.0), 2.5, dim);
                    for i in 0..15 {
                        p.fill(rect(a.x + 9.0 + (i % 5) as f32 * 11.0, a.y + 16.0 + (i / 5) as f32 * 10.0, 6.0, 6.0), 1.6, [c.accent, c.good, c.warn, here.ink][i % 4]);
                    }
                }
                StartMenu::StartAllBack => {
                    let a = rise(rect(r.cx() - 42.0, floor - 52.0, 64.0, 52.0));
                    p.fill(a, 4.0, here.glass);
                    p.fill(rect(a.x + 38.0, a.y, a.w - 38.0, a.h), 4.0, here.title);
                    for i in 0..5 {
                        let y = a.y + 6.0 + i as f32 * 8.0;
                        p.fill(rect(a.x + 5.0, y, 5.0, 5.0), 1.2, [c.accent, c.good, c.warn, here.ink, c.accent][i]);
                        p.fill(rect(a.x + 13.0, y + 1.5, 20.0, 2.0), 1.0, dim);
                        p.fill(rect(a.x + 42.0, y + 1.5, 16.0, 2.0), 1.0, dim);
                    }
                }
                StartMenu::Smooth => {
                    let a = rise(rect(r.cx() - 40.0, floor - 48.0, 80.0, 48.0));
                    p.fill(a, 11.0, here.glass);
                    p.fill(rect(a.x + 9.0, a.y + 8.0, a.w - 18.0, 8.0), 4.0, dim);
                    for i in 0..4 {
                        p.fill(rect(a.x + 11.0 + i as f32 * 16.0, a.y + 23.0, 11.0, 11.0), 3.5, [c.accent, c.good, c.warn, here.ink][i]);
                    }
                }
            }
            p.unclip();
            bar(p, &c, r, r.bottom() - 15.0, 0.0, &here);
        }
    }
}

/// The part of the desktop with the bar, true to scale.
fn desk(p: &mut Painter, c: &Palette, r: Rect, l: &Look, ctx: Ctx, tone: &Tones) {
    let k = r.w / ctx.w;
    let (top, margin) = (l.0[0], l.0[8] * k);
    let h = 46.0 * k;
    // The bar is in the lower half of the picture, or in the upper one.
    let y = (r.bottom() - margin - h) * (1.0 - top) + (r.y + margin) * top;
    let strip = (h + margin * 2.0) * (1.0 - l.0[10]);
    let (from, to) = (r.y + strip * top, r.bottom() - strip * (1.0 - top));
    let w = r.inset(r.w * 0.0, 0.0);
    p.clip(r);
    window(p, rect(w.x + r.w * 0.16, from, r.w * 0.68, to - from), 8.0, tone);
    let hidden = l.0[12] * (h + margin) * 0.8;
    let y = y + hidden * (1.0 - 2.0 * top);
    for i in 0..3 {
        let (x, w) = (l.0[14 + i * 2] * k, l.0[15 + i * 2] * k);
        if w < 4.0 {
            continue;
        }
        let q = rect(r.x + x, y, w, h);
        island(p, c, q, l.0[1 + i], l, k);
        if i == 1 {
            let size = l.0[11] * k;
            let n = ((w - 4.0) / (42.0 * k)).floor().max(1.0) as usize;
            for j in 0..n {
                let x = q.cx() + (j as f32 - (n as f32 - 1.0) / 2.0) * 42.0 * k;
                p.fill(rect(x - size / 2.0, q.cy() - size / 2.0, size, size), size * 0.28, [c.accent, c.good, c.warn, tone.ink][j % 4]);
            }
        } else {
            let n = ((w / (90.0 * k)).round() as usize).clamp(1, 8);
            for a in q.inset(8.0 * k, 0.0).columns(n, 8.0 * k) {
                p.circle(a.x + 6.0 * k, a.cy(), 5.0 * k, c.accent.alpha(0.8));
                p.fill(rect(a.x + 16.0 * k, a.cy() - 1.2, (a.w - 20.0 * k).max(2.0), 2.4), 1.2, tone.ink.alpha(0.6));
            }
        }
    }
    p.unclip();
}

/// The islands as large as they are, with the space between them and below.
fn row(p: &mut Painter, st: &State, r: Rect, l: &Look, ctx: Ctx) {
    let c = st.pal;
    let (gap, margin) = (l.0[7], l.0[8]);
    let h = 46.0;
    let w = [168.0, 150.0, 152.0];
    let all = w.iter().sum::<f32>() + gap * 2.0;
    let top = l.0[0];
    let y = (r.bottom() - margin - h) * (1.0 - top) + (r.y + margin) * top;
    p.clip(r);
    // A panel above them, for its corners.
    let panel = rect(r.cx() + all / 2.0 - 196.0, y - 14.0 - 150.0 + 300.0 * top * 0.7, 196.0, 150.0);
    island(p, &c, panel, 28.0 * l.0[4] / 75.0, l, 1.0);
    let mut x = r.cx() - all / 2.0;
    for (i, w) in w.into_iter().enumerate() {
        let q = rect(x, y, w, h);
        island(p, &c, q, l.0[1 + i], l, 1.0);
        match i {
            0 => {
                p.ring(q.x + 26.0, q.cy(), 10.0, 2.4, 0.62, c.accent, c.track);
                p.text("62%", rect(q.x + 45.0, q.y, 50.0, h), Ui::style(13.0, 600, c.text, Align::Left));
                p.chart(rect(q.right() - 68.0, q.y + 14.0, 50.0, h - 28.0), &[0.2, 0.35, 0.3, 0.6, 0.45, 0.8, 0.5, 0.4], 1.6, c.accent, true);
            }
            1 => {
                for (j, col) in [c.accent, c.good, c.warn].into_iter().enumerate() {
                    let s = l.0[11];
                    let m = rect(q.x + 33.0 + j as f32 * 42.0 - s / 2.0, q.cy() - s / 2.0, s, s);
                    p.fill(m, s * 0.28, col);
                }
            }
            _ => p.text(&st.clock(smooth_core::date::minutes(st.now)), q, Ui::style(13.5, 600, c.text, Align::Center)),
        }
        x += w + gap;
    }
    p.unclip();
    let _ = ctx;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_movement_ends_where_it_began() {
        for f in [hump, visit] {
            assert!(f(0.0).abs() < 1e-5 && f(1.0).abs() < 1e-5 && f(0.5) > 0.99);
        }
    }
    #[test]
    fn a_look_glides_into_another() {
        let (a, b) = (Look([0.0; 20]), Look([2.0; 20]));
        assert_eq!((a.towards(&b, 0.0), a.towards(&b, 0.5), a.towards(&b, 7.0)), (a, Look([1.0; 20]), b));
    }
}
