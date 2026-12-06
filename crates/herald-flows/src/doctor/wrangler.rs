//! A Worker's own `wrangler.toml`, which doctor reads for what asks the
//! Worker for rounds and the bindings the config reaches through
//! (ADR-0116).

use std::borrow::Cow;
use std::collections::BTreeMap;

use herald_config::Config;
use herald_kinds::Binding;
use jiff::SignedDuration;

use super::layer::{Cadence, Layer, Period, Rounds};

/// The variable naming the cron that keeps house; every other cron polls.
const HOUSEKEEP_CRON: &str = "HERALD_HOUSEKEEP_CRON";
/// The variable naming the binding of the object that holds sessions.
const SESSIONS_BINDING: &str = "HERALD_SESSIONS_BINDING";
/// The binding of the object that holds sessions where the variable names
/// none.
const SESSIONS_BOUND: &str = "HERALD";
/// The class of herald's Durable Object, as the Worker exports it.
const OBJECT_CLASS: &str = "HeraldObject";

/// A Worker's `wrangler.toml`, as doctor reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wrangler {
    /// Where it was read, as the operator named it or beside the config.
    pub path: String,
    /// Each cron of `[triggers] crons`.
    pub crons: Vec<String>,
    /// Each text variable of `[vars]`.
    pub vars: BTreeMap<String, String>,
    /// The binding of each `[[d1_databases]]`.
    pub databases: Vec<String>,
    /// The name and class of each `[[durable_objects.bindings]]`.
    pub objects: Vec<(String, String)>,
    /// The binding `[ai]` names, where it names one.
    pub ai: Option<String>,
}

impl Wrangler {
    /// What asks the Worker for rounds, as its crons say: the one
    /// `HERALD_HOUSEKEEP_CRON` names keeps house, and every other polls.
    #[must_use]
    pub fn cadence(&self) -> Cadence {
        let housekeep = self.vars.get(HOUSEKEEP_CRON);
        let (housekept, polled): (Vec<&String>, Vec<&String>) =
            self.crons.iter().partition(|cron| Some(*cron) == housekeep);
        Cadence {
            by: Cow::Owned(format!("the cron triggers in {}", self.path)),
            poll: period(&polled),
            housekeep: period(&housekept),
        }
    }

    /// Each binding the config reaches through on the Worker that this file
    /// does not declare, and each cron it names that no trigger runs.
    #[must_use]
    pub fn unbound(&self, config: &Config) -> Vec<String> {
        let path = &self.path;
        let mut notes = Vec::new();
        if let Some(cron) = self
            .vars
            .get(HOUSEKEEP_CRON)
            .filter(|cron| !self.crons.contains(cron))
        {
            notes.push(format!("{HOUSEKEEP_CRON} in {path} is \"{cron}\", which no cron of [triggers] crons is, so the Worker never keeps house; set it to one of them."));
        }
        let object = |name: &str| {
            self.objects
                .iter()
                .any(|(bound, class)| bound == name && class == OBJECT_CLASS)
        };
        match config.store.bound() {
            Some(Binding::D1(binding)) if !self.databases.iter().any(|bound| bound == binding) => {
                notes.push(format!("[store] reaches its D1 database through the binding {binding}, which no [[d1_databases]] binding in {path} names, so the Worker keeps no records; add it, or set [store] binding to the one it names."));
            }
            Some(Binding::DurableObject(binding)) if !object(binding) => {
                notes.push(format!("[store] keeps its records through the binding {binding}, which no [[durable_objects.bindings]] in {path} names with class_name = \"{OBJECT_CLASS}\", so the Worker keeps no records; add it, or set [store] binding to the one it names."));
            }
            _ => {}
        }
        let sessions = self
            .vars
            .get(SESSIONS_BINDING)
            .map_or(SESSIONS_BOUND, String::as_str);
        let held = config
            .destinations
            .values()
            .filter_map(|destination| destination.carried())
            .any(|carried| !carried.posted);
        if held && !object(sessions) {
            notes.push(format!("A destination takes commands over a session, which the Worker holds in the Durable Object bound as {sessions}, which no [[durable_objects.bindings]] in {path} names with class_name = \"{OBJECT_CLASS}\", so no session is held; add it."));
        }
        for (name, model) in &config.models {
            if let Some(binding) = model
                .binding
                .as_deref()
                .filter(|binding| self.ai.as_deref() != Some(*binding))
            {
                notes.push(format!("The model {name} is asked through the Workers AI binding {binding}, which [ai] binding in {path} is not, so it answers nothing; set [ai] binding = \"{binding}\"."));
            }
        }
        notes
    }
}

/// `layer`, its rounds asked for as `wrangler` says where its platform's
/// scheduler asks for them.
#[must_use]
pub(super) fn deployed(layer: &Layer, wrangler: Option<&Wrangler>) -> Layer {
    match (wrangler, &layer.rounds) {
        (Some(wrangler), Rounds::Platform(_)) => Layer {
            rounds: Rounds::Platform(wrangler.cadence()),
            ..layer.clone()
        },
        _ => layer.clone(),
    }
}

/// How often `crons` ask for a round: the period of the one cron, where
/// doctor reads one from it.
fn period(crons: &[&String]) -> Period {
    match crons {
        [] => Period::Never,
        [cron] => every(cron).map_or_else(|| Period::As((*cron).clone()), Period::Every),
        more => Period::As(
            more.iter()
                .map(|cron| cron.as_str())
                .collect::<Vec<_>>()
                .join("\", \""),
        ),
    }
}

/// The period of `cron` where it runs every day, every so many hours, or
/// every so many minutes, each evenly through the hour or the day.
fn every(cron: &str) -> Option<SignedDuration> {
    let fields: Vec<&str> = cron.split_whitespace().collect();
    let [minute, hour, "*", "*", "*"] = fields.as_slice() else {
        return None;
    };
    let fixed = |field: &str, below: u8| field.parse::<u8>().is_ok_and(|at| at < below);
    let stepped = |field: &str, within: i64| {
        field
            .strip_prefix("*/")
            .and_then(|step| step.parse::<i64>().ok())
            .filter(|step| *step > 0 && within % step == 0)
    };
    match (*minute, *hour) {
        ("*", "*") => Some(SignedDuration::from_mins(1)),
        (minute, "*") if fixed(minute, 60) => Some(SignedDuration::from_hours(1)),
        (minute, "*") => stepped(minute, 60).map(SignedDuration::from_mins),
        (minute, hour) if fixed(minute, 60) && fixed(hour, 24) => {
            Some(SignedDuration::from_hours(24))
        }
        (minute, hour) if fixed(minute, 60) => stepped(hour, 24).map(SignedDuration::from_hours),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cron_s_period_is_read_where_it_runs_evenly_through_the_hour_or_the_day() {
        for (cron, period) in [
            ("* * * * *", Some(SignedDuration::from_mins(1))),
            ("*/5 * * * *", Some(SignedDuration::from_mins(5))),
            ("17 * * * *", Some(SignedDuration::from_hours(1))),
            ("0 */6 * * *", Some(SignedDuration::from_hours(6))),
            ("30 4 * * *", Some(SignedDuration::from_hours(24))),
            ("*/7 * * * *", None),
            ("0 */5 * * *", None),
            ("*/0 * * * *", None),
            ("60 * * * *", None),
            ("0 24 * * *", None),
            ("0 9 * * 1-5", None),
            ("*/5 9 * * *", None),
            ("*/5 */2 * * *", None),
            ("@hourly", None),
        ] {
            assert_eq!(every(cron), period, "{cron}");
        }
    }

    #[test]
    fn the_housekeeping_cron_keeps_house_and_every_other_polls() {
        let wrangler = |crons: &[&str], housekeep: Option<&str>| Wrangler {
            path: "worker/wrangler.toml".to_owned(),
            crons: crons.iter().map(|&cron| cron.to_owned()).collect(),
            vars: housekeep
                .map(|cron| (HOUSEKEEP_CRON.to_owned(), cron.to_owned()))
                .into_iter()
                .collect(),
            ..Wrangler::default()
        };
        let shipped = wrangler(&["*/5 * * * *", "17 * * * *"], Some("17 * * * *")).cadence();
        assert_eq!(
            shipped,
            Cadence {
                by: Cow::Borrowed("the cron triggers in worker/wrangler.toml"),
                poll: Period::Every(SignedDuration::from_mins(5)),
                housekeep: Period::Every(SignedDuration::from_hours(1)),
            }
        );
        let unhoused = wrangler(&["*/5 * * * *", "17 * * * *"], None).cadence();
        assert_eq!(
            (unhoused.poll, unhoused.housekeep),
            (
                Period::As("*/5 * * * *\", \"17 * * * *".to_owned()),
                Period::Never
            )
        );
        let unpolled = wrangler(&["0 9 * * 1-5"], Some("0 9 * * 1-5")).cadence();
        assert_eq!(
            (unpolled.poll, unpolled.housekeep),
            (Period::Never, Period::As("0 9 * * 1-5".to_owned()))
        );
        assert_eq!(
            Period::As("0 9 * * 1-5".to_owned()).to_string(),
            "as \"0 9 * * 1-5\" says"
        );
        assert_eq!(
            Period::Every(SignedDuration::from_mins(5)).to_string(),
            "every 5m"
        );
        assert_eq!(Period::Never.to_string(), "never");
    }
}
