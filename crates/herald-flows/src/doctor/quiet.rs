//! What doctor says of quiet hours: when each layer announces what they
//! held, and each report whose windows begin inside the quiet hours of
//! every route naming it (ADR-0096 decision 8).

use herald_config::Config;
use herald_core::{Kind, ReportSchedule, SourceName, told_until};
use jiff::civil::Date;

use super::layer::{Layer, Period, Rounds};

/// The first day of the week a schedule's windows are read in: a Monday
/// no zone changes its offset in.
const WEEK_OF: Date = Date::constant(2026, 1, 5);

/// How many days a week holds.
const WEEK: usize = 7;

/// How late `layer` announces what a route's quiet hours held, where any
/// route of `config` keeps quiet hours.
pub(super) fn released(config: &Config, layer: &Layer, notes: &mut Vec<String>) {
    if config
        .routes
        .iter()
        .all(|route| route.route.delivery.quiet.is_none())
    {
        return;
    }
    let name = layer.name;
    notes.push(match &layer.rounds {
        Rounds::Scheduled => format!(
            "On the {name} layer, herald server wakes when a route's quiet hours end and announces what they held then."
        ),
        Rounds::Workflow => format!(
            "On the {name} layer, what a route's quiet hours held is announced by the first scheduled herald poll or herald housekeep run after they end, or the first run for an event: as late as the workflow's cron leaves it."
        ),
        Rounds::Platform(cadence) => match cadence.poll {
            Period::Every(poll) => format!(
                "On the {name} layer, what a route's quiet hours held is announced at the first poll {} asks for after they end: up to {poll:#} late.",
                cadence.by
            ),
            Period::As(_) | Period::Never => format!(
                "On the {name} layer, what a route's quiet hours held is announced at the first poll {} asks for after they end, which polls {}.",
                cadence.by, cadence.poll
            ),
        },
        Rounds::Asked => format!(
            "On the {name} layer, what a route's quiet hours held is announced at the first POST /herald/round/poll, /herald/round/report or /herald/round/housekeep after they end."
        ),
    });
}

/// Each report of `config` a window of which begins inside the quiet
/// hours of every route naming it, so that window is announced when they
/// end.
pub(super) fn reported(config: &Config, notes: &mut Vec<String>) {
    for (name, report) in &config.reports {
        if let Some(told) = quieted(config, name, &report.schedule) {
            notes.push(format!(
                "The report {name} begins a window inside the quiet hours of every route naming it, so that window is announced when they end, at {told}."
            ));
        }
    }
}

/// When the first window of `schedule`, of the report `name`, in a week
/// begins inside the quiet hours of every route naming it, the end of
/// those hours as told; none where a route naming it is not quiet then, or
/// no route names it.
fn quieted(config: &Config, name: &str, schedule: &ReportSchedule) -> Option<String> {
    let source = SourceName::new(name);
    let naming: Vec<_> = config
        .routes
        .iter()
        .filter(|route| route.route.filter.sources.contains(&source))
        .collect();
    if naming.is_empty() {
        return None;
    }
    schedule
        .starts_from(WEEK_OF, WEEK)
        .into_iter()
        .find_map(|start| {
            let ends: Option<Vec<String>> = naming
                .iter()
                .map(|route| {
                    let quiet = route.route.delivery.quiet.as_ref()?;
                    if !quiet.may_hold(&Kind::REPORT) {
                        return None;
                    }
                    let (until, zone) = quiet.until(start)?;
                    Some(told_until(until, zone))
                })
                .collect();
            ends.map(|ends| ends.join(", "))
        })
}
