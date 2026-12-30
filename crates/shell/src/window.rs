//! The settings in a window of their own.
//!
//! The program handles the pointer, the keyboard and one open panel for the screens with a bar. The window has all of that
//! once more, for itself: while something is about the window, the two change places (`inside`), so the same code serves
//! both, and what happens to a panel does not reach the window. What an action does to the rest happens `outside` again.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::frame::{self, Change, Shape};
use crate::input::{Grab, Touching};
use crate::overlay::{Overlay, Panel, Shown, Slot};
use crate::state::*;
use crate::surface::Place;
use crate::ui::Decor;
use crate::views::{settings, topic};
use crate::win::{self, Ev};
use smooth_core::i18n::tr;
use smooth_core::store;
use smooth_core::window::{fit, Kept};
use smooth_core::{rect, Rect};
use std::mem::swap;
use std::time::Instant;

pub const WINDOW: &str = "window.json";

/// What `App` knows about the pointer, the keyboard and what is open, for the window alone.
struct Stage {
    screens: Vec<Overlay>,
    shown: Shown,
    field: Option<Field>,
    hover: Option<(isize, Slot, Option<Place>)>,
    edge: Option<(isize, Slot)>,
    pointer: Option<(isize, f32, f32)>,
    opened: Option<((i32, i32), Instant)>,
    finger: Option<Touching>,
    keyboard: Option<isize>,
    grab: Grab,
    focus: Option<(isize, Slot, Place)>,
    focus_name: String,
    key_used: bool,
    soft: bool,
    before: isize,
}
pub struct Desk {
    win: isize,
    stage: Stage,
    /// The two have changed places.
    within: bool,
    /// It has the keyboard.
    front: bool,
    /// Minimised: nothing is painted until it comes back.
    asleep: bool,
    /// What has changed since the last painting.
    due: u32,
}

/// The page with that name in the file.
fn page_named(name: &str) -> Page {
    Page::ALL.into_iter().find(|p| format!("{p:?}") == name).unwrap_or(Page::General)
}
/// The page to open: the general one stands for the settings as a whole, so it is the one that was open last.
fn page_wanted(asked: Page, open: Option<Page>, last: &str) -> Page {
    match asked {
        Page::General => open.unwrap_or_else(|| page_named(last)),
        p => p,
    }
}

impl App {
    fn swap_stage(&mut self) {
        let Some(d) = &mut self.desk else { return };
        d.within ^= true;
        let s = &mut d.stage;
        swap(&mut self.screens, &mut s.screens);
        swap(&mut self.shown, &mut s.shown);
        swap(&mut self.st.field, &mut s.field);
        swap(&mut self.hover, &mut s.hover);
        swap(&mut self.edge, &mut s.edge);
        swap(&mut self.pointer, &mut s.pointer);
        swap(&mut self.opened, &mut s.opened);
        swap(&mut self.finger, &mut s.finger);
        swap(&mut self.keyboard, &mut s.keyboard);
        swap(&mut self.grab, &mut s.grab);
        swap(&mut self.focus, &mut s.focus);
        swap(&mut self.focus_name, &mut s.focus_name);
        swap(&mut self.key_used, &mut s.key_used);
        swap(&mut self.soft, &mut s.soft);
        swap(&mut self.before, &mut s.before);
    }
    /// Whether what goes on right now is about the window of the settings.
    pub fn within(&self) -> bool {
        self.desk.as_ref().is_some_and(|d| d.within)
    }
    /// Do something as if the window were the only screen. Nothing happens without one.
    pub fn inside<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        self.desk.as_ref()?;
        if self.within() {
            return Some(f(self));
        }
        self.swap_stage();
        let r = f(self);
        self.swap_stage();
        Some(r)
    }
    /// And the other way round: for the bar and everything else.
    pub fn outside<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        if !self.within() {
            return f(self);
        }
        self.swap_stage();
        let r = f(self);
        self.swap_stage();
        r
    }

    /// The page that somebody could be looking at.
    pub fn settings_page(&self) -> Option<Page> {
        let d = self.desk.as_ref().filter(|d| !d.asleep)?;
        let shown = if d.within { &self.shown } else { &d.stage.shown };
        match shown.panel.as_ref()?.what {
            What::Settings(p) => Some(p),
            _ => None,
        }
    }
    /// Whether a slider is being moved, here or there.
    pub fn sliding(&self) -> bool {
        matches!(self.grab, Grab::Slide(..)) || self.desk.as_ref().is_some_and(|d| matches!(d.stage.grab, Grab::Slide(..)))
    }

    /// Open the settings, or bring them to the front.
    pub fn open_settings(&mut self, page: Page) {
        // The greeting goes on when they are closed again.
        if !matches!(self.panel(), Some(What::Welcome(_))) {
            self.close(false);
        }
        let kept = self.kept.get_or_insert_with(|| store::load(&file(WINDOW))).clone();
        if let Some(h) = self.desk.as_ref().map(|d| d.win) {
            let open = self.inside(|a| match a.panel() {
                Some(What::Settings(p)) => Some(*p),
                _ => None,
            });
            let page = page_wanted(page, open.flatten(), &kept.page);
            if open.flatten() != Some(page) {
                self.inside(|a| a.turn_page(page));
            }
            if !self.run.hands_off {
                smooth_platform::wins::activate(h);
            }
            return;
        }
        let page = page_wanted(page, None, &kept.page);
        if self.make_window(page, &kept).is_err() {
            self.say(tr("Settings"), tr("That did not work"));
        }
    }
    fn make_window(&mut self, page: Page, kept: &Kept) -> windows::core::Result<()> {
        let size = self.st.cfg.general.size / 100.0;
        let place = fit(kept, &frame::rooms(size), self.here(), (settings::W, settings::H));
        let h = frame::open(place.unwrap_or((0, 0, settings::W as i32, settings::H as i32)), &title())?;
        let m = frame::inner(h);
        let o = Overlay::framed(&self.gfx, &self.st, &m, h).inspect_err(|_| win::destroy(h))?;
        let panel = Panel { what: What::Settings(page), monitor: m.id, from: Rect::default() };
        let stage = Stage {
            screens: vec![o],
            shown: Shown { panel: Some(panel), ..Default::default() },
            field: None,
            hover: None,
            edge: None,
            pointer: None,
            opened: None,
            finger: None,
            keyboard: None,
            grab: Grab::None,
            focus: None,
            focus_name: String::new(),
            key_used: false,
            soft: false,
            before: 0,
        };
        self.desk = Some(Box::new(Desk { win: h, stage, within: false, front: false, asleep: false, due: topic::ALL }));
        self.st.zoomed = false;
        self.prepare_settings();
        self.restyle_window();
        // Painted before it is seen, or it would come up empty.
        self.paint_window(topic::ALL);
        frame::show(h, kept.maximized, self.run.hands_off);
        self.window_placed();
        if !self.run.hands_off {
            win::focus(h);
        }
        self.keep_page(page);
        self.later(Tick::Windows, 100);
        Ok(())
    }
    /// Show another page, or end a search for a setting.
    fn turn_page(&mut self, page: Page) {
        self.set_field(None);
        self.shown.tip = None;
        if let Some(p) = &mut self.shown.panel {
            p.what = What::Settings(page);
        }
        self.prepare_settings();
        self.keep_page(page);
        self.dirty |= topic::VIEW;
    }
    fn keep_page(&mut self, page: Page) {
        if page == Page::Ai {
            self.after(Tick::Limits, 0);
        }
        self.remember(|k| k.page = format!("{page:?}"));
    }
    fn remember(&mut self, f: impl FnOnce(&mut Kept)) {
        let k = self.kept.get_or_insert_default();
        let was = k.clone();
        f(k);
        if *k != was {
            self.unsaved.window = true;
            self.after(Tick::Save, 1000);
        }
    }
    pub fn close_settings(&mut self) {
        // What was typed counts, and nothing of it holds the mouse any more.
        let done = self.inside(|a| {
            if !matches!(a.grab, Grab::None) {
                win::capture(None);
                a.let_go();
            }
            a.set_field(None);
        });
        if done.is_none() {
            return;
        }
        self.desk = None;
        self.st.only = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Windows, 100);
        self.later(Tick::Trim, 5000);
    }

    /// Something happened to a window. `Some` gives back what is not about this one.
    pub fn window_event(&mut self, e: Ev) -> Option<Ev> {
        let Some((h, front)) = self.desk.as_ref().map(|d| (d.win, d.front)) else { return Some(e) };
        match e {
            Ev::Frame(w, _) if w != h => {}
            Ev::Frame(_, Change::Close) => self.close_settings(),
            Ev::Frame(_, Change::Placed) => self.window_placed(),
            Ev::Active(w, on) if w == h => {
                if let Some(d) = &mut self.desk {
                    d.front = on;
                }
                // Windows need not tell a program about its own windows.
                self.after(Tick::Windows, 40);
                if !on {
                    self.inside(|a| {
                        a.close_menu();
                        // What is typed now goes elsewhere.
                        a.set_field(None);
                    });
                }
            }
            // Whoever holds the mouse: only one of the two does.
            Ev::Lost => {
                self.inside(|a| a.input(Ev::Lost));
                return Some(Ev::Lost);
            }
            Ev::Key(_) | Ev::Char(_) | Ev::Ime(_) if front => _ = self.inside(|a| a.input(e)),
            Ev::Ask(w, n, a) if w == h => _ = self.inside(|me| me.asked(w, n, a)),
            Ev::Move(w, ..) | Ev::Leave(w) | Ev::Press(w, ..) | Ev::Release(w, ..) | Ev::Wheel(w, ..) | Ev::Touch(w, ..) | Ev::Keyboard(w, _) if w == h => _ = self.inside(|a| a.input(e)),
            e => return Some(e),
        }
        None
    }
    /// What only the window does with an action. `Some` gives back what goes on as usual.
    pub fn window_act(&mut self, a: Act, at: At) -> Option<Act> {
        let Some(h) = self.desk.as_ref().filter(|d| d.within).map(|d| d.win) else { return Some(a) };
        match a {
            Act::Open(What::Settings(p)) | Act::Toggle(What::Settings(p)) => self.turn_page(p),
            Act::Frame(d) => frame::command(h, d),
            // Not in the middle of what is about it.
            Act::Close => win::push(Ev::Frame(h, Change::Close)),
            Act::None | Act::Slide(_) | Act::Open(What::Menu(_)) | Act::Field(_) | Act::Submit(_) => return Some(a),
            a => {
                // A name that is being typed belongs to the place its clock has now.
                if matches!(a, Act::Clock(_) | Act::Town(_)) {
                    self.set_field(None);
                }
                self.outside(|me| me.act(a, At { slot: Slot::Sheet, ..at }));
            }
        }
        None
    }

    /// It was moved, resized, minimised or brought back, or it has to look for its size again.
    pub fn window_placed(&mut self) {
        let Some(d) = &mut self.desk else { return };
        let (h, slept) = (d.win, d.asleep);
        d.asleep = frame::minimized(h);
        if d.asleep {
            if !slept {
                self.later(Tick::Windows, 150);
            }
            return;
        }
        let m = frame::inner(h);
        let was = d.stage.screens.first().map(|s| s.m.id);
        let Some((scaled, sized)) = d.stage.screens.first_mut().map(|s| s.reframe(&self.st, &m)) else { return };
        if let Some(p) = &mut d.stage.shown.panel {
            p.monitor = m.id;
        }
        let zoomed = frame::maximized(h);
        let changed = scaled || sized || std::mem::replace(&mut self.st.zoomed, zoomed) != zoomed || was != Some(m.id);
        if changed {
            self.inside(|a| {
                a.close_menu();
                a.shown.tip = None;
            });
        }
        if scaled {
            self.restyle_window();
        }
        if changed || slept {
            self.paint_window(topic::VIEW);
        }
        if slept || was != Some(m.id) {
            self.later(Tick::Windows, 150);
        }
        self.remember_place(h, m.id, zoomed);
    }
    fn remember_place(&mut self, h: isize, monitor: isize, zoomed: bool) {
        let size = self.st.cfg.general.size / 100.0;
        let room = zoomed.then(|| frame::rooms(size).into_iter().find(|r| r.id == monitor)).flatten();
        let (x, y, w, hi) = frame::whole(h);
        let scale = frame::inner(h).scale * size;
        self.remember(|k| {
            k.maximized = zoomed;
            match room {
                None if !zoomed => (k.x, k.y, k.w, k.h, k.scale) = (x, y, w, hi, scale),
                // Maximised on another screen than it was on before: next time it opens there.
                Some(r) if k.w > 0 && !(r.x..r.x + r.w).contains(&(k.x + k.w / 2)) => k.x = r.x + (r.w - k.w) / 2,
                Some(r) if k.h > 0 && !(r.y..r.y + r.h).contains(&(k.y + k.h / 2)) => k.y = r.y + (r.h - k.h).max(0) / 2,
                _ => {}
            }
        });
    }
    /// Colours, words or the scaling changed.
    pub fn restyle_window(&mut self) {
        // A picture of the wallpaper would have to follow the window around.
        let solid = self.plain_window();
        let Some(d) = &mut self.desk else { return };
        frame::dress(d.win, &title(), self.st.pal.dark);
        for s in &mut d.stage.screens {
            let _ = s.restyle(&self.st, self.motion, solid, None);
        }
        d.due = topic::ALL;
    }
    /// Repaint what changed. Says whether that worked.
    pub fn paint_window(&mut self, dirty: u32) -> bool {
        let Some(d) = &mut self.desk else { return true };
        d.due |= dirty;
        if d.asleep || d.due == 0 {
            return true;
        }
        let (h, due) = (d.win, std::mem::take(&mut d.due));
        let done = self.inside(|a| {
            let paint = |a: &mut App, what| a.screens.iter_mut().all(|s| s.refresh(&a.st, a.motion, &a.shown, what).is_ok());
            let mut done = paint(a, due);
            a.check_focus();
            if a.renew_tip() {
                done &= paint(a, topic::VIEW);
            }
            a.shape_window(h);
            crate::uia::publish(a);
            done
        });
        done.unwrap_or(true)
    }
    /// Finish what was scheduled there. Returns when to look again.
    pub fn tick_window(&mut self, now: Instant) -> Option<Instant> {
        let d = self.desk.as_mut().filter(|d| !d.asleep)?;
        d.stage.screens.iter_mut().filter_map(|s| s.tick(now)).min()
    }
    /// Tell Windows where the title bar is.
    fn shape_window(&self, h: isize) {
        let Some(s) = self.screens.first() else { return };
        let k = s.scale;
        // While a menu is open, a click anywhere closes it.
        let head = if self.shown.menu.is_some() { 0.0 } else { settings::HEAD * k };
        let spots = s.surface(Slot::Sheet).map(|f| &f.page.out.spots[..]).unwrap_or_default();
        let taken = spots.iter().map(|p| (rect(p.r.x * k, p.r.y * k, p.r.w * k, p.r.h * k), matches!(p.act, Act::Frame(Decor::Maximize)))).collect();
        let (_, _, w, hi) = frame::whole(h);
        // Beside what is ours there are the edges to be grabbed.
        let around = |all: i32, ours: i32| (all - ours).max(0);
        let least = ((settings::LEAST.0 * k) as i32 + around(w, s.m.w), (settings::LEAST.1 * k) as i32 + around(hi, s.m.h));
        frame::shape(Shape { head, taken, least });
    }
}
fn title() -> String {
    format!("{} - {}", tr("Settings"), smooth_core::APP)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_is_found_by_its_name_again() {
        for p in Page::ALL {
            assert_eq!(page_named(&format!("{p:?}")), p);
        }
        assert_eq!(page_named("Gone"), Page::General);
    }
    #[test]
    fn the_settings_open_where_they_were_left() {
        assert_eq!(page_wanted(Page::General, None, "Keys"), Page::Keys);
        assert_eq!(page_wanted(Page::General, None, ""), Page::General);
        assert_eq!(page_wanted(Page::General, Some(Page::Look), "Keys"), Page::Look, "opening them again does not turn the page");
        assert_eq!(page_wanted(Page::Islands, Some(Page::Look), "Keys"), Page::Islands);
    }
}
