//! The clock that is apart from the bar.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::ClockKind;
use smooth_core::date::minutes;
use smooth_core::i18n::{capital, long_date, short_date};
use smooth_core::rect;

/// The time, and what is under it if anything, with the sizes of their letters.
fn lines(st: &State) -> ((String, f32), Option<(String, f32)>) {
    let c = &st.cfg.clock;
    let k = c.size.factor();
    let time = st.clock(minutes(st.now));
    match c.kind {
        // It is only there while somebody looks, so it may take more room and say everything.
        ClockKind::Edge => ((time, 34.0 * k), Some((capital(&long_date(st.today())), 14.0 * k))),
        _ => ((time, 24.0 * k), c.date.then(|| (capital(&short_date(st.today())), 12.0 * k))),
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let k = st.cfg.clock.size.factor();
    let ((time, big), below) = lines(st);
    // As wide as the widest digits would make it, so that it does not change with every minute.
    let like: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    let wide = |t: &str, size, weight| sh.measure(t, size, weight, None).0;
    let w = wide(&like, big, 600).max(below.as_ref().map_or(0.0, |(t, s)| wide(t, *s, 400)));
    let h = big * 1.3 + below.map_or(0.0, |(_, s)| s * 1.4);
    ((w + 30.0 * k).ceil(), (h + 14.0 * k).ceil())
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let k = st.cfg.clock.size.factor();
    let area = ui.p.area();
    if st.placing {
        ui.p.stroke(area.inset(1.0, 1.0), 17.0, 2.0, c.accent);
    }
    let mut a = area.inset(0.0, 7.0 * k);
    let ((time, big), below) = lines(st);
    ui.center(&time, a.cut_top(big * 1.3), big, 600, c.text);
    if let Some((date, small)) = below {
        ui.center(&date, rect(a.x, a.y, a.w, small * 1.4), small, 400, c.text.alpha(0.78));
    }
}
