//! The same layers as on a screen, but in a window of its own: one page fills it, and menus and tooltips stay inside.
use super::*;

/// How far a menu or a tooltip stays away from the edge of the window.
const AWAY: f32 = 8.0;

/// Put something of size `s` into the window, as close as possible to `(x, y)`.
fn inside(ctx: Ctx, (x, y): (f32, f32), s: (f32, f32)) -> Rect {
    let within = |at: f32, len: f32, all: f32| at.min(all - AWAY - len).max(AWAY).round();
    rect(within(x, s.0, ctx.w), within(y, s.1, ctx.h), s.0, s.1)
}
/// Where a menu opens for a click at `p`, and where a tooltip goes that belongs to `p`.
fn spread(ctx: Ctx, menu: bool, rtl: bool, p: Rect, s: (f32, f32)) -> Rect {
    if menu {
        let below = p.y + s.1 <= ctx.h - AWAY;
        return inside(ctx, (if rtl { p.x - s.0 } else { p.x }, if below { p.y } else { p.y - s.1 }), s);
    }
    let above = p.y - s.1 - 9.0;
    inside(ctx, (p.cx() - s.0 / 2.0, if above >= AWAY { above } else { p.bottom() + 9.0 }), s)
}

impl Overlay {
    /// `h` belongs to it from now on. `m`: the inside of that window, as if it were a screen.
    pub fn framed(gfx: &Rc<Gfx>, st: &State, m: &Monitor, h: isize) -> Result<Overlay> {
        let mut o = Self::inside(gfx, st, m, h, h, Edge::Top, true, true)?;
        o.framed = true;
        Ok(o)
    }
    /// The window is somewhere else, or has another size or scaling. Says whether everything has to be painted anew, and
    /// whether it has to be laid out anew.
    pub fn reframe(&mut self, st: &State, m: &Monitor) -> (bool, bool) {
        let scale = m.scale * st.cfg.general.size / 100.0;
        let (other, sized) = (scale != self.scale, (m.w, m.h) != (self.m.w, self.m.h));
        self.m = m.clone();
        self.scale = scale;
        self.ctx = Ctx { apps: 0, fewer: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale };
        if let Some(s) = self.sheet.as_mut().filter(|_| other || sized) {
            s.rect = rect(0.0, 0.0, self.ctx.w, self.ctx.h);
        }
        if other || sized {
            for s in [&self.sheet, &self.menu, &self.tip].into_iter().flatten() {
                let _ = s.glass.resize_overlay(m.w as f32, m.h as f32);
            }
        }
        (other, sized)
    }
    pub(super) fn refresh_framed(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let all = rect(0.0, 0.0, self.ctx.w, self.ctx.h);
        let mut done = Ok(());
        match (&mut self.sheet, &shown.panel) {
            (Some(s), Some(p)) => done = s.update(&cx, &p.what, all, dirty, None),
            (None, Some(p)) => {
                let s = Surface::new(&cx, &self.style, size, &p.what, all, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtBottom(&s.glass.root)?;
                s.glass.show()?;
                self.sheet = Some(s);
            }
            _ => {}
        }
        for (slot, want) in [(&mut self.menu, &shown.menu), (&mut self.tip, &shown.tip)] {
            let to = want.as_ref().map(|p| (p, spread(cx.ctx, matches!(p.what, What::Menu(_)), st.rtl, p.from, views::size(st, &sh, cx.ctx, &p.what))));
            match (slot.as_mut(), to) {
                (Some(s), Some((p, r))) => done = done.and(s.update(&cx, &p.what, r, dirty, None)),
                (None, Some((p, r))) => {
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, (st.rtl as u8 as f32, 0.0))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.pop_in((p.from.cx() * self.scale, p.from.cy() * self.scale), motion.popover())?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    if let Some(s) = slot.take() {
                        done = done.and(s.glass.pop_out(motion.popover().mul_f32(0.8)));
                        self.leaving.push((s, None));
                    }
                }
                (None, None) => {}
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menus_and_tooltips_stay_in_the_window() {
        let ctx = Ctx { apps: 0, fewer: 0, monitor: 1, w: 700.0, h: 480.0 };
        let at = |x, y| rect(x, y, 0.0, 0.0);
        assert_eq!(spread(ctx, true, false, at(100.0, 100.0), (200.0, 150.0)), rect(100.0, 100.0, 200.0, 150.0));
        assert_eq!(spread(ctx, true, true, at(300.0, 100.0), (200.0, 150.0)).x, 100.0);
        // Up from the pointer where there is no room below.
        assert_eq!(spread(ctx, true, false, at(650.0, 450.0), (200.0, 150.0)), rect(492.0, 300.0, 200.0, 150.0));
        // Too high for either: from the top.
        assert_eq!(spread(ctx, true, false, at(100.0, 240.0), (200.0, 460.0)).y, 8.0);
        let button = rect(650.0, 10.0, 32.0, 32.0);
        assert_eq!(spread(ctx, false, false, button, (120.0, 30.0)), rect(572.0, 51.0, 120.0, 30.0));
        assert_eq!(spread(ctx, false, false, rect(300.0, 200.0, 32.0, 32.0), (120.0, 30.0)).y, 161.0);
    }
}
