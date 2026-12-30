//! The Start menu of Windows, when it opens although the key is ours. The keyboard hook hears nothing while a program that
//! runs as administrator is in front, and some games see to it that nobody else hears their keys. But Windows tells
//! everybody which window comes to the front, its own Start too. Then that one is closed and ours takes its place. Unless it
//! was asked for, with Ctrl+Win.
use crate::app::{App, Tick};
use smooth_platform::{keys, taskbar, wins};
use std::time::{Duration, Instant};

/// Ours and theirs opened so close to each other that it was one press of the key.
const TOGETHER: Duration = Duration::from_millis(800);
/// Ours closed because theirs came, not for another reason some time ago.
const JUST_NOW: Duration = Duration::from_millis(500);
/// Theirs comes to the front before it can be seen, and takes a moment to go.
const TRIES: u32 = 15;
/// How long theirs may take to come when it was asked for.
const ON_ITS_WAY: Duration = Duration::from_secs(3);
/// It takes a while to go, and in that time the command to close it would open it again.
const GOING: Duration = Duration::from_millis(300);
/// So long to look whether one that was opened by mistake still comes.
const LATE: Duration = Duration::from_millis(1000);

/// What comes after theirs is gone.
struct Next {
    ours: bool,
    /// Once theirs is gone, a program that runs as administrator is in front again, and nobody takes the keyboard from it
    /// without this.
    _right: keys::Right,
}
#[derive(Default)]
pub struct Theirs {
    /// When our Start opened.
    came: Option<Instant>,
    /// When it closed, and how long it had been open.
    went: Option<(Instant, Duration)>,
    next: Option<Next>,
    tries: u32,
    /// Ctrl+Win became another shortcut after theirs was opened: since when it has to go, and when it was last told to.
    unwanted: Option<(Instant, Option<Instant>)>,
    /// When it was opened because somebody asked for it, and whether it has come.
    wanted: Option<(Instant, bool)>,
}
impl Theirs {
    /// Is theirs there because it was asked for? `front`: it is the one in front.
    fn is_wanted(&mut self, front: bool) -> bool {
        let Some((since, came)) = &mut self.wanted else { return false };
        let coming = !*came && since.elapsed() < ON_ITS_WAY;
        if front && (*came || coming) {
            *came = true;
            return true;
        }
        if !coming {
            self.wanted = None;
        }
        false
    }
    /// Whether to close the one that was opened by mistake now. `None` once that is settled. A shortcut may close it as well.
    fn goes(&mut self, open: bool, now: Instant) -> Option<bool> {
        let (since, told) = self.unwanted?;
        let quiet = told.is_none_or(|t| now.duration_since(t) >= GOING);
        if now.duration_since(since) >= 2 * LATE || !open && quiet && (told.is_some() || now.duration_since(since) >= LATE) {
            (self.unwanted, self.wanted) = (None, None);
            return None;
        }
        if open && quiet {
            self.unwanted = Some((since, Some(now)));
        }
        Some(open && quiet)
    }
    pub fn opened(&mut self) {
        self.wanted = None;
        self.came = Some(Instant::now());
    }
    pub fn closed(&mut self) {
        self.went = self.came.take().map(|t| (Instant::now(), t.elapsed()));
    }
    /// How long ours had been open when theirs came.
    fn ours(&self) -> Option<Duration> {
        self.came.map(|t| t.elapsed()).or(self.went.filter(|w| w.0.elapsed() < JUST_NOW).map(|w| w.1))
    }
}
/// Ours was there already, so the key was meant to close it.
fn meant_to_close(ours: Option<Duration>) -> bool {
    ours.is_some_and(|t| t >= TOGETHER)
}

impl App {
    /// Ctrl+Win was pressed: open the Start menu of Windows, or close it if it is open.
    pub fn ask_for_theirs(&mut self) {
        if self.run.trial || self.run.hands_off || self.playing {
            return;
        }
        self.close(false);
        // One that is open is there because it was wanted, until it is gone.
        (self.theirs.unwanted, self.theirs.wanted) = (None, Some((Instant::now(), wins::start_open())));
        keys::open_windows_start();
    }
    /// It was another shortcut after all.
    pub fn take_theirs_back(&mut self) {
        self.theirs.unwanted = Some((Instant::now(), None));
        self.look_at_theirs();
    }
    pub fn look_at_theirs(&mut self) {
        if let Some(close) = self.theirs.goes(wins::start_open(), Instant::now()) {
            if close {
                taskbar::close_start();
            }
            self.later(Tick::Theirs, 40);
        }
    }
    /// Another window came to the front, or it is time for another look.
    pub fn replace_start(&mut self) {
        let welcome = !self.st.cfg.general.win_key || self.st.cfg.search.windows_start;
        let wanted = self.theirs.wanted.is_some() && {
            // The keyboard goes from one of its windows to the next, and for a moment nowhere.
            let there = wins::start_host(wins::foreground()) || wins::start_open();
            self.theirs.is_wanted(there)
        };
        if self.run.trial || self.run.hands_off || welcome || wanted || self.theirs.unwanted.is_some() || self.theirs.next.is_none() && !wins::start_host(wins::foreground()) {
            self.theirs.tries = 0;
            return;
        }
        let open = wins::start_open();
        if let (Some(next), false) = (&self.theirs.next, open) {
            if next.ours {
                self.open(self.st.start(), Some(self.here()), None);
            }
            (self.theirs.next, self.theirs.tries) = (None, 0);
        } else if self.theirs.tries >= TRIES {
            // Their search may have the keyboard without being seen, when nobody else wants it.
            self.theirs.next = None;
        } else {
            self.theirs.tries += 1;
            if open && self.theirs.next.is_none() {
                self.theirs.next = Some(Next { ours: !meant_to_close(self.theirs.ours()), _right: keys::Right::earn() });
                taskbar::close_start();
            }
            self.after(Tick::Start, 30);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theirs_stays_when_it_was_asked_for() {
        let mut t = Theirs::default();
        assert!(!t.is_wanted(true), "nobody asked");
        // Other windows may come to the front before it does.
        t.wanted = Some((Instant::now(), false));
        assert!(!t.is_wanted(false) && t.is_wanted(true) && t.is_wanted(true));
        // For as long as it is there, and not the next time.
        t.wanted = Instant::now().checked_sub(ON_ITS_WAY).map(|s| (s, true));
        assert!(t.is_wanted(true) && !t.is_wanted(false) && !t.is_wanted(true));
        // It never came.
        t.wanted = Instant::now().checked_sub(ON_ITS_WAY).map(|s| (s, false));
        assert!(!t.is_wanted(true) && t.wanted.is_none());
        // Ours took its place.
        t.wanted = Some((Instant::now(), true));
        t.opened();
        assert!(!t.is_wanted(true));
    }
    #[test]
    fn what_was_opened_by_mistake_goes_once() {
        let (mut t, start) = (Theirs::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(t.goes(true, start), None, "nobody wants it to go");
        // It comes a moment later, and takes another to go. Told twice, it would open again.
        t.unwanted = Some((start, None));
        let seen = [(0, false, false), (80, true, true), (120, true, false), (300, true, false), (340, false, false)];
        assert!(seen.iter().all(|(ms, open, close)| t.goes(*open, at(*ms)) == Some(*close)));
        assert!(t.goes(false, at(380)).is_none() && t.unwanted.is_none());
        // The shortcut had closed it at the same moment, so it was opened again.
        t.unwanted = Some((start, None));
        assert_eq!([(0, true), (40, false), (200, true), (300, true)].map(|(ms, open)| t.goes(open, at(ms))), [Some(true), Some(false), Some(false), Some(true)]);
        // It never comes, or never goes.
        t.unwanted = Some((start, None));
        assert_eq!([(900, false), (1000, false)].map(|(ms, open)| t.goes(open, at(ms))), [Some(false), None]);
        t.unwanted = Some((start, None));
        assert_eq!(t.goes(true, at(2000)), None);
    }
    #[test]
    fn the_key_opens_ours_and_closes_it_again() {
        let mut t = Theirs::default();
        assert!(!meant_to_close(t.ours()));
        // Both came from one press: ours stays, even if theirs has closed it.
        t.opened();
        assert!(t.ours().is_some() && !meant_to_close(t.ours()));
        t.closed();
        assert!(t.ours().is_some() && !meant_to_close(t.ours()));
        // It had been there for long.
        t.went = Some((Instant::now(), Duration::from_secs(3)));
        assert!(meant_to_close(t.ours()));
        t.went = Instant::now().checked_sub(JUST_NOW).map(|w| (w, Duration::from_secs(3)));
        assert!(!meant_to_close(t.ours()), "closed for another reason");
    }
}
