//! Quiet hours on a destination, for every route to it, or on a route,
//! which wins (ADR-0096).

use std::collections::BTreeSet;
use std::ops::Range;

use herald_core::{Kind, QUIET_MOST, QUIET_MOST_ALLOWED, Quiet, QuietDeliver, QuietWindow, zone};
use jiff::civil::Time;
use jiff::tz::TimeZone;
use toml::Spanned;

use herald_kinds::Placed;

use super::{Loader, list};
use crate::file::{QuietFile, QuietsFile, RouteQuietFile};

/// Why a route to a herald feed keeps no quiet hours.
const FED: &str = "a herald feed or push publishes each event as an envelope of its own, so it holds none for quiet hours; remove quiet, or say quiet = false on this route";

/// Why a route announcing each project as an actor of its own announces
/// no quiet hours' events as one.
const ACTING: &str = "the route announces each project as an actor of its own, so what its quiet hours held has no one actor to announce it as one; give deliver = \"each\"";

/// Why a destination's `quiet` is no boolean.
const UNKEPT: &str = "a destination's quiet hours are a table with between, or a list of them; say quiet = false on a route to keep none there";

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

/// A setting every window of a list may give, each that gives it the same.
struct Agreed<T> {
    value: Option<T>,
    clean: bool,
}

impl<T: PartialEq> Agreed<T> {
    const fn new() -> Self {
        Self {
            value: None,
            clean: true,
        }
    }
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
    /// urgent each kind the route keeps urgent without it: those of its
    /// destination's `inherited` quiet hours, or `alert` where it keeps
    /// none. Each it takes out is told at `told`.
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
            .filter(|kind| !quiet.urgent.contains(kind))
            .map(ToString::to_string)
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
                "a preset takes no kind out of urgent: it would hold {dropped}, which the route announces at once without the preset's quiet hours; keep {dropped} in urgent, or give quiet in the adopting table in herald.toml"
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
        if taken.is_empty() || taken.iter().any(|kind| quiet.holds(kind)) {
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
        let mut sound = true;
        let mut windows = Vec::new();
        let mut deliver = Agreed::new();
        let mut urgent = Agreed::new();
        let mut most = Agreed::new();
        let mut edits = Agreed::new();
        for (index, file) in files.into_iter().enumerate() {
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
                let checked = self.quiet_most(given, &at);
                sound &= checked;
                self.agree(&mut most, given, &format!("{at}.most"));
            }
            if let Some(given) = &file.urgent {
                sound &= self.urgent_known(given, &at);
                let kinds = Spanned::new(
                    given.span(),
                    given
                        .get_ref()
                        .iter()
                        .map(|kind| kind.get_ref().clone())
                        .collect::<Vec<_>>(),
                );
                self.agree(&mut urgent, &kinds, &format!("{at}.urgent"));
            }
            match self.quiet_window(&file, &at) {
                Some(window) => windows.push(window),
                None => sound = false,
            }
        }
        let agreed = deliver.clean && urgent.clean && most.clean && edits.clean;
        (sound && agreed).then(|| Quiet {
            windows,
            deliver: deliver.value.unwrap_or_default(),
            urgent: urgent.value.unwrap_or_else(Quiet::urgent_default),
            most: most.value.unwrap_or(QUIET_MOST),
            edits: edits.value.unwrap_or_default(),
        })
    }

    /// `agreed` taking `given`, written at `at`, where it agrees with what
    /// an earlier window gave.
    fn agree<T: PartialEq + Clone>(
        &mut self,
        agreed: &mut Agreed<T>,
        given: &Spanned<T>,
        at: &str,
    ) {
        match &agreed.value {
            Some(value) if value != given.get_ref() => {
                self.error(
                    &given.span(),
                    at,
                    "the windows of one route's quiet hours give it the same; give it once, or the same in each",
                );
                agreed.clean = false;
            }
            Some(_) => {}
            None => agreed.value = Some(given.get_ref().clone()),
        }
    }

    /// Whether `most`, written in the window at `at`, is within bounds.
    fn quiet_most(&mut self, most: &Spanned<usize>, at: &str) -> bool {
        if (1..=QUIET_MOST_ALLOWED).contains(most.get_ref()) {
            return true;
        }
        self.error(
            &most.span(),
            &format!("{at}.most"),
            format!(
                "an announcement of quiet hours takes from 1 to {QUIET_MOST_ALLOWED} events; give most within them"
            ),
        );
        false
    }

    /// Whether every kind of `urgent`, written in the window at `at`, is a
    /// kind there is.
    fn urgent_known(&mut self, urgent: &Spanned<Vec<Spanned<Kind>>>, at: &str) -> bool {
        let mut known = true;
        for (index, kind) in urgent.get_ref().iter().enumerate() {
            if self.specs.get(kind.get_ref()).is_some() {
                continue;
            }
            let names: Vec<String> = self
                .specs
                .iter()
                .map(|spec| spec.kind.to_string())
                .collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            self.error(
                &kind.span(),
                &format!("{at}.urgent[{index}]"),
                format!(
                    "there is no kind \"{}\"; the kinds are {}",
                    kind.get_ref(),
                    list(&names)
                ),
            );
            known = false;
        }
        known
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
