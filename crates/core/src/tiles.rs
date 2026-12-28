//! Tiles over the whole screen, the way Windows 10 had them: groups in columns, and in every group
//! tiles of four sizes on a grid. Here is where they go and what happens when one is moved.
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};

/// How many small tiles a group is wide.
pub const SPAN: u8 = 6;
/// One step of the grid, and the part of it that stays empty.
pub const UNIT: f32 = 64.0;
pub const GAP: f32 = 4.0;
/// The line with the name of a group, down to its first tile.
pub const HEAD: f32 = 55.0;
/// From one column of groups to the next.
pub const COLUMN: f32 = SPAN as f32 * UNIT + 12.0;
/// More columns than any screen has room for.
const MOST: u8 = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Size {
    Small,
    #[default]
    Medium,
    Wide,
    Large,
}
impl Size {
    pub const ALL: [Size; 4] = [Size::Small, Size::Medium, Size::Wide, Size::Large];
    /// Columns and rows of the grid it takes.
    pub fn cells(self) -> (u8, u8) {
        match self {
            Size::Small => (1, 1),
            Size::Medium => (2, 2),
            Size::Wide => (4, 2),
            Size::Large => (4, 4),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub app: String,
    pub size: Size,
    pub x: u8,
    pub y: u8,
}
impl Tile {
    fn meets(&self, o: &Tile) -> bool {
        let ((w, h), (ow, oh)) = (self.size.cells(), o.size.cells());
        self.x < o.x + ow && o.x < self.x + w && self.y < o.y + oh && o.y < self.y + h
    }
    fn end(&self) -> u8 {
        self.y + self.size.cells().1
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    /// Counted from the left.
    pub column: u8,
    /// Write the names of the apps on the tiles.
    pub names: bool,
    pub tiles: Vec<Tile>,
}
impl Default for Group {
    fn default() -> Self {
        Group { name: String::new(), column: 0, names: true, tiles: vec![] }
    }
}
impl Group {
    pub fn rows(&self) -> u8 {
        self.tiles.iter().map(Tile::end).max().unwrap_or(0)
    }
    /// The first place, row by row, where a tile of that size fits.
    fn room(&self, size: Size) -> (u8, u8) {
        let (w, _) = size.cells();
        for y in 0..=self.rows() {
            for x in 0..=SPAN - w {
                let t = Tile { size, x, y, ..Default::default() };
                if !self.tiles.iter().any(|o| o.meets(&t)) {
                    return (x, y);
                }
            }
        }
        (0, self.rows())
    }
    /// Tile `first` stays where it is, whatever it lies on moves down, and rows left empty close up.
    fn settle(&mut self, first: Option<usize>) {
        for t in &mut self.tiles {
            t.x = t.x.min(SPAN - t.size.cells().0);
            t.y = t.y.min(100);
        }
        let mut order: Vec<usize> = (0..self.tiles.len()).collect();
        order.sort_by_key(|i| (Some(*i) != first, self.tiles[*i].y, self.tiles[*i].x));
        let mut done: Vec<usize> = vec![];
        for i in order {
            while let Some(y) = done.iter().filter(|o| self.tiles[**o].meets(&self.tiles[i])).map(|o| self.tiles[*o].end()).max() {
                self.tiles[i].y = y;
            }
            done.push(i);
        }
        let mut y = 0;
        while y < self.rows() {
            if self.tiles.iter().any(|t| t.y <= y && y < t.end()) {
                y += 1;
            } else {
                self.tiles.iter_mut().filter(|t| t.y > y).for_each(|t| t.y -= 1);
            }
        }
    }
}

/// How much of the screen the tiles take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Extent {
    #[default]
    Full,
    /// A panel with as many columns as fit well, three at most.
    Large,
    /// A panel with one column.
    Small,
}
impl Extent {
    /// How many columns, and how tall the panel is; `None` for all of the screen.
    pub fn panel(self, width: f32) -> Option<(u8, f32)> {
        match self {
            Extent::Full => None,
            Extent::Large => Some((((width * 0.72 / COLUMN) as u8).clamp(1, 3), 760.0)),
            Extent::Small => Some((1, 600.0)),
        }
    }
}

/// Where something that is being moved would go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// To that place on the grid of a group.
    Cell { group: usize, x: u8, y: u8 },
    /// Between the groups of a column: before the one that is `at`-th there.
    Between { column: u8, at: usize },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tiles {
    /// Start shows tiles instead of a list of what is pinned.
    pub on: bool,
    pub extent: Extent,
    pub groups: Vec<Group>,
}

/// A group on the screen: its number, the line with its name, and its grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub group: usize,
    pub head: Rect,
    pub grid: Rect,
}

/// The place of a tile on a grid that starts at `grid`.
pub fn place(grid: Rect, t: &Tile) -> Rect {
    let (w, h) = t.size.cells();
    rect(grid.x + t.x as f32 * UNIT, grid.y + t.y as f32 * UNIT, w as f32 * UNIT - GAP, h as f32 * UNIT - GAP)
}

impl Tiles {
    pub fn repair(&mut self) {
        for g in &mut self.groups {
            g.column = g.column.min(MOST - 1);
            g.tiles.retain(|t| !t.app.is_empty());
            g.settle(None);
        }
        self.groups.retain(|g| !g.tiles.is_empty());
    }
    pub fn has(&self, app: &str) -> bool {
        self.groups.iter().any(|g| g.tiles.iter().any(|t| t.app == app))
    }
    pub fn apps(&self) -> impl Iterator<Item = &str> {
        self.groups.iter().flat_map(|g| g.tiles.iter().map(|t| t.app.as_str()))
    }
    /// A new tile goes to the last group.
    pub fn pin(&mut self, app: &str) {
        if self.has(app) {
            return;
        }
        if self.groups.is_empty() {
            self.groups.push(Group::default());
        }
        let g = self.groups.last_mut().unwrap();
        let (x, y) = g.room(Size::Medium);
        g.tiles.push(Tile { app: app.into(), size: Size::Medium, x, y });
    }
    pub fn unpin(&mut self, app: &str) {
        self.groups.iter_mut().for_each(|g| g.tiles.retain(|t| t.app != app));
        self.repair();
    }
    pub fn remove(&mut self, group: usize, tile: usize) {
        if let Some(g) = self.groups.get_mut(group).filter(|g| tile < g.tiles.len()) {
            g.tiles.remove(tile);
            self.repair();
        }
    }
    pub fn resize(&mut self, group: usize, tile: usize, size: Size) {
        if let Some(g) = self.groups.get_mut(group).filter(|g| tile < g.tiles.len()) {
            g.tiles[tile].size = size;
            g.settle(Some(tile));
        }
    }
    /// Move a tile. Returns where it is now; `None`: nothing to move.
    pub fn move_tile(&mut self, group: usize, tile: usize, to: Target) -> Option<(usize, usize)> {
        let mut t = self.groups.get(group)?.tiles.get(tile)?.clone();
        // Its old place is free before anything makes room, so that it can go one step to the side.
        self.groups[group].tiles.remove(tile);
        let new = match to {
            Target::Cell { group: g, x, y } if g < self.groups.len() => {
                (t.x, t.y) = (x, y);
                let g_ = &mut self.groups[g];
                g_.tiles.push(t);
                let last = g_.tiles.len() - 1;
                g_.settle(Some(last));
                g
            }
            Target::Cell { .. } => return None,
            Target::Between { column, at } => {
                (t.x, t.y) = (0, 0);
                let names = self.groups[group].names;
                let i = self.index(column, at);
                self.groups.insert(i, Group { column: column.min(MOST - 1), names, tiles: vec![t], ..Default::default() });
                i
            }
        };
        let last = self.groups[new].tiles.len() - 1;
        // The group it came from closes up, or goes when it was the last one there.
        let old = group + usize::from(matches!(to, Target::Between { .. }) && new <= group);
        if self.groups[old].tiles.is_empty() {
            self.groups.remove(old);
            return Some((new - usize::from(old < new), last));
        }
        if old != new {
            self.groups[old].settle(None);
        }
        Some((new, last))
    }
    /// Move a whole group. Returns its new number.
    pub fn move_group(&mut self, group: usize, column: u8, at: usize) -> usize {
        if group >= self.groups.len() {
            return group;
        }
        let mut g = self.groups.remove(group);
        g.column = column.min(MOST - 1);
        let i = self.index(column, at);
        self.groups.insert(i, g);
        i
    }
    /// The number a group gets that is to be the `at`-th of a column.
    fn index(&self, column: u8, at: usize) -> usize {
        let mut there = self.groups.iter().enumerate().filter(|(_, g)| g.column == column).map(|(i, _)| i);
        there.nth(at).unwrap_or(self.groups.len())
    }

    /// Where the groups are when there is room for `width`, and how tall all of it is. Columns that
    /// do not fit continue below the others.
    pub fn arrange(&self, width: f32) -> (Vec<Placed>, f32) {
        let fit = Self::fit(width);
        let mut order: Vec<usize> = (0..self.groups.len()).collect();
        order.sort_by_key(|i| self.groups[*i].column);
        let mut ends = vec![0.0f32; fit as usize];
        let mut out = vec![];
        for i in order {
            let g = &self.groups[i];
            let c = (g.column % fit) as usize;
            let (x, y) = (c as f32 * COLUMN, ends[c]);
            let w = SPAN as f32 * UNIT - GAP;
            let grid = rect(x, y + HEAD, w, g.rows() as f32 * UNIT);
            out.push(Placed { group: i, head: rect(x, y, w, HEAD), grid });
            ends[c] = grid.bottom();
        }
        (out, ends.into_iter().fold(0.0, f32::max))
    }
    pub fn fit(width: f32) -> u8 {
        (((width + COLUMN - SPAN as f32 * UNIT) / COLUMN).floor() as i32).clamp(1, MOST as i32) as u8
    }
    /// Where a tile goes whose upper left corner is at a point, or a new group for it.
    pub fn target(&self, width: f32, size: Size, x: f32, y: f32) -> Target {
        let (w, h) = size.cells();
        let (cx, cy) = (x + w as f32 * UNIT / 2.0, y + h as f32 * UNIT / 2.0);
        let (list, _) = self.arrange(width);
        let column = self.column(width, cx);
        let mine = |p: &&Placed| p.grid.x == column as f32 * COLUMN;
        // The line above a group belongs to the gap, except for its lower part: that is the first row.
        for p in list.iter().filter(mine) {
            if cy >= p.head.y + HEAD * 0.6 && cy < p.grid.bottom() + UNIT * 0.5 {
                let cell = |v: f32| (v / UNIT).round().max(0.0) as u8;
                let rows = self.groups[p.group].rows();
                return Target::Cell { group: p.group, x: cell(x - p.grid.x).min(SPAN - w), y: cell(y - p.grid.y).min(rows) };
            }
        }
        self.between(width, cx, cy)
    }
    /// Where a group goes that is held at a point.
    pub fn between(&self, width: f32, x: f32, y: f32) -> Target {
        let (list, _) = self.arrange(width);
        let column = self.column(width, x);
        let above: Vec<_> = list.iter().filter(|p| p.grid.x == column as f32 * COLUMN && (p.head.y + p.grid.bottom()) / 2.0 < y).map(|p| self.groups[p.group].column).collect();
        // Below a column that continues another one it is the lower one that grows.
        let c = above.last().copied().unwrap_or(column);
        Target::Between { column: c, at: above.iter().filter(|a| **a == c).count() }
    }
    fn column(&self, width: f32, x: f32) -> u8 {
        ((x / COLUMN).floor().max(0.0) as u8).min(Self::fit(width) - 1)
    }
}

/// The groups of Start11, which keeps the look of Windows 10 alive on 11: for each its line in the
/// list of groups, and the lines with what is in it.
pub fn start11(groups: &[(String, Vec<String>)]) -> Vec<Group> {
    let mut out = vec![];
    for (line, tiles) in groups {
        let f: Vec<&str> = line.split('|').collect();
        let number = |f: &[&str], i: usize| f.get(i).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(0);
        let g = Group {
            name: f.get(1).map_or("", |s| s.trim()).into(),
            column: (number(&f, 7) - 1).clamp(0, MOST as i32 - 1) as u8,
            names: number(&f, 9) == 0,
            tiles: tiles
                .iter()
                .filter_map(|t| {
                    let f: Vec<&str> = t.split('|').collect();
                    let size = match number(&f, 2) {
                        0 => Size::Small,
                        2 => Size::Wide,
                        3 => Size::Large,
                        _ => Size::Medium,
                    };
                    let app = f.first()?.trim();
                    (!app.is_empty()).then(|| Tile { app: app.into(), size, x: number(&f, 3).clamp(0, SPAN as i32 - 1) as u8, y: number(&f, 4).clamp(0, 100) as u8 })
                })
                .collect(),
        };
        out.push(g);
    }
    let mut t = Tiles { on: true, groups: out, ..Default::default() };
    t.repair();
    t.groups
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(app: &str, size: Size, x: u8, y: u8) -> Tile {
        Tile { app: app.into(), size, x, y }
    }
    fn one(tiles: Vec<Tile>) -> Tiles {
        Tiles { on: true, groups: vec![Group { tiles, ..Default::default() }], ..Default::default() }
    }
    fn apart(t: &Tiles) -> bool {
        t.groups.iter().all(|g| g.tiles.iter().enumerate().all(|(i, a)| a.x + a.size.cells().0 <= SPAN && g.tiles[i + 1..].iter().all(|b| !a.meets(b))))
    }
    fn at(t: &Tiles, app: &str) -> (usize, u8, u8) {
        let all = t.groups.iter().enumerate().flat_map(|(g, x)| x.tiles.iter().map(move |t| (g, t)));
        all.into_iter().find(|(_, t)| t.app == app).map(|(g, t)| (g, t.x, t.y)).unwrap()
    }
    #[test]
    fn what_is_in_the_way_moves_down() {
        use Size::*;
        let mut v = one(vec![t("a", Medium, 0, 0), t("b", Medium, 2, 0), t("c", Small, 4, 0), t("d", Wide, 0, 2)]);
        let to = v.move_tile(0, 2, Target::Cell { group: 0, x: 0, y: 0 });
        assert_eq!(to, Some((0, 3)));
        assert!(apart(&v), "{v:?}");
        assert_eq!((at(&v, "c"), at(&v, "a"), at(&v, "b")), ((0, 0, 0), (0, 0, 1), (0, 2, 0)));
        assert_eq!(at(&v, "d"), (0, 0, 3));
    }
    #[test]
    fn a_tile_can_take_one_step_over_its_own_place() {
        let mut v = one(vec![t("a", Size::Medium, 0, 0), t("b", Size::Small, 5, 0)]);
        v.move_tile(0, 0, Target::Cell { group: 0, x: 1, y: 0 });
        assert_eq!((at(&v, "a"), at(&v, "b")), ((0, 1, 0), (0, 5, 0)));
    }
    #[test]
    fn empty_rows_and_groups_go() {
        let mut v = one(vec![t("a", Size::Small, 0, 0), t("b", Size::Small, 0, 5)]);
        v.repair();
        assert_eq!(at(&v, "b"), (0, 0, 1));
        v.groups.push(Group { column: 1, tiles: vec![t("c", Size::Medium, 0, 0)], ..Default::default() });
        assert_eq!(v.move_tile(1, 0, Target::Cell { group: 0, x: 2, y: 0 }), Some((0, 2)));
        assert_eq!(v.groups.len(), 1);
        v.unpin("a");
        v.unpin("b");
        v.unpin("c");
        assert!(v.groups.is_empty());
        v.pin("x");
        assert!(v.has("x"));
    }
    #[test]
    fn a_tile_dropped_beside_the_groups_starts_one() {
        let mut v = one(vec![t("a", Size::Small, 0, 0), t("b", Size::Small, 1, 0)]);
        assert_eq!(v.move_tile(0, 0, Target::Between { column: 0, at: 0 }), Some((0, 0)));
        assert_eq!((v.groups.len(), at(&v, "a").0, at(&v, "b")), (2, 0, (1, 1, 0)));
        // The only tile of a group takes the group along.
        assert_eq!(v.move_tile(0, 0, Target::Between { column: 3, at: 0 }), Some((1, 0)));
        assert_eq!((v.groups.len(), v.groups[1].column), (2, 3));
    }
    #[test]
    fn a_panel_has_room_for_whole_columns() {
        assert_eq!([1280.0, 1920.0, 3840.0].map(|w| Extent::Large.panel(w).unwrap().0), [2, 3, 3]);
        assert_eq!((Extent::Small.panel(800.0).unwrap().0, Extent::Full.panel(800.0)), (1, None));
    }
    #[test]
    fn moving_never_loses_or_stacks_anything() {
        use Size::*;
        let base = Tiles {
            on: true,
            groups: vec![
                Group { tiles: vec![t("a", Wide, 0, 0), t("b", Small, 4, 0), t("c", Medium, 0, 2), t("d", Large, 2, 2)], ..Default::default() },
                Group { column: 1, tiles: vec![t("e", Medium, 4, 0), t("f", Small, 0, 0)], ..Default::default() },
            ],
            ..Default::default()
        };
        for g in 0..2 {
            for i in 0..base.groups[g].tiles.len() {
                let name = base.groups[g].tiles[i].app.clone();
                for to in (0..2)
                    .flat_map(|group| (0..6).flat_map(move |x| (0..8).map(move |y| Target::Cell { group, x, y })))
                    .chain((0..4).flat_map(|column| (0..3).map(move |at| Target::Between { column, at })))
                {
                    let mut v = base.clone();
                    let (ng, ni) = v.move_tile(g, i, to).unwrap();
                    assert_eq!(v.groups[ng].tiles[ni].app, name, "{to:?}");
                    assert!(apart(&v), "{to:?} {v:?}");
                    assert_eq!(v.apps().count(), 6);
                    assert!(v.groups.iter().all(|g| !g.tiles.is_empty()));
                }
            }
        }
    }
    #[test]
    fn groups_change_places() {
        let g = |n: &str, column| Group { name: n.into(), column, tiles: vec![t(n, Size::Medium, 0, 0)], ..Default::default() };
        let mut v = Tiles { on: true, groups: vec![g("a", 0), g("b", 0), g("c", 1)], ..Default::default() };
        let names = |v: &Tiles| v.groups.iter().map(|g| format!("{}{}", g.name, g.column)).collect::<Vec<_>>().join(" ");
        v.move_group(0, 1, 1);
        assert_eq!(names(&v), "b0 c1 a1");
        let i = v.move_group(2, 0, 0);
        assert_eq!((names(&v).as_str(), i), ("a0 b0 c1", 0));
    }
    #[test]
    fn columns_that_do_not_fit_go_below() {
        let g = |column| Group { column, tiles: vec![t("x", Size::Medium, 0, 0)], ..Default::default() };
        let v = Tiles { on: true, groups: vec![g(0), g(1), g(2)], ..Default::default() };
        assert_eq!((Tiles::fit(1874.0), Tiles::fit(380.0), Tiles::fit(10.0)), (4, 1, 1));
        let (wide, h) = v.arrange(1874.0);
        assert!(wide.iter().all(|p| p.head.y == 0.0) && h == HEAD + 2.0 * UNIT);
        let (slim, h) = v.arrange(800.0);
        assert_eq!((slim[2].grid.x, slim[2].head.y, h), (0.0, HEAD + 2.0 * UNIT, 2.0 * (HEAD + 2.0 * UNIT)));
        // On a grid, and next to one.
        assert_eq!(v.target(1874.0, Size::Small, COLUMN + 130.0, HEAD + 3.0), Target::Cell { group: 1, x: 2, y: 0 });
        assert_eq!(v.target(1874.0, Size::Medium, COLUMN, 600.0), Target::Between { column: 1, at: 1 });
        assert_eq!(v.target(1874.0, Size::Medium, 3.0 * COLUMN, 10.0), Target::Between { column: 3, at: 0 });
    }
    #[test]
    fn start11_groups_come_over() {
        let v = start11(&[
            ("GRP2004|System|0|0|0|0|0|1|0|1||0||9999|0|0||-1|".into(), vec!["windows.settings!x|-1|1|1|0|-1||2|1|0|-1".into(), "{6D80}\\Rainmeter.exe|-1|0|3|0|-1||3|0|0|-1".into()]),
            ("GRP2003|Games|0|0|0|0|1|3|0|0||0||9999|0|0||-1|".into(), vec!["{7C5A}\\Steam\\Steam.exe|-1|2|0|0|-1||1|2|0|-1".into()]),
            ("GRP2009|Empty|0".into(), vec![]),
            ("nonsense".into(), vec!["".into(), "a|b|c|d|e".into()]),
        ]);
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].name.as_str(), v[0].column, v[0].names), ("System", 0, false));
        assert_eq!(v[0].tiles, [t("windows.settings!x", Size::Medium, 1, 0), t("{6D80}\\Rainmeter.exe", Size::Small, 3, 0)]);
        assert_eq!((v[1].column, v[1].names, v[1].tiles[0].size), (2, true, Size::Wide));
        assert_eq!(v[2].tiles.len(), 1);
    }
}
