//! Win+Space: the languages of the keyboard. Only to look at, so it never takes the keyboard.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;

const PAD: f32 = 8.0;
const ROW: f32 = 50.0;
const CODE: f32 = 54.0;

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let wide = |t: &str, size, weight| sh.measure(t, size, weight, None).0;
    let w = st.languages.iter().map(|l| wide(&l.name, 14.0, 600).max(wide(&l.keys, 12.0, 400))).fold(110.0, f32::max);
    (w.min(260.0).ceil() + CODE + 2.0 * PAD + 20.0, st.languages.len() as f32 * ROW + 2.0 * PAD)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    for (i, l) in st.languages.iter().enumerate() {
        let r = a.cut_top(ROW);
        let on = i == st.language;
        if on {
            ui.p.fill(r.inset(0.0, 1.0), 14.0, c.card);
            ui.out.ring = Some((r.inset(0.0, 1.0), 14.0));
        }
        let mut t = r.inset(6.0, 6.0);
        ui.center(&l.code, t.cut_left(CODE - 6.0), 14.0, 700, if on { c.accent } else { c.dim });
        t.cut_left(8.0);
        ui.text(&l.name, t.cut_top(20.0), 14.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.text(&l.keys, t, 12.0, 400, c.faint);
    }
}
