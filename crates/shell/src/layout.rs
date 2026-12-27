//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, three};
use smooth_core::{rect, Rect};

/// Between panels and the edges of the screen.
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    bar::PILL_H + st.cfg.bar.margin * 2.0 - 4.0
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps` and `ctx.parts`.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Rect)> {
    let right = bar::size(st, sh, *ctx, Island::Status).0;
    let n = st.tasks_on(ctx.monitor).len();
    let (space, side) = (st.cfg.bar.gap, st.cfg.bar.margin);
    ctx.parts = st.left.widgets.len();
    // The apps take what the others leave. When it is too tight they matter more than what is on the left, and the last parts go first.
    let left = loop {
        let left = bar::size(st, sh, *ctx, Island::Pill).0;
        let others = right + space + if left > 0.0 { left + space } else { 0.0 };
        let (least, room) = (10.0 + bar::SLOT, ctx.w - side * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least || ctx.parts == 0 {
            break left;
        }
        ctx.parts -= 1;
    };
    let w = [left, bar::size(st, sh, *ctx, Island::Apps).0, right];
    let x = three(w, ctx.w, space, side, st.cfg.bar.stick);
    let place = |i: usize, kind: Island| {
        let h = if kind == Island::Pill { bar::pill_height(st) } else { bar::H };
        (kind, rect(x[i], if st.cfg.bar.edge == Edge::Bottom { ctx.h - side - h } else { side }, w[i], h))
    };
    let all = [place(0, Island::Pill), place(1, Island::Apps), place(2, Island::Status)];
    all.into_iter().filter(|i| i.1.w > 0.0).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = st.cfg.bar.margin + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// The same, for a panel that begins or ends where its island does, as those in the corner of Windows.
pub fn corner(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let r = popover(st, ctx, from, size);
    let x = if from.cx() < ctx.w / 2.0 { from.x } else { from.right() - r.w };
    rect(x.clamp(MARGIN, (ctx.w - r.w - MARGIN).max(MARGIN)), r.y, r.w, r.h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let edge = st.cfg.bar.margin;
    let bottom = ctx.h - edge - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(edge + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (bottom, strip) = (st.cfg.bar.edge == Edge::Bottom, strip(st));
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// In the middle, or where it was taken, but never out of reach.
pub fn placed(ctx: Ctx, s: (f32, f32), at: Option<(f32, f32)>) -> Rect {
    let Some((x, y)) = at else { return middle(ctx, s) };
    // Enough of its top stays on the screen to take it back.
    rect(x.clamp(120.0 - s.0, (ctx.w - 120.0).max(0.0)).round(), y.clamp(0.0, (ctx.h - 60.0).max(0.0)).round(), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    use smooth_core::widgets::{Kind, Widget};
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, parts: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn the_tray_takes_space_for_pins_and_one_arrow() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let width = |st: &State| bar::size(st, &sh, ctx, Island::Status).0;
        let none = width(&st);
        for i in 0..30 {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:chat:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
        }
        let arrow = width(&st);
        assert!(arrow > none && arrow < none + 45.0, "however many there are");
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!((width(&st), st.tray_pinned().collect::<Vec<_>>(), st.tray_behind().count()), (arrow + bar::TRAY, vec![1], 29));
        st.tray[1].hidden = true;
        assert_eq!(width(&st), arrow);
        st.tray.truncate(1);
        st.cfg.bar.toggle_tray_pin("app:chat:0");
        assert_eq!(st.tray_behind().count(), 0);
        assert_eq!(width(&st), none + bar::TRAY, "nothing is behind the arrow, so there is none");
    }
    #[test]
    fn panels_open_above_the_island_they_belong_to() {
        let sh = shared();
        let (mut ctx, mut st) = screen(2560.0, 1440.0);
        for stick in [false, true] {
            st.cfg.bar.stick = stick;
            let row = islands(&st, &sh, &mut ctx);
            assert_eq!(row.iter().map(|i| i.0).collect::<Vec<_>>(), [Island::Pill, Island::Apps, Island::Status]);
            assert_eq!((row[0].1.x == MARGIN, row[2].1.right() > ctx.w - MARGIN - 1.0), (stick, stick));
            let (left, right) = (corner(&st, ctx, row[0].1, (456.0, 700.0)), corner(&st, ctx, row[2].1, (456.0, 700.0)));
            assert_eq!((left.x, right.right(), right.w, right.h), (row[0].1.x, row[2].1.right(), 456.0, 700.0));
            assert!(right.bottom() < row[2].1.y);
        }
        // At the very edge it still is all on the screen.
        assert!(corner(&st, ctx, rect(5.0, 1300.0, 60.0, 46.0), (456.0, 700.0)).x >= MARGIN);
    }
    #[test]
    fn the_left_island_goes_when_there_is_nothing_on_it() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.left.widgets.clear();
        assert_eq!(islands(&st, &sh, &mut ctx).len(), 2);
        // But not when there is something to say.
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        assert_eq!(islands(&st, &sh, &mut ctx).len(), 3);
    }

    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.left.widgets = Kind::ALL.iter().map(|k| Widget::new(*k)).collect();
        for (w, stick) in [(2560.0, false), (1920.0, true), (1366.0, false), (1080.0, true), (800.0, false)] {
            st.cfg.bar.stick = stick;
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx);
            for must in [Island::Apps, Island::Status] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            for p in v.windows(2) {
                assert!(p[0].1.right() + st.cfg.bar.gap <= p[1].1.x + 0.5, "{v:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN - 1.0 && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn space_around_the_islands_is_up_to_the_user() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        for (gap, margin) in [(0.0, 0.0), (40.0, 24.0)] {
            (st.cfg.bar.gap, st.cfg.bar.margin, st.cfg.bar.stick) = (gap, margin, false);
            let v = islands(&st, &sh, &mut ctx);
            assert_eq!((v[1].1.x - v[0].1.right(), ctx.h - v[0].1.bottom()), (gap, margin));
            assert_eq!(strip(&st), 42.0 + margin * 2.0);
            assert!(popover(&st, ctx, v[2].1, (456.0, 700.0)).bottom() < v[2].1.y);
        }
    }
    #[test]
    fn the_settings_can_be_taken_back_from_everywhere() {
        let ctx = screen(1366.0, 768.0).0;
        assert_eq!(placed(ctx, (900.0, 600.0), None), middle(ctx, (900.0, 600.0)));
        for at in [(-5000.0, -5000.0), (5000.0, 5000.0)] {
            let r = placed(ctx, (900.0, 600.0), Some(at));
            assert!(r.right() >= 120.0 && r.x <= ctx.w - 120.0 && r.y >= 0.0 && r.y <= ctx.h - 60.0, "{r:?}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
