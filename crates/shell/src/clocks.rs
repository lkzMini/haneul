//! Clocks of other time zones: what the island shows of them, and how they are changed in the settings.
use crate::app::{App, Tick};
use crate::state::{ClockAct, Field, State, What, WorldClock};
use crate::views::topic;
use smooth_core::config::{Config, Island};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::world_clocks::{difference_text, show, ClockEntry, Day, Shown};
use smooth_platform::{util, zones};

/// So many zones are offered for what was typed.
pub const FOUND: usize = 20;

impl WorldClock {
    /// What it says now. Nothing for a zone Windows does not know.
    pub fn shown(&self, st: &State) -> Option<Shown> {
        let here = st.offset;
        Some(show(st.now - here as i64 * 60, here, self.offset?, st.h24(), false))
    }
    /// Everything about it in words.
    pub fn words(&self, st: &State) -> String {
        let Some(s) = self.shown(st) else { return [&self.name, tr("Windows does not know this time zone")].join(" · ") };
        let day = match s.day {
            Day::BeforeYesterday => tr("Two days ago"),
            Day::Yesterday => tr("Yesterday"),
            Day::Today => "",
            Day::Tomorrow => tr("Tomorrow, there"),
            Day::AfterTomorrow => tr("In two days"),
        };
        let difference = difference_text(s.difference);
        [&self.name, &s.time, day, &difference].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}
/// Another day in short, as on timetables.
pub fn day_mark(d: Day) -> &'static str {
    match d {
        Day::BeforeYesterday => "−2",
        Day::Yesterday => "−1",
        Day::Today => "",
        Day::Tomorrow => "+1",
        Day::AfterTomorrow => "+2",
    }
}

/// The zones that fit what was typed and have no clock yet.
pub fn found(st: &State) -> Vec<&zones::Zone> {
    let q = st.draft(Field::Zone).trim();
    let there = |id: &str| st.cfg.clocks.list.iter().any(|c| c.zone.eq_ignore_ascii_case(id));
    st.zones.iter().filter(|z| !q.is_empty() && !there(&z.id) && smooth_core::search::mentions(q, &[&z.name, &z.english, &z.id])).take(FOUND).collect()
}

/// Change the list. The first clock brings the island, and the last one takes it away.
pub fn change(c: &mut Config, act: &ClockAct) {
    let before = c.clocks.list.len();
    let list = &mut c.clocks.list;
    match act {
        ClockAct::Add(label, zone) => list.push(ClockEntry { label: label.clone(), zone: zone.clone() }),
        ClockAct::Remove(i) if *i < before => drop(list.remove(*i)),
        ClockAct::Swap(a, b) if *a.max(b) < before => list.swap(*a, *b),
        _ => {}
    }
    match (before, list.len()) {
        (0, 1..) => c.bar.place_clocks(),
        (1.., 0) => c.bar.put(Island::Clocks, None),
        _ => {}
    }
}

impl App {
    /// Look at the clocks again, and with `anew` also at what Windows knows of the zones. That takes a tenth of a second, so
    /// somebody else does it. Without a clock there is nothing to do.
    pub fn look_at_clocks(&mut self, anew: bool) {
        let list = self.st.cfg.clocks.list.clone();
        if list.is_empty() {
            self.st.clocks.clear();
            return;
        }
        if anew || self.st.zones.is_empty() {
            self.later(Tick::Zones, 100);
        }
        if self.st.zones.is_empty() {
            return;
        }
        let utc = util::now();
        let clock = |c: &ClockEntry| {
            let zone = self.st.zones.iter().find(|z| z.id.eq_ignore_ascii_case(&c.zone));
            let name = Some(c.label.as_str()).filter(|l| !l.is_empty()).or(zone.map(|z| z.city(""))).unwrap_or(&c.zone);
            WorldClock { name: name.into(), offset: zone.and_then(|z| z.offset(utc)) }
        };
        let clocks = list.iter().map(clock).collect();
        (self.st.offset, self.st.clocks) = (zones::here(utc), clocks);
        self.dirty |= topic::CLOCK;
    }
    /// What the settings need to know: every zone, and the names in their fields.
    pub fn prepare_clocks(&mut self) {
        if self.st.zones.is_empty() {
            self.later(Tick::Zones, 0);
        }
        self.st.drafts.remove(&Field::Zone);
        self.name_clocks();
    }
    pub fn zones_came(&mut self, all: Vec<zones::Zone>) {
        self.st.zones = all;
        self.look_at_clocks(false);
        self.dirty |= topic::VIEW;
    }
    pub fn name_clocks(&mut self) {
        for (i, c) in self.st.cfg.clocks.list.iter().enumerate() {
            self.st.drafts.insert(Field::Clock(i as u16), TextBox::new(&c.label));
        }
    }
    pub fn clock_act(&mut self, act: ClockAct) {
        // A name that is being typed belongs to the place its clock has now.
        self.set_field(None);
        if matches!(act, ClockAct::Add(..)) {
            self.st.drafts.remove(&Field::Zone);
        }
        self.set(|c| change(c, &act));
        self.dirty |= topic::EDIT | topic::VIEW;
    }
    pub fn add_found_clock(&mut self) {
        let q = self.st.draft(Field::Zone).to_string();
        if let Some((label, zone)) = found(&self.st).first().map(|z| (z.city(&q).to_string(), z.id.clone())) {
            self.clock_act(ClockAct::Add(label, zone));
        }
    }
    /// Whether the settings are open, where the clocks have their names.
    pub fn names_clocks(&self) -> bool {
        matches!(self.panel(), Some(What::Settings(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Zone;

    #[test]
    fn the_island_comes_with_the_first_clock_and_goes_with_the_last() {
        let mut c = Config::default();
        assert_eq!(c.bar.zone(Island::Clocks), None);
        let add = |z: &str| ClockAct::Add(z.into(), z.into());
        change(&mut c, &add("A"));
        let row = c.bar.row(Zone::Middle);
        let at = |i| row.iter().position(|x| *x == i).unwrap();
        assert_eq!(at(Island::Clocks) + 1, at(Island::Status));
        // Who switched it off keeps it off with the next one.
        c.bar.put(Island::Clocks, None);
        change(&mut c, &add("B"));
        assert_eq!(c.bar.zone(Island::Clocks), None);
        c.bar.put(Island::Clocks, Some(Zone::Left));
        change(&mut c, &ClockAct::Swap(0, 1));
        assert_eq!(c.clocks.list.iter().map(|x| x.zone.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        for odd in [ClockAct::Swap(1, 2), ClockAct::Remove(2)] {
            change(&mut c, &odd);
        }
        change(&mut c, &ClockAct::Remove(0));
        assert_eq!((c.clocks.list.len(), c.bar.zone(Island::Clocks)), (1, Some(Zone::Left)));
        change(&mut c, &ClockAct::Remove(0));
        assert_eq!(c.bar.zone(Island::Clocks), None);
    }
}
