//! The clock that is apart from the bar. It has small windows of its own, so that the large ones can stay
//! away: either it floats over everything and makes room for the pointer, or it waits at an edge until
//! the pointer touches it. Nothing runs while it only shows the time.
use crate::app::{App, Tick};
use crate::layout::{self, MARGIN};
use crate::state::*;
use crate::surface::{px, Cx, Surface};
use crate::ui::Ctx;
use crate::views::{self, topic};
use crate::win::{self, Button, Ev};
use smooth_compose::parts::Lens;
use smooth_compose::play::{Away, Carrier};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer};
use smooth_core::config::{Along, ClockKind, Config, Edge};
use smooth_core::layout::{clear_of, float, share, window_buttons};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::util::{self, Monitor};
use smooth_platform::wins::{self, Win};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// From the edge of the screen to a floating clock, in units of the interface.
const AWAY: f32 = 12.0;
/// The room around it for its shadow.
const SHADOW: f32 = 34.0;
/// How far the pointer has to go before it is back, so that it does not flicker.
const NEAR: f32 = 12.0;
/// How often to look where the pointer is, while that matters.
const LOOK: u64 = 90;
const DRAG: i32 = 5;
/// The three buttons of a window and a little more, on a screen that is not scaled.
const BUTTONS: (f32, f32) = (150.0, 40.0);
/// How long the way from the edge to a clock in the middle may take.
const WAY: Duration = Duration::from_millis(700);

pub struct Clock {
    m: Monitor,
    scale: f32,
    pub show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    lens: Lens,
    _wall: Option<Layer>,
    face: Surface,
    carrier: Carrier,
    /// The windows, on the desktop.
    at: (i32, i32),
    size: (i32, i32),
    /// Where it comes out; a floating one has none.
    edge: Option<Edge>,
    /// It can be seen, or is about to.
    out: bool,
    /// The pointer has just touched the edge.
    called: bool,
    /// When the pointer was last at the edge.
    touched: Option<Instant>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    hide_at: Option<Instant>,
}

/// The clock is being moved: which one, where the pointer took it, and whether it has gone anywhere yet.
pub struct Carried {
    clock: usize,
    from: (i32, i32),
    was: (i32, i32),
    moved: bool,
}

impl Clock {
    fn new(gfx: &Rc<Gfx>, st: &State, motion: Motion, m: &Monitor, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<Clock> {
        let scale = m.scale * st.cfg.general.size.factor();
        let edge = (st.cfg.clock.kind == ClockKind::Edge).then(|| st.cfg.clock.side(st.cfg.bar.edge));
        let (w, h) = views::size(st, &gfx.shared, Self::ctx(m, scale), &What::Clock);
        let round = |v: f32| (v * scale).round() as i32;
        let deep = |v: f32| round(MARGIN + v + SHADOW);
        let (at, size) = match edge {
            None => ((m.x, m.y), (round(w + 2.0 * SHADOW), round(h + 2.0 * SHADOW))),
            Some(Edge::Top) => ((m.x, m.y), (m.w, deep(h))),
            Some(Edge::Bottom) => ((m.x, m.y + m.h - deep(h)), (m.w, deep(h))),
            Some(Edge::Left) => ((m.x, m.y), (deep(w), m.h)),
            Some(Edge::Right) => ((m.x + m.w - deep(w), m.y), (deep(w), m.h)),
        };
        let (show, input) = win::pair(at.0, at.1, size.0, size.1)?;
        let made = Self::inside(gfx, st, motion, m, scale, edge, (w, h), at, size, (show, input), solid, wall);
        made.inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn ctx(m: &Monitor, scale: f32) -> Ctx {
        Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale }
    }
    #[allow(clippy::too_many_arguments)]
    fn inside(
        gfx: &Rc<Gfx>,
        st: &State,
        motion: Motion,
        m: &Monitor,
        scale: f32,
        edge: Option<Edge>,
        (w, h): (f32, f32),
        at: (i32, i32),
        size: (i32, i32),
        (show, input): (isize, isize),
        solid: bool,
        wall: Option<&Rc<Bitmap>>,
    ) -> Result<Clock> {
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        // A floating one goes where it belongs before its glass is made, which may show the wallpaper there.
        let at = if edge.is_none() { Self::rest(st, m, scale, (w, h)) } else { at };
        let (mut layer, all) = (None, (size.0 as f32, size.1 as f32));
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = gfx.layer()?;
                let whole = rect((m.x - at.0) as f32, (m.y - at.1) as f32, m.w as f32, m.h as f32);
                l.paint(all.0, all.1, 1.0, |p| p.image(b, whole, 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                layer = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        let style = GlassStyle::new(gfx, backdrop, scale, if st.pal.dark { 0.7 } else { 0.45 })?;
        let lens = Lens::new(gfx)?;
        let cx = Cx { gfx, st, motion, ctx: Self::ctx(m, scale), scale, lens: &lens };
        let far = |all: i32, v: f32| all as f32 / scale - v - MARGIN;
        let place = match edge {
            None => rect(SHADOW, SHADOW, w, h),
            Some(Edge::Top) => rect(0.0, MARGIN, w, h),
            Some(Edge::Bottom) => rect(0.0, far(size.1, h), w, h),
            Some(Edge::Left) => rect(MARGIN, 0.0, w, h),
            Some(Edge::Right) => rect(far(size.0, w), 0.0, w, h),
        };
        let face = Surface::new(&cx, &style, all, &What::Clock, place, (0.0, 0.0))?;
        if edge.is_none() && !solid {
            // It is there all the time, so more of what is behind it shows through.
            let mut clear = st.pal;
            for t in [&mut clear.tint.0, &mut clear.tint.1] {
                *t = t.alpha(t.a * 0.6);
            }
            face.glass.style(&style, &clear)?;
        }
        let carrier = Carrier::new(gfx, &face.glass)?;
        root.Children()?.InsertAtTop(&carrier.visual)?;
        carrier.stow()?;
        face.glass.show()?;
        win::visible(input, true);
        let mut c = Clock {
            m: m.clone(),
            scale,
            show,
            input,
            gfx: gfx.clone(),
            _target: target,
            lens,
            _wall: layer,
            face,
            carrier,
            at,
            size,
            edge,
            out: false,
            called: false,
            touched: None,
            region: vec![],
            hide_at: None,
        };
        c.move_to(at);
        Ok(c)
    }
    /// Where the windows of a floating one are, going by the settings.
    fn rest(st: &State, m: &Monitor, scale: f32, (w, h): (f32, f32)) -> (i32, i32) {
        let c = &st.cfg.clock;
        let (x, y) = float((c.x, c.y), (w * scale, h * scale), (m.w as f32, m.h as f32), AWAY * scale);
        (m.x + (x - SHADOW * scale).round() as i32, m.y + (y - SHADOW * scale).round() as i32)
    }
    fn move_to(&mut self, at: (i32, i32)) {
        self.at = at;
        for h in [self.show, self.input] {
            win::move_to(h, at.0, at.1);
        }
    }
    /// What can be seen of it, on the desktop in pixels.
    fn seen(&self) -> Rect {
        px(self.face.rect, self.scale).offset(self.at.0 as f32, self.at.1 as f32)
    }
    /// The same in units of the interface, on its screen.
    fn on_screen(&self) -> Rect {
        let (r, k) = (self.seen().offset(-self.m.x as f32, -self.m.y as f32), self.scale);
        rect(r.x / k, r.y / k, r.w / k, r.h / k)
    }
    /// Whether the pointer keeps it where it is: under itself, or on the way there from the edge.
    fn held_by(&self, (x, y): (i32, i32)) -> bool {
        let (x, y, n) = (x as f32, y as f32, NEAR * self.scale);
        let mut r = self.seen().inset(-n, -n);
        let (l, t, right, bottom) = (self.m.x as f32, self.m.y as f32, (self.m.x + self.m.w) as f32, (self.m.y + self.m.h) as f32);
        match self.edge {
            None => {}
            Some(Edge::Top) => r = rect(r.x, t, r.w, r.bottom() - t),
            Some(Edge::Bottom) => r = rect(r.x, r.y, r.w, bottom - r.y),
            Some(Edge::Left) => r = rect(l, r.y, r.right() - l, r.h),
            Some(Edge::Right) => r = rect(r.x, r.y, right - r.x, r.h),
        }
        r.contains(x, y)
    }
    /// The pointer is at the edge this one comes out at.
    fn at_edge(&self, (x, y): (i32, i32)) -> bool {
        let m = &self.m;
        let deep = match self.edge {
            None => return false,
            Some(Edge::Top) => y - m.y,
            Some(Edge::Bottom) => m.y + m.h - 1 - y,
            Some(Edge::Left) => x - m.x,
            Some(Edge::Right) => m.x + m.w - 1 - x,
        };
        util::monitor_at(x, y) == m.id && deep as f32 <= (3.0 * self.scale).max(3.0)
    }
    fn hidden_place(&self) -> Away {
        let (x, y) = self.edge.map_or((0.0, 0.0), |e| e.inward());
        let r = self.face.rect;
        let far = -(if x == 0.0 { r.h } else { r.w } + MARGIN + 6.0) * self.scale;
        Away { x: x * far, y: y * far, scale: if self.edge.is_some() { 1.0 } else { 0.94 } }
    }
    fn paint(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: Self::ctx(&self.m, self.scale), scale: self.scale, lens: &self.lens };
        let r = self.face.rect;
        self.face.update(&cx, &What::Clock, r, dirty, None)
    }
    /// It no longer fits its windows: the size of its text is another one.
    fn outgrown(&self, st: &State) -> bool {
        views::size(st, &self.gfx.shared, Self::ctx(&self.m, self.scale), &What::Clock) != (self.face.rect.w, self.face.rect.h)
    }
    /// `taken`: what it must not cover, on the desktop.
    fn come(&mut self, st: &State, motion: Motion, at: (i32, i32), taken: &[Rect]) {
        if std::mem::replace(&mut self.out, true) {
            return;
        }
        if let Some(e) = self.edge {
            // Next to the pointer, wherever along the edge that is, unless it always comes out in the middle.
            let at = if st.cfg.clock.along == Along::Middle { (self.m.x + self.m.w / 2, self.m.y + self.m.h / 2) } else { at };
            let (x, y) = ((at.0 - self.at.0) as f32 / self.scale, (at.1 - self.at.1) as f32 / self.scale);
            let r = &mut self.face.rect;
            let along = |at: f32, size: f32, all: i32| (at - size / 2.0).min(all as f32 / self.scale - size - MARGIN).max(MARGIN);
            if e.upright() {
                r.y = along(y, r.h, self.size.1);
            } else {
                let taken: Vec<_> = taken.iter().map(|t| ((t.x - self.at.0 as f32) / self.scale, (t.right() - self.at.0 as f32) / self.scale)).collect();
                r.x = clear_of(along(x, r.w, self.size.0), r.w, (MARGIN, self.size.0 as f32 / self.scale - MARGIN), if e == Edge::Top { &taken } else { &[] });
            }
            let _ = self.paint(st, motion, topic::CLOCK);
        }
        self.hide_at = None;
        win::visible(self.show, true);
        self.raise();
        let (from, on) = (self.hidden_place(), if self.edge.is_some() { motion.slide() } else { motion.bounce() });
        let _ = self.carrier.enter(from, on, Duration::ZERO, if self.edge.is_some() { Duration::ZERO } else { motion.popover() });
    }
    fn go(&mut self, motion: Motion) {
        if !std::mem::replace(&mut self.out, false) {
            return;
        }
        let to = self.hidden_place();
        let time = if self.edge.is_some() { motion.drop() } else { motion.popover().mul_f32(0.6) };
        let _ = match self.edge {
            Some(_) => self.carrier.drop_to(to, time),
            None if time.is_zero() => self.carrier.stow(),
            None => self.carrier.leave(to, motion.retreat(), Duration::ZERO, time),
        };
        self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
    }
    /// Take the pointer where it is needed and nowhere else. `free`: whether it may be here at all.
    fn mask(&mut self, free: bool) {
        let r = px(self.face.rect, self.scale);
        let round = (views::radius(&What::Clock, self.face.rect.h) * self.scale) as i32;
        let (w, h) = self.size;
        let thread = (2.0 * self.scale).round().max(2.0) as i32;
        let v = match self.edge {
            _ if !free => vec![],
            // While it is out, the edge below the pointer belongs to the program that is there.
            _ if self.out => vec![(r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, round)],
            // A click right after touching the edge is not for the clock.
            _ if self.called => vec![],
            None => vec![],
            Some(Edge::Top) => vec![(0, 0, w, thread, 0)],
            Some(Edge::Bottom) => vec![(0, h - thread, w, h, 0)],
            Some(Edge::Left) => vec![(0, 0, thread, h, 0)],
            Some(Edge::Right) => vec![(w - thread, 0, w, h, 0)],
        };
        if self.region != v {
            win::region(self.input, &v);
            self.region = v;
        }
    }
    pub fn raise(&self) {
        win::raise(self.show);
        win::raise(self.input);
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        self.face.tick(now).into_iter().chain(self.hide_at).min()
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

impl App {
    /// Make the clocks the settings ask for.
    pub fn build_clocks(&mut self) {
        self.clocks.clear();
        self.carried = None;
        let c = &self.st.cfg.clock;
        if c.kind == ClockKind::Off {
            self.st.placing = false;
            return;
        }
        let mut all = self.every_monitor();
        if c.kind == ClockKind::Floating && !c.everywhere {
            let at = all.iter().position(|m| m.name == c.screen).unwrap_or(0);
            all = all.into_iter().skip(at).take(1).collect();
        }
        for m in all {
            let wall = self.wall_for(m.id);
            if let Ok(c) = Clock::new(&self.gfx, &self.st, self.motion, &m, self.solid(), wall.as_ref()) {
                self.clocks.push(c);
            }
        }
        self.watch_clocks();
    }
    /// A screen one of them is on has changed or is gone.
    pub fn clocks_astray(&self) -> bool {
        let all = self.every_monitor();
        self.clocks.iter().any(|c| !all.contains(&c.m))
    }
    /// The settings changed. Moving one is not a reason to make it again.
    pub fn clocks_changed(&mut self, was: &Config, now: &Config) {
        let (mut a, b) = (was.clock.clone(), &now.clock);
        (a.x, a.y, a.screen) = (b.x, b.y, b.screen.clone());
        let here = b.everywhere || self.clocks.first().is_some_and(|c| c.m.name == b.screen);
        if a != *b
            || !here && was.clock != now.clock
            || was.bar.edge != now.bar.edge
            || was.general.clock != now.general.clock
            || was.general.language != now.general.language
            || was.look.font != now.look.font
        {
            return self.build_clocks();
        }
        for c in self.clocks.iter_mut().filter(|c| c.edge.is_none()) {
            let r = c.face.rect;
            c.move_to(Clock::rest(&self.st, &c.m, c.scale, (r.w, r.h)));
        }
    }
    pub fn refresh_clocks(&mut self, dirty: u32) {
        if dirty & topic::CLOCK == 0 || self.clocks.is_empty() || self.carried.is_some() {
            return;
        }
        if self.clocks.iter().any(|c| c.outgrown(&self.st)) {
            return self.build_clocks();
        }
        // The one at an edge is painted when it comes out.
        for c in self.clocks.iter_mut().filter(|c| c.out || c.edge.is_none()) {
            let _ = c.paint(&self.st, self.motion, dirty);
        }
    }
    pub fn tick_clocks(&mut self, now: Instant) -> Option<Instant> {
        self.clocks.iter_mut().filter_map(|c| c.tick(now)).min()
    }
    /// Bring out or send away whatever is due, and come back while the pointer has something to do with it.
    pub fn watch_clocks(&mut self) {
        let at = self.pointer();
        let taken = self.carried.is_some() || self.st.placing;
        let ctrl = util::down(VK_CONTROL);
        let (over, bar) = (self.st.cfg.clock.over_full, self.game);
        let mut again = false;
        let mut came = false;
        let (off_buttons, middle) = (self.st.cfg.clock.off_buttons, self.st.cfg.clock.along == Along::Middle);
        for c in &mut self.clocks {
            let floats = c.edge.is_none();
            let free = !bar && (floats && over || !self.covered.contains(&c.m.id));
            let near = c.held_by(at);
            let touches = free && c.at_edge(at);
            let buttons = if touches && !c.out && off_buttons { buttons_on(&self.st.wins, &c.m) } else { vec![] };
            // On the way to the button of a window. The edge is left to that window for as long.
            let passing = buttons.iter().any(|b| b.contains(at.0 as f32, at.1 as f32));
            if touches {
                c.touched = Some(Instant::now());
            }
            let coming = middle && c.touched.is_some_and(|t| t.elapsed() < WAY);
            let wanted = free && if floats { !near || taken || ctrl && c.out } else { touches && !passing || c.out && (near || coming) };
            if wanted && !c.out {
                c.come(&self.st, self.motion, at, &buttons);
                came = true;
            } else if !wanted && c.out {
                c.go(self.motion);
            }
            c.called = passing;
            c.mask(free);
            // Only a pointer that is on it, or has called it, has to be looked after.
            again |= free && if floats { near } else { c.out || passing };
        }
        if came {
            self.stack();
        }
        if again {
            self.later(Tick::Clock, LOOK);
        }
    }
    /// Our windows over all others, the bar and its panels over the clock.
    pub fn stack(&self) {
        for c in &self.clocks {
            c.raise();
        }
        self.raise_screens();
    }
    /// Something happened to one of the windows of a clock. Says whether that was so.
    pub fn clock_event(&mut self, e: &Ev) -> bool {
        let win = match e {
            Ev::Move(h, ..) | Ev::Leave(h) | Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Wheel(h, ..) => *h,
            Ev::Lost if self.carried.is_some() && !win::captured() => {
                self.put_down();
                return true;
            }
            _ => return false,
        };
        let Some(n) = self.clocks.iter().position(|c| c.input == win) else { return false };
        if let Ev::Move(_, x, y) | Ev::Press(_, _, x, y) | Ev::Release(_, _, x, y) = e {
            self.last = (self.clocks[n].at.0 + x, self.clocks[n].at.1 + y);
        }
        match e {
            Ev::Move(..) if self.carried.is_some() => self.carry_clock(),
            // Not for a pointer that only shoots past the edge.
            Ev::Move(..) if self.clocks[n].edge.is_some() && !self.clocks[n].out => {
                self.clocks[n].called = true;
                self.clocks[n].mask(true);
                self.after(Tick::Clock, 40);
            }
            Ev::Move(..) => self.watch_clocks(),
            Ev::Press(..) if !self.clocks[n].out => {}
            Ev::Press(_, Button::Left, ..) => {
                win::capture(Some(win));
                self.carried = Some(Carried { clock: n, from: self.last, was: self.clocks[n].at, moved: false });
            }
            Ev::Release(_, Button::Left, ..) if self.carried.is_some() => {
                win::capture(None);
                self.put_down();
            }
            Ev::Release(_, Button::Right, ..) => self.open(What::Settings(Page::Clock), Some(self.clocks[n].m.id), None),
            _ => {}
        }
        true
    }
    fn carry_clock(&mut self) {
        let (x, y) = self.last;
        let Some(c) = &mut self.carried else { return };
        let (dx, dy) = (x - c.from.0, y - c.from.1);
        let clock = &mut self.clocks[c.clock];
        c.moved |= clock.edge.is_none() && dx.abs().max(dy.abs()) > DRAG;
        if c.moved {
            clock.move_to((c.was.0 + dx, c.was.1 + dy));
        }
    }
    /// The button is up: here it stays, or it was only a click.
    fn put_down(&mut self) {
        let Some(c) = self.carried.take() else { return };
        let clock = &self.clocks[c.clock];
        if !c.moved {
            if !self.st.placing {
                let (id, from) = (clock.m.id, clock.on_screen());
                self.open(What::Calendar, Some(id), Some(from));
                if self.shown.panel.as_ref().is_some_and(|p| p.monitor != id) {
                    // That screen has no bar and no panels, so it went to another one.
                    self.open(What::Calendar, None, Some(Rect::default()));
                }
            }
            return self.watch_clocks();
        }
        let seen = clock.seen();
        let id = util::monitor_at(seen.cx() as i32, seen.cy() as i32);
        if let Some(m) = self.every_monitor().into_iter().find(|m| m.id == id) {
            let k = m.scale / clock.m.scale;
            let margin = AWAY * clock.scale * k;
            let (x, y) = share((seen.x - m.x as f32, seen.y - m.y as f32), (seen.w * k, seen.h * k), (m.w as f32, m.h as f32), margin);
            self.st.placing = false;
            self.set(|c| (c.clock.x, c.clock.y, c.clock.screen) = (x, y, m.name));
        }
        self.dirty |= topic::CLOCK | topic::VIEW;
        self.watch_clocks();
    }
}

/// The buttons of the windows on a screen, as far as they can be seen.
fn buttons_on(wins: &[Win], m: &Monitor) -> Vec<Rect> {
    let (l, t, r, b) = (m.x as f32, m.y as f32, (m.x + m.w) as f32, (m.y + m.h) as f32);
    // A maximised window hangs a little over the edges.
    let within = |f: Rect| {
        let (x, y) = (f.x.max(l), f.y.max(t));
        rect(x, y, f.right().min(r) - x, f.bottom().min(b) - y)
    };
    let all: Vec<Rect> = wins.iter().filter(|w| !w.minimized && w.monitor == m.id).filter_map(|w| wins::frame(w.hwnd)).map(within).collect();
    window_buttons(&all, (BUTTONS.0 * m.scale, BUTTONS.1 * m.scale))
}

/// Next to the clock it belongs to, towards the middle of the screen.
pub fn beside(ctx: Ctx, from: Rect, s: (f32, f32)) -> Rect {
    if from.w == 0.0 {
        return layout::middle(ctx, s);
    }
    let most = |all: f32, size: f32| (all - size - MARGIN).max(MARGIN);
    let y = if from.cy() < ctx.h / 2.0 { from.bottom() + 10.0 } else { from.y - 10.0 - s.1 };
    rect((from.cx() - s.0 / 2.0).clamp(MARGIN, most(ctx.w, s.0)).round(), y.clamp(MARGIN, most(ctx.h, s.1)).round(), s.0, s.1)
}
