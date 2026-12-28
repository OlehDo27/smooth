//! Start over the whole screen: a rail on the left, and groups of tiles or all apps next to it.
//! Typing turns it into the search of the small Start.
use super::start;
use crate::layout;
use crate::state::*;
use crate::ui::*;

use smooth_core::i18n::tr;
use smooth_core::tiles::{self, Extent, Placed, Size, Tile, COLUMN, SPAN, UNIT};
use smooth_core::{rect, Rect};

const RAIL: f32 = 46.0;
/// What a panel keeps free around everything.
const PAD: f32 = 12.0;
/// The grid begins a little to the right of the rail, so that the highlight of a tile fits.
const LEFT: f32 = 2.0;
const ROUND: f32 = 5.0;
/// All apps: a line, the letter above some of them, and how wide a column at least is.
const LINE: f32 = 44.0;
const LETTER: f32 = 46.0;
const NARROW: f32 = 270.0;

fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

/// What is left beside the rail: of the panel, or of the screen without the bar.
fn room(st: &State, ctx: Ctx) -> Rect {
    if st.cfg.tiles.extent != Extent::Full {
        let (w, h) = board(st, ctx);
        let mut a = rect(0.0, 0.0, w, h).inset(PAD, PAD);
        a.cut_left(RAIL);
        return a;
    }
    let edge = st.cfg.bar.edge;
    let mut a = layout::beside(edge, rect(0.0, 0.0, ctx.w, ctx.h), layout::strip(edge) + 2.0);
    a.cut_left(RAIL);
    a.cut_right(8.0);
    a
}
/// How much of it the groups can use.
pub fn width(st: &State, ctx: Ctx) -> f32 {
    room(st, ctx).w - LEFT
}
/// A point of the scrolled part as a point of the groups.
pub fn on_grid(x: f32, y: f32) -> (f32, f32) {
    (x - LEFT, y)
}

pub fn draw(ui: &mut Ui) {
    let (st, ctx) = (ui.st, ui.ctx);
    let a = room(st, ctx);
    if searching(st) {
        let (w, h) = start::size(st, ctx);
        let r = rect(((ctx.w - w) / 2.0).round(), a.y + (a.h * 0.12).min((a.h - h).max(0.0) / 2.0).round(), w, h.min(a.h));
        ui.p.fill(r, 24.0, ui.c.card);
        start::search(ui, r);
    } else {
        let h = if st.every { all(st, a.w).1 } else { st.tiles().arrange(width(st, ctx)).1 };
        ui.out.body = Some((a, h + 28.0));
    }
    rail(ui, rect(a.x - RAIL, a.y, RAIL, a.h));
}

/// The panel: as wide as its columns, or as the search while something is typed.
pub fn board(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        return start::size(st, ctx);
    }
    let (columns, h) = st.cfg.tiles.extent.panel(ctx.w).unwrap_or((1, 600.0));
    let w = (columns - 1) as f32 * COLUMN + SPAN as f32 * UNIT + LEFT + RAIL + 2.0 * PAD;
    (w.min(ctx.w - 24.0), h.min(ctx.h - 90.0))
}
pub fn draw_board(ui: &mut Ui) {
    let (st, ctx) = (ui.st, ui.ctx);
    if searching(st) {
        start::search(ui, ui.p.area());
        return;
    }
    let a = room(st, ctx);
    let h = if st.every { all(st, a.w).1 } else { st.tiles().arrange(width(st, ctx)).1 };
    ui.out.body = Some((a, h + 12.0));
    rail(ui, rect(a.x - RAIL, a.y, RAIL, a.h));
}

fn rail(ui: &mut Ui, mut a: Rect) {
    let every = ui.st.every;
    let key = |ui: &mut Ui, r: Rect, glyph: char, name: &str, act: Act, on: bool| {
        let q = r.center(38.0, 38.0);
        ui.p.icon(glyph, q, 16.0, if on { ui.c.text } else { ui.c.text.alpha(0.82) });
        if on {
            ui.p.fill(rect(r.x, r.cy() - 11.0, 3.0, 22.0), 1.5, ui.c.text);
        }
        ui.spot(q, name, ROUND, act).tip = Some(name.into());
    };
    a.cut_top(12.0);
    key(ui, a.cut_top(46.0), g::TILES, tr("Pinned"), Act::Every(false), !every);
    key(ui, a.cut_top(46.0), g::APPS, tr("All apps"), Act::Every(true), every);
    a.cut_bottom(4.0);
    let go = |s: &str| Act::Url(s.into());
    let places = [
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::RUN, tr("Run…"), go("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}")),
        (g::SETTINGS, tr("Windows settings"), go("ms-settings:")),
        (g::PANEL, tr("Control Panel"), go("control.exe")),
        (g::MINE, tr("Personal folder"), go("shell:Profile")),
        (g::PICTURE, tr("Pictures"), go("shell:My Pictures")),
        (g::MUSIC, tr("Music"), go("shell:My Music")),
        (g::DOWNLOAD, tr("Downloads"), go("shell:Downloads")),
        (g::FILE, tr("Documents"), go("shell:Personal")),
        (g::PERSON, tr("Account settings"), go("ms-settings:yourinfo")),
    ];
    for (glyph, name, act) in places {
        if a.h < 46.0 {
            break;
        }
        key(ui, a.cut_bottom(46.0), glyph, name, act, false);
    }
}

pub fn body(ui: &mut Ui) {
    if ui.st.every {
        return every(ui);
    }
    let st = ui.st;
    let t = st.tiles();
    for p in t.arrange(width(st, ui.ctx)).0 {
        let p = Placed { head: p.head.offset(LEFT, 0.0), grid: p.grid.offset(LEFT, 0.0), ..p };
        let group = &t.groups[p.group];
        head(ui, &p, &group.name);
        for (i, tile) in group.tiles.iter().enumerate() {
            let held = st.moving.as_ref().is_some_and(|m| m.group == p.group && m.tile.is_none_or(|t| t == i));
            draw_tile(ui, tiles::place(p.grid, tile), tile, group.names, (p.group, i), held);
        }
    }
}

fn head(ui: &mut Ui, p: &Placed, name: &str) {
    let r = rect(p.head.x - 4.0, p.head.bottom() - 32.0, p.head.w + 4.0, 27.0);
    if ui.st.renaming == Some(p.group) {
        return ui.field(r.inset(0.0, -1.0), Field::Group, tr("Name of the group"), None, 13.0);
    }
    let s = ui.spot(r, if name.is_empty() { tr("Name the group") } else { name }, ROUND, Act::Rename(p.group));
    s.alt = Act::Open(What::Menu(Menu::Group(p.group)));
    s.drag = Some(format!("g{}", p.group));
    ui.text(name, r.inset(4.0, 0.0), 13.0, 600, ui.c.text);
}

fn draw_tile(ui: &mut Ui, r: Rect, t: &Tile, names: bool, (g, i): (usize, usize), held: bool) {
    let (st, c) = (ui.st, ui.c);
    let name = st.app_name(&t.app);
    let named = names && t.size != Size::Small;
    if held {
        // Its picture is on the pointer; this is where it goes.
        ui.p.stroke(r.inset(1.0, 1.0), ROUND, 2.0, c.accent);
    } else {
        ui.p.fill(r, ROUND, c.tile);
    }
    let s = ui.spot(r, &name, ROUND, Act::Launch(t.app.clone()));
    s.alt = Act::Open(What::Menu(Menu::Tile(g, i)));
    s.drag = Some(format!("t{g}.{i}"));
    s.tip = (!named).then(|| name.clone());
    let (side, up) = match t.size {
        Size::Small => (42.0, 0.0),
        Size::Large => (132.0, if named { 6.0 } else { 0.0 }),
        _ if named => (80.0, 6.0),
        _ => (86.0, 0.0),
    };
    let q = rect(r.x, r.y - up, r.w, r.h).center(side, side);
    if ui.p.sees(q) {
        match st.icon(&st.tile_icon(&t.app)) {
            Some(b) => ui.p.image_fit(&b, q, if held { 0.35 } else { 1.0 }),
            None => letter(ui.p, &c, &name, q.center(side * 0.8, side * 0.8)),
        }
    }
    if named {
        ui.text(&name, rect(r.x + 8.0, r.bottom() - 22.0, r.w - 14.0, 18.0), 12.0, 400, c.text);
    }
}

enum Entry<'a> {
    Letter(char),
    App(&'a str, &'a str),
}
/// Under which letter a name stands.
fn letter_of(name: &str) -> char {
    name.chars().next().filter(|c| c.is_alphabetic()).and_then(|c| c.to_uppercase().next()).unwrap_or('#')
}
fn all(st: &State, w: f32) -> (Vec<(Rect, Entry<'_>)>, f32) {
    let mut v: Vec<(char, String, &str, &str)> = st.apps.iter().map(|a| (letter_of(&a.name), a.name.to_lowercase(), a.id.as_str(), a.name.as_str())).collect();
    v.sort();
    let cols = (w / NARROW).floor().max(1.0);
    let wide = ((w - 16.0) / cols).floor();
    let (mut out, mut y, mut col, mut now) = (vec![], 0.0, 0.0, None);
    for (l, _, id, name) in v {
        if now != Some(l) {
            y += if col > 0.0 { LINE } else { 0.0 };
            out.push((rect(LEFT, y, w, LETTER), Entry::Letter(l)));
            (y, col, now) = (y + LETTER, 0.0, Some(l));
        } else if col >= cols {
            (y, col) = (y + LINE, 0.0);
        }
        out.push((rect(LEFT + col * wide, y, wide - 4.0, LINE - 4.0), Entry::App(id, name)));
        col += 1.0;
    }
    (out, y + LINE)
}
fn every(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let w = ui.p.area().w;
    for (r, e) in all(st, w).0 {
        match e {
            Entry::Letter(l) => ui.text(&l.to_string(), rect(r.x + 8.0, r.y + 14.0, 40.0, 26.0), 15.0, 600, c.dim),
            Entry::App(id, name) => {
                ui.spot(r, name, ROUND, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
                let key = st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
                ui.picture(&IconRef::App(key.into()), rect(r.x + 8.0, r.cy() - 14.0, 28.0, 28.0));
                ui.text(name, rect(r.x + 48.0, r.y, r.w - 54.0, r.h), 13.0, 400, c.text);
            }
        }
    }
}

/// The bar stays above Start, so this is all of the screen.
pub fn size(ctx: Ctx) -> (f32, f32) {
    (ctx.w, ctx.h)
}
