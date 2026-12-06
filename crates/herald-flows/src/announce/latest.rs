//! What each project last announced, kept as a route announces it
//! (ADR-0016).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use herald_core::{Event, Latest, RouteId, Step};
use herald_ports::{Announcements, Store, Written};

use super::{Outcome, Stop, stored};

/// The steps `outcome` landed, where it was sent or had been, which keeps
/// its event as what its project last announced; none where it was not.
pub(crate) fn landed(outcome: &Outcome) -> Option<Vec<Step>> {
    match outcome {
        Outcome::Sent { steps } => Some(steps.clone()),
        Outcome::AlreadyAnnounced => Some(Vec::new()),
        Outcome::Held { .. }
        | Outcome::Quieted { .. }
        | Outcome::Sealed { .. }
        | Outcome::Gathered { .. }
        | Outcome::Stopped { .. }
        | Outcome::Unedited
        | Outcome::Skipped(_) => None,
    }
}

/// `outcome`, once `event` is kept as what its project last announced on
/// `route`, where it was sent or had been and the store keeps that, or
/// stopped by why it could not be kept (ADR-0016). An announcement already
/// complete keeps it again, so a run that could not keep it is made good by
/// the next.
pub(crate) async fn kept_latest<S: Store>(
    store: &S,
    event: &Event,
    route: &RouteId,
    outcome: Outcome,
    attempts: usize,
) -> Outcome {
    let Some(landed) = landed(&outcome) else {
        return outcome;
    };
    let Some(announcements) = store.announcements() else {
        return outcome;
    };
    match keep_latest(
        announcements,
        event.project(),
        ((event, route), &[]),
        attempts,
    )
    .await
    {
        Ok(()) => outcome,
        Err(reason) => Outcome::Stopped {
            landed,
            remaining: Vec::new(),
            reason,
        },
    }
}

/// Each of `announced`, an event and the routes it was sent on or had been,
/// kept as what its project last announced, the record of each project
/// read and written once, where the store keeps them (ADR-0133).
///
/// # Errors
///
/// Where a project's record could not be read or written, saying why.
pub(crate) async fn latests_kept<S: Store>(
    store: &S,
    announced: &[(Event, Vec<RouteId>)],
    attempts: usize,
) -> Result<(), Stop> {
    let Some(announcements) = store.announcements() else {
        return Ok(());
    };
    let mut projects: BTreeMap<&str, OnRoutes<'_>> = BTreeMap::new();
    for (event, routes) in announced {
        for route in routes {
            match projects.entry(event.project()) {
                Entry::Vacant(vacant) => {
                    vacant.insert(((event, route), Vec::new()));
                }
                Entry::Occupied(mut occupied) => occupied.get_mut().1.push((event, route)),
            }
        }
    }
    for (project, (first, rest)) in projects {
        keep_latest(announcements, project, (first, rest.as_slice()), attempts).await?;
    }
    Ok(())
}

/// The first event announced on a route, and those after it.
type OnRoutes<'a> = ((&'a Event, &'a RouteId), Vec<(&'a Event, &'a RouteId)>);

/// What `project` last announced, once each of `first` and `rest` is
/// announced on its route in turn, written with compare-and-set within
/// `attempts`.
async fn keep_latest<A: Announcements>(
    announcements: &A,
    project: &str,
    (first, rest): ((&Event, &RouteId), &[(&Event, &RouteId)]),
    attempts: usize,
) -> Result<(), Stop> {
    for _ in 0..attempts {
        let kept = announcements.latest(project).await.map_err(stored)?;
        let expected = kept.as_ref().map(|kept| kept.version);
        let mut latest = Latest::after(kept.map(|kept| kept.value), first.0, first.1);
        for (event, route) in rest {
            latest = Latest::after(Some(latest), event, route);
        }
        if announcements
            .put_latest(&latest, expected)
            .await
            .map_err(stored)?
            != Written::Conflict
        {
            return Ok(());
        }
    }
    Err(Stop::Store(format!(
        "what {project} last announced changed under each of {attempts} writes"
    )))
}
