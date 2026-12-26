//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Config, Island, CATEGORIES};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_core::tiles::{Group, Size};
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// No glyph, but the room for one.
const BLANK: char = '\u{2003}';

fn set(f: impl Fn(&mut Config) + 'static) -> Act {
    Act::Set(Rc::new(f))
}

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// To the left and to the right, or up and down, as far as there is somewhere to go.
fn moves(st: &State, island: Island, flat: [&str; 2], standing: [&str; 2]) -> Vec<Option<Item>> {
    let up = st.cfg.bar.edge.upright();
    let (glyphs, labels) = if up { ([g::UP, g::DOWN], standing) } else { ([g::LEFT, g::RIGHT], flat) };
    let sides = [(glyphs[0], labels[0], false), (glyphs[1], labels[1], true)].into_iter();
    let free = sides.filter(|s| st.cfg.bar.clone().shift(island, s.2));
    free.map(|(glyph, label, right)| {
        Some(Item {
            glyph,
            label: label.into(),
            act: set(move |c| {
                c.bar.shift(island, right);
            }),
            bad: false,
        })
    })
    .collect()
}
/// The same for the apps of a category.
fn category_moves(st: &State, category: Option<usize>) -> Vec<Option<Item>> {
    let up = st.cfg.bar.edge.upright();
    let sides = if up {
        [(g::UP, tr("Move the category up"), false), (g::DOWN, tr("Move the category down"), true)]
    } else {
        [(g::LEFT, tr("Move the category left"), false), (g::RIGHT, tr("Move the category right"), true)]
    };
    let seen: Vec<_> = st.sections().iter().map(|s| s.0).collect();
    let free = sides.into_iter().filter_map(|(glyph, label, right)| Some((glyph, label, st.cfg.bar.shifted(category, right, &seen)?)));
    free.map(|(glyph, label, order)| Some(Item { glyph, label: label.into(), act: set(move |c| c.bar.category_order.clone_from(&order)), bad: false })).collect()
}
fn space(st: &State, after: Island) -> Option<Item> {
    let label = if st.cfg.bar.edge.upright() { tr("Add a space below") } else { tr("Add a space to the right") };
    let act = set(move |c| {
        c.bar.add_space(after);
    });
    Some(Item { glyph: g::ADD, label: label.into(), act, bad: false })
}
fn items(st: &State, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let open = t.is_some_and(|t| !t.windows.is_empty());
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if t.is_some_and(|t| t.windows.len() > 1) {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::APPS, tr("Category on the bar…"), Act::Open(What::Menu(Menu::Category(id.clone())))));
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                let many = t.is_some_and(|t| t.windows.len() > 1);
                v.push(i(g::CLOSE, if many { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::Category(id) => {
            let now = st.cfg.bar.category_of(id);
            let line = |c: Option<usize>, label: &str| {
                let id = id.clone();
                i(if c == now { g::CHECK } else { BLANK }, label, set(move |cfg| cfg.bar.put(&id, c)))
            };
            let mut v: Vec<_> = (0..CATEGORIES).map(|c| line(Some(c), &st.category_name(c))).collect();
            v.extend([None, line(None, tr("Without a category")), None]);
            if st.in_a_row().iter().any(|t| t.id == *id) {
                v.extend(category_moves(st, now));
            }
            v.push(i(g::EDIT, tr("Names of the categories"), Act::Open(What::Settings(Page::Bar))));
            v
        }
        Menu::Line(c) => {
            let mut v = category_moves(st, *c);
            v.push(i(g::EDIT, tr("Names of the categories"), Act::Open(What::Settings(Page::Bar))));
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Tile(group, tile) => {
            let (group, tile) = (*group, *tile);
            let Some(t) = st.cfg.tiles.groups.get(group).and_then(|g| g.tiles.get(tile)) else { return vec![] };
            let [run, pins, gone] = search::with_app(st, &t.app);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(t.app.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            for (size, label) in Size::ALL.into_iter().zip([tr("Small"), tr("Medium"), tr("Wide"), tr("Large")]) {
                v.push(i(if size == t.size { g::CHECK } else { BLANK }, label, set(move |c| c.tiles.resize(group, tile, size))));
            }
            v.push(None);
            v.push(i(g::UNPIN, tr("Unpin from Start"), set(move |c| c.tiles.remove(group, tile))));
            // The first of the pins is Start itself, which is about this tile.
            v.extend(pins.into_iter().skip(1).map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Group(n) => {
            let n = *n;
            let Some(group) = st.cfg.tiles.groups.get(n) else { return vec![] };
            let change = move |f: fn(&mut Group)| {
                set(move |c| {
                    if let Some(g) = c.tiles.groups.get_mut(n) {
                        f(g)
                    }
                })
            };
            vec![
                i(g::EDIT, tr("Rename"), Act::Rename(n)),
                i(if group.names { g::CHECK } else { BLANK }, tr("Show the names of apps"), change(|g| g.names ^= true)),
                None,
                bad(g::UNPIN, tr("Unpin the group"), change(|g| g.tiles.clear())),
            ]
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar(island) => {
            let island = *island;
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            if let Some(now) = st.cfg.bar.space(island) {
                v.extend(crate::views::settings::DISTANCES.map(|(name, w)| i(if w == now { g::CHECK } else { BLANK }, tr(name), set(move |c| c.bar.set_space(island, w)))));
                v.push(None);
            }
            v.extend(moves(st, island, [tr("Move left"), tr("Move right")], [tr("Move up"), tr("Move down")]));
            if island.space().is_some() {
                v.push(i(g::DELETE, tr("Remove the space"), set(move |c| c.bar.order.retain(|o| *o != island))));
            } else if st.cfg.bar.clone().add_space(island) {
                v.push(space(st, island));
            }
            if island == Island::Status {
                v.push(i(g::CLOCK, tr("A clock apart from the bar"), Act::Open(What::Settings(Page::Clock))));
            }
            if !island.fixed() && island.space().is_none() {
                v.push(i(g::HIDE, tr("Hide from the bar"), set(move |c| c.bar.order.retain(|o| *o != island))));
            }
            v.push(None);
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Start => {
            let mut v = moves(st, Island::Apps, [tr("Move the apps left"), tr("Move the apps right")], [tr("Move the apps up"), tr("Move the apps down")]);
            if st.cfg.bar.clone().add_space(Island::Apps) {
                v.push(space(st, Island::Apps));
            }
            v.extend([i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))), None]);
            v.extend(items(st, &Menu::Power));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid) => vec![bad(g::STOP, tr("End task"), Act::EndProcess(*pid))],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, m: &Menu) -> (f32, f32) {
    let v = items(st, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let a = q.cut_left(16.0);
        // The icon font has a box for what it does not know, a blank included.
        if i.glyph != BLANK {
            ui.p.icon(i.glyph, a, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
