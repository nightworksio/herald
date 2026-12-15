//! The areas the pull request an event is of falls in, for the routes
//! narrowing by areas: from the pull request as herald keeps it, or from
//! the forge as the event is delivered (ADR-0072).

use std::sync::Arc;

use herald_config::Config;
use herald_core::{
    AreaPaths, Attribute, BASE, COMMIT, Changed, Event, FilterKey, NUMBER, Origin, PULL_LINK,
    PullKey, RepositoryKey, RouteId, SourceName, Visibility,
};
use herald_kinds::Queue;
use herald_ports::{Heard, Passed, Pulls, Store};
use lunarlight_clock::Clock;
use lunarlight_http::{DynHttp, Http};

use super::{Ports, Within};
use crate::budget::Budgeted;
use crate::codeowned::{Codeowned, Reach, names};
use crate::prepare::{Connected, PreparedRoute};

/// The event as each route narrowing by areas sees it: with the areas its
/// pull request's kept paths fall in, and with those its delivered paths
/// fall in, where a route reading each takes it at all.
#[derive(Debug, Default)]
pub(super) struct Zoned {
    kept: Option<Event>,
    delivered: Option<Event>,
}

impl Zoned {
    /// Each of `reachable` that takes `event` of `source`, through the
    /// owner's member `within` names where it names one, with the event as
    /// it sees it; and each that passes over it, with the key of its filter
    /// that does.
    pub(super) fn taking<'c, 'e, H>(
        &'e self,
        reachable: Vec<&'c (PreparedRoute, H)>,
        within: Within<'_>,
        (source, event): (&SourceName, &'e Event),
    ) -> Taking<'c, 'e, H> {
        let mut taking = Taking {
            taken: Vec::new(),
            passed: Vec::new(),
        };
        for reached in reachable {
            let seen = self.seen_by(&reached.0, event);
            let route = &reached.0.config.route;
            let refusal = within.reach.map_or_else(
                || route.filter.refusal(source, seen),
                |reach| reach.refusal(route, source, seen),
            );
            match refusal {
                None => taking.taken.push((reached, seen)),
                Some(by) => taking.passed.push((&route.id, by)),
            }
        }
        taking
    }

    /// The event as `route` sees it: `event` itself where no areas were
    /// read for it.
    fn seen_by<'e>(&'e self, route: &PreparedRoute, event: &'e Event) -> &'e Event {
        match route.config.route.filter.area_paths {
            AreaPaths::Kept => self.kept.as_ref(),
            AreaPaths::Delivery => self.delivered.as_ref(),
        }
        .unwrap_or(event)
    }
}

/// The routes that take an event, each with the event as it sees it, and
/// those that pass over it, each with the key of its filter that does.
pub(super) struct Taking<'c, 'e, H> {
    pub(super) taken: Vec<(&'c (PreparedRoute, H), &'e Event)>,
    pub(super) passed: Vec<(&'c RouteId, FilterKey)>,
}

impl<'c, 'e, H> Taking<'c, 'e, H> {
    /// The routes that take the event of `source`, each that passes over
    /// it heard by `heard` with the key of its filter that did, where the
    /// event is `seen` as public (ADR-0089).
    pub(super) fn heard(
        self,
        heard: &Heard,
        (source, event, seen): (&SourceName, &Event, Visibility),
    ) -> Vec<(&'c (PreparedRoute, H), &'e Event)> {
        if seen == Visibility::Public {
            for (route, by) in self.passed {
                heard.passed(Passed {
                    source: source.clone(),
                    event: event.named().to_owned(),
                    route: route.clone(),
                    by,
                });
            }
        }
        self.taken
    }
}

/// The pull request `event` is of, where it is one's and its origin names
/// no areas yet: its key, its repository's full path and its head commit.
fn pulled(event: &Event) -> Option<(PullKey, &Origin, Option<&str>)> {
    let origin = event.origin().filter(|origin| origin.areas.is_none())?;
    let Some(Attribute::Number(number)) = event.attribute(NUMBER) else {
        return None;
    };
    let repository = RepositoryKey::of(event.link(PULL_LINK)?, &origin.id)?;
    let commit = match event.attribute(COMMIT) {
        Some(Attribute::Text(commit)) => Some(commit.as_str()),
        _ => None,
    };
    Some((
        PullKey {
            repository,
            number: number.as_u64()?,
        },
        origin,
        commit,
    ))
}

/// The names of the areas the source of `codeowned` names the paths
/// `changed` lists fall in, in the repository at `repository` merging into
/// `base`, reading its CODEOWNERS file where it reads areas from one, where
/// `changed` lists every path; none where it does not, or the file could
/// not be read.
async fn fallen<P: Pulls>(
    codeowned: &mut Codeowned<'_, P>,
    (repository, base, changed): (&str, Option<&str>, &Changed),
) -> Option<Vec<String>> {
    if !changed.whole {
        return None;
    }
    codeowned
        .areas((repository, base, Some(changed)))
        .await
        .ok()
        .map(names)
}

/// `event` with its origin naming `areas`.
fn with_areas(event: &Event, origin: &Origin, areas: Vec<String>) -> Event {
    let mut origin = origin.clone();
    origin.areas = Some(areas);
    event.clone().from_origin(origin)
}

/// `event`, from `source`, as each of `routes`, those it may reach, sees
/// it where one narrows by areas: the areas of the pull request it is of,
/// by its source's areas for its repository, from the paths kept for the
/// event's head commit, and from one read of the forge's where a route
/// reads them at delivery; none where they are not known in full.
pub(super) async fn zoned<S: Store, C: Clock, G, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (source, event): (&SourceName, &Event),
    routes: &[&(PreparedRoute, H)],
) -> Zoned {
    let reading = |paths| {
        routes.iter().any(|(route, _)| {
            let filter = &route.config.route.filter;
            filter.area_paths == paths && filter.matching.reads_areas()
        })
    };
    let (kept, delivered) = (reading(AreaPaths::Kept), reading(AreaPaths::Delivery));
    let Some((key, origin, commit)) = pulled(event).filter(|_| kept || delivered) else {
        return Zoned::default();
    };
    let Some(named) = config
        .sources
        .get(source)
        .filter(|named| named.areas(&origin.repository).is_some())
    else {
        return Zoned::default();
    };
    let queued = queued(connected, (source, &origin.repository));
    let http = queued.map(|(_, http)| Budgeted::new(http, ports.budget, ports.clock));
    let reach: Option<Reach<'_>> = queued
        .zip(http.as_ref())
        .map(|((queue, _), http)| (queue.as_ref(), http as &dyn DynHttp));
    let mut codeowned = Codeowned::new(
        (source, named, reach),
        (ports.store.pulls(), ports.clock.now()),
    );
    let held = match (kept, commit, ports.store.pulls()) {
        (true, Some(commit), Some(pulls)) => match pulls.pull(&key).await {
            Ok(Some(held)) => {
                Some(held.value.pull).filter(|pull| pull.head.as_deref() == Some(commit))
            }
            _ => None,
        },
        _ => None,
    };
    let kept = match held
        .as_ref()
        .and_then(|pull| Some((pull.files.as_ref()?, pull.base.as_deref())))
    {
        Some((changed, base)) => fallen(&mut codeowned, (&origin.repository, base, changed)).await,
        None => None,
    };
    let delivered = match reach.filter(|_| delivered) {
        Some((queue, http)) => match queue.changed(http, (&origin.repository, key.number)).await {
            Ok(changed) => {
                let base = match event.attribute(BASE) {
                    Some(Attribute::Text(base)) => Some(base.as_str()),
                    _ => None,
                };
                fallen(&mut codeowned, (&origin.repository, base, &changed)).await
            }
            Err(_) => None,
        },
        None => None,
    };
    Zoned {
        kept: kept.map(|areas| with_areas(event, origin, areas)),
        delivered: delivered.map(|areas| with_areas(event, origin, areas)),
    }
}

/// The queue of `source` that reads the repository at `repository`, with
/// the HTTP it is asked through.
fn queued<'c, H>(
    connected: &'c Connected<H>,
    (source, repository): (&SourceName, &str),
) -> Option<(&'c Arc<dyn Queue>, &'c H)> {
    connected.sources.iter().find_map(|(prepared, http)| {
        prepared
            .queue
            .as_ref()
            .filter(|queue| prepared.name == *source && queue.holds(repository))
            .map(|queue| (queue, http))
    })
}
