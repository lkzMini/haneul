//! What the islands of a wide panel show: all they have, not only a sign.
use crate::state::Page;
use crate::state::{Act, State, What};
use crate::ui::{g, Kind, Ui};
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

/// How wide such a panel is, in units of the interface.
pub const PANEL_W: f32 = 240.0;
/// How many tasks fit on it; the rest are in the home panel.
const TASKS: usize = 6;
const PAD: f32 = 12.0;
const HEAD: f32 = 28.0;
const ROW: f32 = 28.0;
const CLOCK: f32 = 66.0;

fn open_tasks(st: &State) -> impl Iterator<Item = (usize, &smooth_core::store::Todo)> {
    st.todos.iter().enumerate().filter(|t| !t.1.done)
}

/// How tall the card of an island is. 0: it has nothing to show and is left out.
pub fn height(st: &State, i: Island) -> f32 {
    let inner = match i {
        Island::Clocks => st.clocks.len() as f32 * CLOCK,
        Island::Todo => match open_tasks(st).count() {
            0 => HEAD + ROW,
            n => HEAD + n.min(TASKS) as f32 * ROW + if n > TASKS { 20.0 } else { 0.0 },
        },
        Island::Timer => HEAD + 44.0 + if st.timer.is_some() { 36.0 } else { 0.0 },
        Island::Music => HEAD + if st.track.is_some() { 80.0 } else { ROW },
        _ => 0.0,
    };
    if inner > 0.0 {
        inner + 2.0 * PAD
    } else {
        0.0
    }
}

pub fn draw(ui: &mut Ui, i: Island, r: Rect) {
    let mut a = r.inset(PAD + 2.0, PAD);
    match i {
        Island::Clocks => clocks(ui, a),
        Island::Todo => tasks(ui, a),
        Island::Timer => {
            head(ui, &mut a, tr("Timer"));
            timer(ui, a)
        }
        Island::Music => {
            head(ui, &mut a, tr("Music"));
            music(ui, a)
        }
        _ => {}
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str) {
    let r = a.cut_top(HEAD);
    ui.text(title, rect(r.x, r.y + 2.0, r.w, 18.0), 12.5, 600, ui.c.dim);
}

fn clocks(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for clock in &st.clocks {
        let r = a.cut_top(CLOCK);
        let shown = clock.shown(st);
        let time = shown.as_ref().map_or("–".to_string(), |s| s.time.clone());
        let day = shown.as_ref().map_or("", |s| crate::clocks::day_mark(s.day));
        ui.text(&clock.name, rect(r.x, r.y + 2.0, r.w, 18.0), 12.5, 600, c.dim);
        ui.text(&time, rect(r.x, r.y + 20.0, r.w, 40.0), 32.0, 600, c.text);
        ui.right(day, rect(r.x, r.y + 2.0, r.w, 18.0), 12.0, 600, c.accent);
        let s = ui.spot(r, &clock.words(st), 11.0, Act::Toggle(What::Settings(Page::Islands)));
        s.tip = Some(clock.words(st));
    }
}

fn tasks(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let r = a.cut_top(HEAD);
    let count = open_tasks(st).count();
    ui.text(tr("To do"), rect(r.x, r.y + 2.0, r.w, 18.0), 12.5, 600, c.dim);
    ui.icon_button(rect(r.right() - 24.0, r.y - 2.0, 26.0, 26.0), g::ADD, tr("Add a to-do"), Act::Todos);
    if count == 0 {
        return ui.text(tr("All done"), a.cut_top(ROW), 13.0, 400, c.faint);
    }
    for (i, t) in open_tasks(st).take(TASKS) {
        let mut row = a.cut_top(ROW);
        ui.spot(row, &t.text, 8.0, Act::TodoDone(i));
        let ring = row.cut_left(18.0);
        ui.p.ring(ring.cx(), ring.cy() - 1.0, 6.5, 1.4, 0.0, c.faint, c.faint);
        row.cut_left(8.0);
        ui.text(&t.text, rect(row.x, row.y + 4.0, row.w, 19.0), 13.0, 400, c.text);
    }
    if count > TASKS {
        ui.text(&format!("+{}", count - TASKS), a.cut_top(20.0), 12.0, 600, c.faint);
    }
}

fn timer(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut top = a.cut_top(44.0);
    let Some(t) = &st.timer else {
        let n = st.cfg.home.timers.into_iter().count() as f32;
        let each = (top.w - n * 6.0) / (n + 1.0);
        for n in st.cfg.home.timers {
            let label = format!("{n}{}", tr("min"));
            ui.button(rect(top.x, top.y + 6.0, each, 32.0), None, &label, Kind::Normal, Act::Timer(n * 60));
            top.cut_left(each + 6.0);
        }
        ui.icon_button(rect(top.x, top.y + 6.0, each, 32.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch);
        return;
    };
    let (time, full) = t.shown();
    let ring = top.cut_left(36.0);
    ui.p.ring(ring.cx(), ring.cy(), 14.0, 3.2, full, c.accent, c.track);
    top.cut_left(12.0);
    ui.text(&time, rect(top.x, top.y + 6.0, top.w, 34.0), 26.0, 600, c.text);
    let mut keys = a.cut_top(36.0);
    let (glyph, label) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    let each = (keys.w - 8.0) / 2.0;
    ui.button(keys.cut_left(each).inset(0.0, 2.0), Some(glyph), label, Kind::Normal, Act::TimerPause);
    keys.cut_left(8.0);
    ui.button(keys.inset(0.0, 2.0), Some(g::CLOSE), tr("End"), Kind::Normal, Act::TimerStop);
}

fn music(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return ui.text(tr("Nothing is playing"), a.cut_top(ROW), 13.0, 400, c.faint) };
    ui.text(&t.title, a.cut_top(20.0), 14.0, 600, c.text);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(artist, a.cut_top(18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let keys = a.cut_top(34.0);
    let key = |x: f32| rect(keys.cx() + x - 17.0, keys.y, 34.0, 34.0);
    if t.can_prev {
        ui.icon_button(key(-46.0), g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
    }
    let (glyph, label) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    ui.icon_button(key(0.0), glyph, label, Act::Media(Cmd::Toggle));
    if t.can_next {
        ui.icon_button(key(46.0), g::NEXT, tr("Next"), Act::Media(Cmd::Next));
    }
}
