//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island, FILL};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// How thick the strip is that is kept free for the bar.
pub fn strip(e: Edge) -> f32 {
    thick(e) + MARGIN * 2.0 - 4.0
}
fn thick(e: Edge) -> f32 {
    if e.upright() {
        bar::T
    } else {
        bar::PILL_H
    }
}
/// The empty rest of the screen starts here: `a` without the strip at the edge.
pub fn beside(e: Edge, mut a: Rect, strip: f32) -> Rect {
    match e {
        Edge::Bottom => a.cut_bottom(strip),
        Edge::Top => a.cut_top(strip),
        Edge::Left => a.cut_left(strip),
        Edge::Right => a.cut_right(strip),
    };
    a
}
/// From where to where something reaches along the bar.
pub fn along(e: Edge, r: Rect) -> (f32, f32) {
    if e.upright() {
        (r.y, r.bottom())
    } else {
        (r.x, r.right())
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let (order, edge) = (&st.cfg.bar.order, st.cfg.bar.edge);
    let up = edge.upright();
    let length = if up { ctx.h } else { ctx.w };
    let size = |ctx: Ctx, i: Island| {
        let s = bar::size(st, sh, ctx, i);
        if up {
            s.1
        } else {
            s.0
        }
    };
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { size(*ctx, *i) }, fill: st.cfg.bar.space(*i) == Some(FILL) }).collect();
    // The apps take what the others leave.
    let sections = st.sections();
    let n = sections.iter().map(|s| s.1.len()).sum();
    let start = if st.cfg.bar.start_button { bar::SLOT } else { 0.0 };
    let least = 10.0 + start + sections.len().saturating_sub(1) as f32 * bar::DIVIDER;
    if n == 0 && start == 0.0 {
        items.retain(|i| i.kind != Island::Apps);
    }
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let room = length - MARGIN * 2.0 - others;
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: spaces are the first to go. Apps matter more than the widgets, and of these the
        // furthest from the pill goes first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| (i.kind.space().is_some(), far(i))).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = size(*ctx, Island::Apps);
    }
    if up {
        return stand(st, sh, *ctx, &row(&items, length, GAP, MARGIN), grown);
    }
    let mut placed = row(&items, ctx.w, GAP, MARGIN);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::size(st, sh, *ctx, Island::Pill).1,
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// A standing bar. What opens goes beside it, so the others stay where they are.
fn stand(st: &State, sh: &Shared, ctx: Ctx, row: &[Placed<Island>], grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let left = st.cfg.bar.edge == Edge::Left;
    let at = |from: f32, w: f32| if left { from } else { ctx.w - from - w };
    let place = |p: &Placed<Island>| {
        let r = match grown {
            Some((i, s)) if i == p.kind => {
                let y = p.x + p.w / 2.0 - s.1 / 2.0;
                rect(at(MARGIN + bar::T + GAP, s.0), y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)).round(), s.0, s.1)
            }
            // The pill may have something to say that needs more width.
            _ if p.kind == Island::Pill => {
                let w = bar::size(st, sh, ctx, Island::Pill).0;
                rect(at(MARGIN, w), p.x, w, p.w)
            }
            _ => rect(at(MARGIN, bar::T), p.x, bar::T, p.w),
        };
        (p.kind, r)
    };
    row.iter().map(place).collect()
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let edge = st.cfg.bar.edge;
    if edge.upright() {
        let near = MARGIN + bar::T - 3.0;
        let x = if edge == Edge::Left { from.right().max(near) + gap } else { from.x.min(ctx.w - near) - gap - s.0 };
        let y = (from.cy() - s.1 / 2.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN));
        return rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), y, s.0, s.1);
    }
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let edge = st.cfg.bar.edge;
    let rest = beside(edge, rect(0.0, 0.0, ctx.w, ctx.h), strip(edge));
    let (nx, ny) = (x.clamp(rest.x, rest.right()), y.clamp(rest.y, rest.bottom()));
    if (nx, ny) != (x, y) {
        return above(st, ctx, rect(nx, ny, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn a_category_is_there_while_something_in_it_is_open() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let task = |id: &str, open: bool| smooth_core::tasks::Task { id: id.into(), windows: if open { vec![id.len() as isize] } else { vec![] }, pinned: true };
        st.cfg.bar.start_button = false;
        st.cfg.bar.put("chat", Some(0));
        st.cfg.bar.put("mail", Some(0));
        st.cfg.bar.put("agent", Some(1));
        let row = |st: &State| st.sections().iter().map(|s| (s.0, s.1.iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
        let width = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().find(|x| x.0 == Island::Apps).map(|x| x.1.w);
        st.tasks = vec![task("agent", false), task("files", true), task("chat", true), task("mail", false)];
        assert_eq!(row(&st), [(Some(0), "chat mail".into()), (None, "files".into())]);
        assert_eq!(width(&st, &mut ctx), Some(10.0 + 3.0 * bar::SLOT + bar::DIVIDER));
        // The line is between the two: what is left of it is the first, what is right of it the second.
        let line = 5.0 + 2.0 * bar::SLOT + bar::DIVIDER / 2.0;
        assert_eq!([0.0, line - 1.0, line + 1.0, 900.0].map(|x| bar::category_at(&st, ctx, x)), [Some(Some(0)), Some(Some(0)), Some(None), Some(None)]);
        // The last one of a category is on its way out: it can still go back.
        st.left = Some(Some(1));
        assert_eq!(row(&st)[1], (Some(1), "agent".into()));
        st.cfg.bar.put("agent", None);
        assert_eq!(row(&st)[1], (Some(1), String::new()));
        assert_eq!(width(&st, &mut ctx), Some(10.0 + 4.0 * bar::SLOT + 2.0 * bar::DIVIDER));
        assert_eq!(bar::category_at(&st, ctx, line + bar::DIVIDER / 2.0 + 1.0), Some(Some(1)));
        // Out of every category, even if all the others are in one.
        st.cfg.bar.put("files", Some(0));
        st.cfg.bar.put("agent", Some(1));
        assert_eq!(row(&st).last(), Some(&(None, String::new())));
        assert_eq!(bar::category_at(&st, ctx, 900.0), Some(None));
        st.left = None;
        assert_eq!(row(&st).len(), 1);
        // Without the button and without apps there is nothing left.
        st.tasks.clear();
        assert_eq!(width(&st, &mut ctx), None);
        st.cfg.bar.start_button = true;
        assert!(width(&st, &mut ctx).is_some());
        // Too many for the screen: nothing sticks out.
        st.tasks = (0..60).map(|n| task(&format!("app{n}"), true)).collect();
        (0..60).for_each(|n| st.cfg.bar.put(&format!("app{n}"), (n % 5 < 4).then_some(n % 5)));
        for start in [true, false] {
            st.cfg.bar.start_button = start;
            for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0)] {
                let (mut ctx, _) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, None);
                assert!(v.iter().all(|(_, r)| r.x >= 0.0 && r.right() <= w), "{v:?} on {w}");
            }
        }
    }
    #[test]
    fn a_standing_bar_stays_at_its_edge() {
        let sh = shared();
        for edge in [Edge::Left, Edge::Right] {
            for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
                for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                    let (mut ctx, mut st) = screen(w, h);
                    st.cfg.bar.edge = edge;
                    let v = islands(&st, &sh, &mut ctx, grown);
                    assert!(v.iter().any(|i| i.0 == Island::Apps));
                    for (i, r) in &v {
                        assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                        if grown.is_none_or(|g| g.0 != *i) {
                            let gap = if edge == Edge::Left { r.x } else { w - r.right() };
                            assert_eq!((gap, r.w), (MARGIN, bar::T), "{i:?}");
                        }
                    }
                    let mut rest: Vec<_> = v.iter().filter(|i| grown.is_none_or(|g| g.0 != i.0)).map(|i| i.1).collect();
                    rest.sort_by(|a, b| a.y.total_cmp(&b.y));
                    assert!(rest.windows(2).all(|p| p[1].y >= p[0].bottom() + GAP - 0.01), "{rest:?}");
                }
                let (ctx, mut st) = screen(w, h);
                st.cfg.bar.edge = edge;
                for y in [0.0, 400.0, h] {
                    let r = above(&st, ctx, rect(if edge == Edge::Left { 10.0 } else { w - 50.0 }, y, 40.0, 40.0), (400.0, 600.0), 10.0);
                    assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h);
                    assert!(if edge == Edge::Left { r.x > 50.0 } else { r.right() < w - 50.0 });
                }
            }
        }
    }
    #[test]
    fn a_space_that_fills_pushes_to_both_ends() {
        let sh = shared();
        for edge in Edge::ALL {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = *edge;
            st.cfg.bar.order = vec![Island::Status, Island::Pill, Island::Apps];
            assert!(st.cfg.bar.add_space(Island::Pill));
            st.cfg.bar.set_space(Island::Space1, 100);
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!(along(*edge, v[3].1).0 - along(*edge, v[1].1).1, 100.0, "{edge:?}");
            st.cfg.bar.set_space(Island::Space1, FILL);
            let v = islands(&st, &sh, &mut ctx, None);
            let length = if edge.upright() { 1080.0 } else { 1920.0 };
            assert_eq!(along(*edge, v[0].1).0, MARGIN);
            assert!((length - MARGIN - along(*edge, v[3].1).1).abs() <= 1.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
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
