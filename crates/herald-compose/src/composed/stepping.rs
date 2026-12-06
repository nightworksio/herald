//! Whether each merge queue a host takes the steps of fits its limits:
//! a step's pauses for a head herald updated, with the spare a send needs,
//! within the time a round or a webhook's work may run there, and a head's
//! wait for its checks past the next round where rounds alone step it
//! (ADR-0087, ADR-0028).

use herald_config::{Config, MergeQueue};
use herald_core::Duration;
use herald_core::merging::AppliedBy;
use herald_flows::{Applier, Period, Rounds, Wake};
use jiff::SignedDuration;

use crate::hosting::Hosting;

/// Whether `hosting` takes the steps of a queue applied by `by`: a merge
/// round's where herald takes steps there, and those a webhook wakes where
/// it also serves herald's endpoint.
pub(crate) const fn takes(hosting: Hosting, by: AppliedBy) -> bool {
    let round = Applier::Round {
        serving: hosting.endpoint(),
    };
    hosting.steps() && round.takes(by)
}

/// Whether every queue of `config` whose steps `hosting` takes fits its
/// limits, the work a webhook leaves running at most `after` where that
/// is some.
///
/// # Errors
///
/// Where a queue's `update_wait` and `[server.work] spare` leave no time
/// for a step in a round or a webhook's work there, or its `wait` ends
/// before the next round where rounds alone step it, saying which.
pub(crate) fn fits(
    config: &Config,
    hosting: Hosting,
    after: Option<SignedDuration>,
) -> Result<(), String> {
    let spare = config.server.work.spare;
    for (name, queue) in &config.merge_queues {
        let by = queue.applied_by;
        if !takes(hosting, by) {
            continue;
        }
        let worked =
            by == AppliedBy::Server && matches!(hosting.wakes(), Wake::Work | Wake::Invoked);
        let bounds = [
            hosting.lasts().map(|lasts| {
                (
                    lasts,
                    format!("a round may run on the {} host", hosting.name()),
                )
            }),
            after.filter(|_| worked).map(|after| {
                (
                    after,
                    "the work a webhook leaves may run after its answer".to_owned(),
                )
            }),
        ];
        for (bound, what) in bounds.into_iter().flatten() {
            if queue
                .update_wait
                .checked_add(spare)
                .is_none_or(|needed| needed >= bound)
            {
                return Err(format!(
                    "[merge_queues.{name}] update_wait, {}, and [server.work] spare, {}, leave no time for a step in the {} {what}; make update_wait shorter",
                    Duration(queue.update_wait).written(),
                    Duration(spare).written(),
                    Duration(bound).written()
                ));
            }
        }
        let alone = by == AppliedBy::Rounds || hosting.wakes() == Wake::Rounds;
        if let Some(every) = period(config, hosting).filter(|_| alone) {
            unwaited(name, queue, (hosting, every))?;
        }
    }
    Ok(())
}

/// How often `hosting`'s rounds come, where herald knows it: the
/// platform's scheduler as its deploy files ship, or `[schedule] poll`
/// where herald times its own.
fn period(config: &Config, hosting: Hosting) -> Option<SignedDuration> {
    match hosting.rounds() {
        Rounds::Platform(cadence) => match cadence.poll {
            Period::Every(every) => Some(every),
            Period::As(_) | Period::Never => None,
        },
        Rounds::Scheduled => config.schedule.poll,
        Rounds::Workflow | Rounds::Asked => None,
    }
}

/// Whether `queue`, named `name`, waits for a head's checks past the next
/// round `hosting` runs, `every` apart.
///
/// # Errors
///
/// Where its `wait` ends before that round, saying so.
fn unwaited(
    name: &str,
    queue: &MergeQueue,
    (hosting, every): (Hosting, SignedDuration),
) -> Result<(), String> {
    if queue.wait > every {
        return Ok(());
    }
    Err(format!(
        "[merge_queues.{name}] wait, {}, ends before the next round the {} host runs, every {}, so each head's checks would time out before a round read them again; make wait longer",
        Duration(queue.wait).written(),
        hosting.name(),
        Duration(every).written()
    ))
}
