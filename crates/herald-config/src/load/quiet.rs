//! Quiet hours on a destination, for every route to it, or on a route,
//! which wins (ADR-0096).

use std::collections::BTreeSet;
use std::ops::Range;

use herald_core::{
    Kind, QUIET_MOST, QUIET_MOST_ALLOWED, Quiet, QuietDeliver, QuietWindow, Urgent, zone,
};
use jiff::civil::Time;
use jiff::tz::TimeZone;
use toml::Spanned;

use herald_kinds::Placed;

use super::route::Matchable;
use super::{Loader, list};
use crate::file::{MatchFile, QuietFile, QuietsFile, RouteQuietFile, UrgentFile};

/// Why a route to a herald feed keeps no quiet hours.
const FED: &str = "a herald feed or push publishes each event as an envelope of its own, so it holds none for quiet hours; remove quiet, or say quiet = false on this route";

/// Why a route announcing each project as an actor of its own announces
/// no quiet hours' events as one.
const ACTING: &str = "the route announces each project as an actor of its own, so what its quiet hours held has no one actor to announce it as one; give deliver = \"each\"";

/// Why a destination's `quiet` is no boolean.
const UNKEPT: &str = "a destination's quiet hours are a table with between, or a list of them; say quiet = false on a route to keep none there";

/// Why a match in `urgent` that narrows by nothing is refused.
const UNNARROWED: &str = "a match in urgent narrows by nothing, so nothing would be held; name what is urgent, or give quiet = false";

/// Why a match in `urgent` names no areas.
const UNZONED: &str = "urgent takes what an event carries, and a pull request's areas are read for a route's match alone; remove areas";

/// How a match in `urgent` names the kinds it may take, and what they
/// carry.
const URGENT_TAKES: (&str, &str) = ("of this config", "the kinds");

/// Why `quiet = true` keeps no quiet hours.
const UNNAMED: &str =
    "quiet = true names no window; give a table with between, a list of them, or false";

/// The wall-clock time `text` writes as "HH:MM", where it writes one.
pub(super) fn clock(text: &str) -> Option<Time> {
    text.split_once(':')
        .filter(|(hours, minutes)| hours.len() == 2 && minutes.len() == 2)
        .and_then(|(hours, minutes)| Some((hours.parse().ok()?, minutes.parse().ok()?)))
        .and_then(|(hours, minutes)| Time::new(hours, minutes, 0, 0).ok())
}

/// Why the zone `name` cannot be read, with `example` as a zone to give.
pub(super) fn unzoned(name: &str, example: &str) -> String {
    unzoned_in(name, example, herald_core::report::ZONES_BUNDLED)
}

/// Why the zone `name` cannot be read by a build that bundles the IANA
/// database where `bundled` says, with `example` as a zone to give.
fn unzoned_in(name: &str, example: &str, bundled: bool) -> String {
    if bundled {
        format!(
            "there is no time zone \"{name}\"; name one as the IANA database does, such as zone = \"{example}\", or \"UTC\""
        )
    } else {
        format!(
            "this build bundles no time zone database (herald-core's tzdb feature), so it reads no zone \"{name}\"; give zone = \"UTC\", or use a build with the tzdb feature"
        )
    }
}

/// Whether `matching`, or what it never takes, names areas.
fn zoned(matching: &MatchFile) -> bool {
    !matching.areas.is_empty()
        || matching
            .not
            .as_ref()
            .is_some_and(|not| !not.get_ref().areas.is_empty())
}

impl Loader<'_> {
    /// A destination's quiet hours, `quiet` written at `path`: none where
    /// it gives none, and `Err` where they are not sound.
    pub(super) fn quiet_hours(
        &mut self,
        quiet: Option<RouteQuietFile>,
        (path, span): (&str, &Range<usize>),
    ) -> Result<Option<Quiet>, ()> {
        let at = format!("{path}.quiet");
        match quiet {
            None => Ok(None),
            Some(RouteQuietFile::Off(_)) => {
                self.error(span, &at, UNKEPT);
                Err(())
            }
            Some(RouteQuietFile::Kept(file)) => self.quiet(file, (&at, span)).map(Some).ok_or(()),
        }
    }

    /// The quiet hours a route keeps: its own where it gives them, none
    /// where it says `false`, its destination's `inherited` otherwise; each
    /// refused where the route at `path` and `span` is one to a herald feed
    /// (`feeds`), or announces each project as an actor of its own, as its
    /// `options` say, and delivers what was held as one. `Err` where they
    /// are not sound.
    pub(super) fn route_quiet(
        &mut self,
        file: Option<RouteQuietFile>,
        inherited: Option<&Quiet>,
        (path, span, options, feeds): (&str, &Range<usize>, &Placed, bool),
    ) -> Result<Option<Quiet>, ()> {
        let at = format!("{path}.quiet");
        let quiet = match file {
            None => inherited.cloned(),
            Some(RouteQuietFile::Off(true)) => {
                self.error(span, &at, UNNAMED);
                return Err(());
            }
            Some(RouteQuietFile::Off(false)) => None,
            Some(RouteQuietFile::Kept(kept)) => {
                let preset = self.preset_written(&kept);
                let quiet = self.quiet(kept, (&at, span)).ok_or(())?;
                if let Some(told) = preset {
                    self.urgent_kept(&quiet, inherited, (&at, &told))
                        .then_some(())
                        .ok_or(())?;
                }
                Some(quiet)
            }
        };
        let Some(quiet) = quiet else {
            return Ok(None);
        };
        let acting = options.names("").is_some();
        let refused = [
            (feeds, FED),
            (acting && quiet.deliver == QuietDeliver::One, ACTING),
        ];
        let mut sound = true;
        for (_, why) in refused.into_iter().filter(|(refused, _)| *refused) {
            self.error(span, &at, why);
            sound = false;
        }
        if sound { Ok(Some(quiet)) } else { Err(()) }
    }

    /// Where `kept` tells its urgent kinds, where a preset writes it: its
    /// first window's `urgent`, or its `between` where it gives none.
    fn preset_written(&self, kept: &QuietsFile) -> Option<Range<usize>> {
        let first = kept.first()?;
        let told = first
            .urgent
            .as_ref()
            .map_or_else(|| first.between.span(), Spanned::span);
        self.regions
            .iter()
            .any(|region| region.holds(told.start))
            .then_some(told)
    }

    /// Whether `quiet`, which a preset writes for a route at `at`, keeps
    /// urgent each kind and match the route keeps urgent without it: those
    /// of its destination's `inherited` quiet hours, or `alert` where it
    /// keeps none. Each it takes out is told at `told`.
    fn urgent_kept(
        &mut self,
        quiet: &Quiet,
        inherited: Option<&Quiet>,
        (at, told): (&str, &Range<usize>),
    ) -> bool {
        let kept =
            inherited.map_or_else(Quiet::urgent_default, |inherited| inherited.urgent.clone());
        let dropped: Vec<String> = kept
            .iter()
            .filter(|urgent| !quiet.urgent.contains(urgent))
            .map(|urgent| match urgent {
                Urgent::Kind(kind) => kind.to_string(),
                Urgent::Matching(_) => "a match".to_owned(),
            })
            .collect();
        if dropped.is_empty() {
            return true;
        }
        let dropped: Vec<&str> = dropped.iter().map(String::as_str).collect();
        let dropped = list(&dropped);
        self.error(
            told,
            &format!("{at}.urgent"),
            format!(
                "a preset takes nothing out of urgent: it would hold {dropped}, which the route announces at once without the preset's quiet hours; keep {dropped} in urgent, or give quiet in the adopting table in herald.toml"
            ),
        );
        false
    }

    /// Whether `quiet`, kept by the route at `path` and `span`, holds any
    /// kind of the route's `taken`: a route whose kinds are all urgent holds
    /// nothing.
    pub(super) fn quiet_holds(
        &mut self,
        quiet: Option<&Quiet>,
        taken: &BTreeSet<Kind>,
        (path, span): (&str, &Range<usize>),
    ) -> bool {
        let Some(quiet) = quiet else {
            return true;
        };
        if taken.is_empty() || taken.iter().any(|kind| quiet.may_hold(kind)) {
            return true;
        }
        let kinds: Vec<String> = taken.iter().map(ToString::to_string).collect();
        let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
        self.error(
            span,
            &format!("{path}.quiet"),
            format!(
                "every kind the route takes is urgent ({}), so its quiet hours would hold nothing; remove quiet, or take those kinds out of urgent",
                list(&kinds)
            ),
        );
        false
    }

    /// The quiet hours `file` writes at `at`, within the table written at
    /// `span`, where each window and setting is sound.
    fn quiet(&mut self, file: QuietsFile, (at, span): (&str, &Range<usize>)) -> Option<Quiet> {
        let listed = matches!(file, QuietsFile::Many(_));
        let files = file.windows();
        if files.is_empty() {
            self.error(
                span,
                at,
                "a list of quiet hours names one window at least; give a table with between",
            );
            return None;
        }
        let errors = self.errors.len();
        let mut windows = Vec::new();
        let (mut deliver, mut urgent, mut most, mut edits) = (None, None, None, None);
        for (index, mut file) in files.into_iter().enumerate() {
            let at = if listed {
                format!("{at}[{index}]")
            } else {
                at.to_owned()
            };
            if let Some(given) = &file.deliver {
                self.agree(&mut deliver, given, &format!("{at}.deliver"));
            }
            if let Some(given) = &file.edits {
                self.agree(&mut edits, given, &format!("{at}.edits"));
            }
            if let Some(given) = &file.most {
                self.quiet_most(given, &at);
                self.agree(&mut most, given, &format!("{at}.most"));
            }
            if let Some(given) = file.urgent.take() {
                let span = given.span();
                let read = self.urgent(given.into_inner(), &at);
                self.agree(
                    &mut urgent,
                    &Spanned::new(span, read),
                    &format!("{at}.urgent"),
                );
            }
            windows.extend(self.quiet_window(&file, &at));
        }
        (self.errors.len() == errors).then(|| Quiet {
            windows,
            deliver: deliver.unwrap_or_default(),
            urgent: urgent.unwrap_or_else(Quiet::urgent_default),
            most: most.unwrap_or(QUIET_MOST),
            edits: edits.unwrap_or_default(),
        })
    }

    /// `agreed` taking `given`, written at `at`, where no earlier window
    /// gave it differently: a setting every window of a list may give, each
    /// that gives it the same.
    fn agree<T: PartialEq + Clone>(
        &mut self,
        agreed: &mut Option<T>,
        given: &Spanned<T>,
        at: &str,
    ) {
        match agreed {
            Some(value) if value != given.get_ref() => self.error(
                &given.span(),
                at,
                "the windows of one route's quiet hours give it the same; give it once, or the same in each",
            ),
            Some(_) => {}
            None => *agreed = Some(given.get_ref().clone()),
        }
    }

    /// `most`, written in the window at `at`, refused where it is out of
    /// bounds.
    fn quiet_most(&mut self, most: &Spanned<usize>, at: &str) {
        if (1..=QUIET_MOST_ALLOWED).contains(most.get_ref()) {
            return;
        }
        self.error(
            &most.span(),
            &format!("{at}.most"),
            format!(
                "an announcement of quiet hours takes from 1 to {QUIET_MOST_ALLOWED} events; give most within them"
            ),
        );
    }

    /// What `urgent`, written in the window at `at`, keeps from being
    /// held: each kind it names that is one, and each match that is sound,
    /// narrowing by something, naming no areas, and naming attributes some
    /// kind carries; each that is not refused.
    fn urgent(&mut self, urgent: Vec<Spanned<UrgentFile>>, at: &str) -> Vec<Urgent> {
        let kinds: BTreeSet<Kind> = self.specs.iter().map(|spec| spec.kind.clone()).collect();
        let mut read = Vec::with_capacity(urgent.len());
        for (index, entry) in urgent.into_iter().enumerate() {
            let (span, entry) = (entry.span(), entry.into_inner());
            let at = format!("{at}.urgent[{index}]");
            let refused = match entry {
                UrgentFile::Kind(kind) if kinds.contains(&kind) => {
                    read.push(Urgent::Kind(kind));
                    continue;
                }
                UrgentFile::Kind(kind) => {
                    let names: Vec<&str> =
                        self.specs.iter().map(|spec| spec.kind.as_str()).collect();
                    format!(
                        "there is no kind \"{kind}\"; the kinds are {}",
                        list(&names)
                    )
                }
                UrgentFile::Matching(matching) if matching.is_empty() => UNNARROWED.to_owned(),
                UrgentFile::Matching(matching) if zoned(&matching) => UNZONED.to_owned(),
                UrgentFile::Matching(matching) => {
                    let against = Matchable {
                        kinds: &kinds,
                        named: URGENT_TAKES,
                        areas: None,
                    };
                    read.extend(self.matching(*matching, &at, against).map(Urgent::Matching));
                    continue;
                }
            };
            self.error(&span, &at, refused);
        }
        read
    }

    /// The window `file` writes at `at`, where its ends and zone are sound.
    fn quiet_window(&mut self, file: &QuietFile, at: &str) -> Option<QuietWindow> {
        let between = file.between.get_ref();
        let ends: Option<Vec<Time>> = between.iter().map(|end| clock(end)).collect();
        let (from, to) = match ends.as_deref() {
            Some([from, to]) if from != to => (*from, *to),
            Some([_, _]) => {
                self.error(
                    &file.between.span(),
                    &format!("{at}.between"),
                    "a quiet window's ends differ; give where it begins and where it ends",
                );
                return None;
            }
            _ => {
                self.error(
                    &file.between.span(),
                    &format!("{at}.between"),
                    format!(
                        "a quiet window is two wall-clock times written \"HH:MM\", such as between = [\"{}\", \"{}\"]",
                        QuietFile::BETWEEN[0],
                        QuietFile::BETWEEN[1]
                    ),
                );
                return None;
            }
        };
        let zone = match &file.zone {
            None => TimeZone::UTC,
            Some(named) => {
                let Ok(zone) = zone(named.get_ref()) else {
                    self.error(
                        &named.span(),
                        &format!("{at}.zone"),
                        unzoned(named.get_ref(), QuietFile::ZONE),
                    );
                    return None;
                };
                zone
            }
        };
        Some(QuietWindow {
            from,
            to,
            days: file.days.iter().map(|day| day.weekday()).collect(),
            weekends: file.weekends,
            zone,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_is_refused_as_the_build_reads_zones() {
        assert_eq!(
            unzoned_in("Mars/Olympus", "Europe/Amsterdam", true),
            "there is no time zone \"Mars/Olympus\"; name one as the IANA database does, such as zone = \"Europe/Amsterdam\", or \"UTC\""
        );
        assert_eq!(
            unzoned_in("Europe/Amsterdam", "Europe/Amsterdam", false),
            "this build bundles no time zone database (herald-core's tzdb feature), so it reads no zone \"Europe/Amsterdam\"; give zone = \"UTC\", or use a build with the tzdb feature"
        );
        assert_eq!(clock("09:30"), Some(Time::constant(9, 30, 0, 0)));
        assert_eq!(clock("24:00"), None);
        assert_eq!(clock("9:30"), None);
    }
}
