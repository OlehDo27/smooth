//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
    /// It takes a share of the room that is left, on top of `w`.
    pub fill: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole. If any of them fills, the row goes from `margin` to `margin`.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let mut items: Vec<_> = items.iter().map(|i| Item { ..*i }).collect();
    let total = |v: &[Item<K>]| v.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let share = ((width - 2.0 * margin - total(&items)) / items.iter().filter(|i| i.fill).count().max(1) as f32).floor().max(0.0);
    items.iter_mut().filter(|i| i.fill).for_each(|i| i.w += share);
    let mut x = ((width - total(&items)) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

/// Which place among others of these widths is the nearest for something that would like to begin at `start`.
pub fn place_among(widths: &[f32], start: f32) -> usize {
    let mut at = 0.0;
    let mut best = (start.abs(), 0);
    for (n, w) in widths.iter().enumerate() {
        at += w;
        let off = (start - at).abs();
        if off < best.0 {
            best = (off, n + 1);
        }
    }
    best.1
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where something floats on a screen of size `all`: `share` of the way along the room that is left, at
/// least `margin` from every edge.
pub fn float(share: (f32, f32), size: (f32, f32), all: (f32, f32), margin: f32) -> (f32, f32) {
    let at = |s: f32, size: f32, all: f32| (margin + s * (all - size - 2.0 * margin).max(0.0)).round();
    (at(share.0, size.0, all.0), at(share.1, size.1, all.1))
}
/// The other way round: which share a place is.
pub fn share(at: (f32, f32), size: (f32, f32), all: (f32, f32), margin: f32) -> (f32, f32) {
    let of = |at: f32, size: f32, all: f32| ((at - margin) / (all - size - 2.0 * margin).max(1.0)).clamp(0.0, 1.0);
    (of(at.0, size.0, all.0), of(at.1, size.1, all.1))
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Where the buttons in the upper right corner of windows can be seen. `windows` go from front to back,
/// `size` is that of the buttons of one.
pub fn window_buttons(windows: &[Rect], size: (f32, f32)) -> Vec<Rect> {
    let of = |r: &Rect| rect(r.right() - size.0, r.y, size.0, size.1);
    let seen = |n: usize, b: &Rect| !windows[..n].iter().any(|w| w.contains(b.cx(), b.cy()));
    windows.iter().enumerate().filter(|(_, r)| r.w > size.0 && r.h > size.1).map(|(n, r)| (n, of(r))).filter(|(n, b)| seen(*n, b)).map(|(_, b)| b).collect()
}
/// The nearest place to `x` for something `w` wide between `from` and `to` that covers none of the
/// `taken` stretches, or `x` when there is no room at all.
pub fn clear_of(x: f32, w: f32, (from, to): (f32, f32), taken: &[(f32, f32)]) -> f32 {
    let free = |x: f32| x >= from && x + w <= to && !taken.iter().any(|t| x < t.1 && x + w > t.0);
    let beside = taken.iter().flat_map(|t| [t.0 - w, t.1]);
    [x].into_iter().chain(beside).filter(|x| free(*x)).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs())).unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_buttons_that_can_be_seen() {
        let (whole, left, right) = (rect(0.0, 0.0, 1920.0, 1040.0), rect(0.0, 0.0, 960.0, 1040.0), rect(960.0, 0.0, 960.0, 1040.0));
        let size = (150.0, 40.0);
        assert_eq!(window_buttons(&[left, right], size), [rect(810.0, 0.0, 150.0, 40.0), rect(1770.0, 0.0, 150.0, 40.0)]);
        assert_eq!(window_buttons(&[whole, left], size), [rect(1770.0, 0.0, 150.0, 40.0)], "what is behind does not count");
        assert_eq!(window_buttons(&[rect(0.0, 0.0, 100.0, 500.0)], size), []);
    }
    #[test]
    fn goes_beside_what_is_taken() {
        let all = (8.0, 1912.0);
        assert_eq!(clear_of(900.0, 120.0, all, &[(1770.0, 1920.0)]), 900.0);
        assert_eq!(clear_of(900.0, 120.0, all, &[(810.0, 960.0), (1770.0, 1920.0)]), 960.0);
        assert_eq!(clear_of(1700.0, 120.0, all, &[(1770.0, 1920.0)]), 1650.0);
        assert_eq!(clear_of(900.0, 120.0, all, &[(0.0, 1920.0)]), 900.0);
    }
    #[test]
    fn a_whole_group_goes_where_it_begins() {
        let w = [100.0, 40.0, 200.0];
        assert_eq!([-50.0, 49.0, 51.0, 119.0, 121.0, 239.0, 241.0, 900.0].map(|x| place_among(&w, x)), [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(place_among(&[], 30.0), 0);
    }
    #[test]
    fn what_floats_stays_on_the_screen() {
        let (size, all) = ((120.0, 50.0), (1920.0, 1080.0));
        assert_eq!(float((1.0, 0.0), size, all, 12.0), (1788.0, 12.0));
        assert_eq!(float(share((700.0, 300.0), size, all, 12.0), size, all, 12.0), (700.0, 300.0));
        assert_eq!(share((-50.0, 5000.0), size, all, 12.0), (0.0, 1.0));
        // The same corner on another screen.
        assert_eq!(float((1.0, 1.0), size, (1280.0, 720.0), 12.0), (1148.0, 658.0));
        assert_eq!(float((1.0, 1.0), (300.0, 50.0), (200.0, 40.0), 12.0), (12.0, 12.0));
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w, fill: false }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn what_fills_pushes_the_others_to_the_edges() {
        let fill = |k| Item { kind: k, w: 8.0, fill: true };
        let p = row(&[it('s', 200.0), fill('1'), it('p', 200.0), fill('2'), it('a', 300.0)], 1920.0, 8.0, 8.0);
        assert!(even(&p));
        assert_eq!((p[0].x, p[1].w), (8.0, p[3].w));
        assert!((p[4].x + p[4].w - 1912.0).abs() <= 1.0, "{p:?}");
        // Without room it is as small as it can be.
        let p = row(&[it('s', 500.0), fill('1'), it('a', 480.0)], 1000.0, 8.0, 8.0);
        assert_eq!(p[1].w, 8.0);
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
}
