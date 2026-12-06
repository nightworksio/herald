//! A route's quiet hours: the windows it holds what comes in, and how what
//! it held is announced once they end (ADR-0096).

use jiff::Timestamp;
use std::cmp::Ordering;

use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::kind::Kind;
use crate::matching::Match;
use crate::pending::LONGEST_HOLD;

/// How many held events one announcement takes where `most` is absent.
pub const QUIET_MOST: usize = 50;

/// The most held events `most` may let one announcement take.
pub const QUIET_MOST_ALLOWED: usize = 100;

/// The days `weekends` keeps quiet all day.
pub const WEEKEND: [Weekday; 2] = [Weekday::Saturday, Weekday::Sunday];

/// How many days before today a quiet span that holds now may have begun:
/// one beginning the day before and ending the day after, as a window across
/// midnight begun on a weekend day does.
const BEGUN: usize = 2;

/// How what a route held in its quiet hours is announced when they end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum QuietDeliver {
    /// As one group through the route's template, `most` events a message.
    #[default]
    One,
    /// One by one, in the order they came, as the route announces each.
    Each,
}

/// Whether a route's quiet hours hold an edit of a post it made before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum QuietEdits {
    /// Edits go through at once.
    #[default]
    Send,
    /// Edits are held with everything else.
    Hold,
}

/// One window of quiet hours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietWindow {
    /// The wall-clock time it begins at.
    pub from: Time,
    /// The wall-clock time it ends at, the next day where it is not after
    /// `from`.
    pub to: Time,
    /// The days it begins on, every day where empty.
    pub days: Vec<Weekday>,
    /// Whether Saturday and Sunday are quiet all day, and it begins on
    /// them too.
    pub weekends: bool,
    /// The time zone its times and days are read in.
    pub zone: TimeZone,
}

/// A span of quiet time: when it begins, when it ends, and the zone its end
/// is told in.
type Span<'a> = (Timestamp, Timestamp, &'a TimeZone);

impl QuietWindow {
    /// The spans of quiet time that begin on `date`: the whole day where it
    /// is a weekend day `weekends` keeps quiet, and the window where it
    /// begins that day. A wall-clock time a change of offset skips is met
    /// once the clock passes it, one it repeats at its first passing.
    fn spans(&self, date: Date) -> Vec<Span<'_>> {
        let weekend = self.weekends && WEEKEND.contains(&date.weekday());
        let begins = weekend || self.days.is_empty() || self.days.contains(&date.weekday());
        let next = date.tomorrow().ok();
        let whole = weekend
            .then(|| Some((self.at(date, Time::MIN)?, self.at(next?, Time::MIN)?)))
            .flatten();
        let window = begins
            .then(|| {
                let ends = match self.to.cmp(&self.from) {
                    Ordering::Greater => Some(date),
                    _ => next,
                };
                Some((self.at(date, self.from)?, self.at(ends?, self.to)?))
            })
            .flatten();
        whole
            .into_iter()
            .chain(window)
            .map(|(begins, ends)| (begins, ends, &self.zone))
            .collect()
    }

    /// The instant `time` on `date` is in its zone.
    fn at(&self, date: Date, time: Time) -> Option<Timestamp> {
        date.to_datetime(time)
            .to_zoned_datetime(self.zone.clone())
            .ok()
            .map(|zoned| zoned.timestamp())
    }
}

/// What a route's quiet hours never hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Urgent {
    /// Every event of a kind.
    Kind(Kind),
    /// Every event a match takes, as a route's `match` takes it.
    Matching(Match),
}

impl Urgent {
    /// Whether it keeps `event` from being held.
    #[must_use]
    pub fn takes(&self, event: &Event) -> bool {
        match self {
            Self::Kind(kind) => event.kind() == kind,
            Self::Matching(matching) => matching.takes(event),
        }
    }
}

/// A route's quiet hours, and what becomes of what comes in them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quiet {
    /// Its windows, one at least.
    pub windows: Vec<QuietWindow>,
    /// How what was held is announced when they end.
    pub deliver: QuietDeliver,
    /// What is never held: kinds, and the events matches take.
    pub urgent: Vec<Urgent>,
    /// How many held events one announcement takes.
    pub most: usize,
    /// Whether an edit of a post the route made before is held.
    pub edits: QuietEdits,
}

impl Quiet {
    /// What is never held where `urgent` is absent.
    #[must_use]
    pub fn urgent_default() -> Vec<Urgent> {
        vec![Urgent::Kind(Kind::ALERT)]
    }

    /// Whether it holds `event`: none of `urgent` takes it.
    #[must_use]
    pub fn holds(&self, event: &Event) -> bool {
        !self.urgent.iter().any(|urgent| urgent.takes(event))
    }

    /// Whether it may hold an event of `kind`: `urgent` names no such
    /// kind, though a match of it may take some of its events.
    #[must_use]
    pub fn may_hold(&self, kind: &Kind) -> bool {
        !self.urgent.contains(&Urgent::Kind(kind.clone()))
    }

    /// When the quiet time `now` is in ends, and the zone the end is told
    /// in, where `now` is in one: every span that begins before the end
    /// joins it, so a night running into a quiet weekend ends with the
    /// weekend, and no end lies more than [`LONGEST_HOLD`] after `now`.
    #[must_use]
    pub fn until(&self, now: Timestamp) -> Option<(Timestamp, &TimeZone)> {
        let longest = now.checked_add(LONGEST_HOLD).unwrap_or(Timestamp::MAX);
        let mut spans = self.spans_around(now);
        spans.sort_by_key(|(begins, _, _)| *begins);
        let mut ending: Option<(Timestamp, &TimeZone)> = None;
        for (begins, ends, zone) in spans {
            match ending {
                None if begins <= now && now < ends => ending = Some((ends, zone)),
                Some(current) if begins <= current.0 => {
                    ending = Some(std::cmp::max_by_key(current, (ends, zone), |(end, _)| *end));
                }
                _ => {}
            }
        }
        ending.map(|(end, zone)| (end.min(longest), zone))
    }

    /// Every span of each window that begins from [`BEGUN`] days before
    /// `now`'s day until the day [`LONGEST_HOLD`] after it.
    fn spans_around(&self, now: Timestamp) -> Vec<Span<'_>> {
        let latest = now.checked_add(LONGEST_HOLD).unwrap_or(Timestamp::MAX);
        self.windows
            .iter()
            .flat_map(|window| {
                let today = now.to_zoned_datetime(window.zone.clone()).date();
                let last = latest.to_zoned_datetime(window.zone.clone()).date();
                let first = (0..BEGUN).try_fold(today, |date, _| date.yesterday().ok());
                std::iter::successors(first, |date| date.tomorrow().ok())
                    .take_while(|date| *date <= last)
                    .flat_map(|date| window.spans(date))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// How the end of quiet hours is told: its wall-clock time and its zone,
/// such as "08:00 Europe/Amsterdam".
#[must_use]
pub fn told_until(until: Timestamp, zone: &TimeZone) -> String {
    let wall = until.to_zoned_datetime(zone.clone());
    format!(
        "{:02}:{:02} {}",
        wall.hour(),
        wall.minute(),
        zone.iana_name().unwrap_or(crate::report::UTC)
    )
}

#[cfg(test)]
mod tests;
