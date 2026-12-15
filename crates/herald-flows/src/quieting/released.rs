//! What a route held for its quiet hours, announced at the first round at
//! or after they end: each event read again as the config takes it now,
//! then as one group of at most `most` events a message, or one by one in
//! the order they came (ADR-0096).

use std::collections::BTreeMap;

use herald_config::Config;
use herald_core::{
    Entry, Event, Group, Hold, Key, Pending, QUIET_MOST, QuietDeliver, Reach, RouteId, SourceName,
    Subject, Visibility, shown,
};
use herald_ports::{Ledger, Store, Versioned, Waiting, Written};
use lunarlight_clock::Clock;
use lunarlight_crypto::Signer;
use lunarlight_http::Http;
use lunarlight_rand::Random;

use crate::announce::{
    Announced, Outcome, Ports, Run, Stop, Within, announce_within, kept_latest, stored,
};
use crate::grouping::{admitted, forgotten, landed_but};
use crate::poll::held::{UNLISTED, as_now};
use crate::poll::{Fresh, Sweep, Swept};
use crate::prepare::{Connected, PreparedRoute};

/// Why a held event is let go unannounced: the config no longer lets it
/// reach the route.
const UNROUTED: &str = "the config no longer lets it reach the route its quiet hours held it on";

/// What the key of an announcement of quiet hours begins with, before the
/// identity of its first event.
pub(crate) const QUIET_KEY: &str = "quiet/";

/// A held event as the route reads it now.
struct Read {
    kept: Versioned<Pending>,
    source: SourceName,
    path: Option<String>,
    event: Event,
    reach: Option<Reach>,
}

/// What a round does with the records a route holds for its quiet hours.
struct Releasing<'a, 'p, S, C, G, H> {
    config: &'a Config,
    connected: &'a Connected<H>,
    ports: &'a Ports<'p, S, C, G>,
    run: &'a str,
    prepared: &'a PreparedRoute,
    http: &'a H,
}

/// What a round did with `records`, each an event a route held for its quiet
/// hours, under `run`: each whose hours ended announced as its route
/// delivers them, or let go where the config no longer lets it reach the
/// route; each of a route there no longer is forgotten.
pub(crate) async fn released<S: Store, C: Clock, G: Signer + Random, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    run: &str,
    records: Vec<Versioned<Pending>>,
) -> Vec<Swept> {
    let now = ports.clock.now();
    let mut routes: BTreeMap<RouteId, Vec<Versioned<Pending>>> = BTreeMap::new();
    for kept in records {
        if let Hold::Quiet { route, .. } = &kept.value.hold {
            routes.entry(route.clone()).or_default().push(kept);
        }
    }
    let mut swept = Vec::new();
    for (route, mut records) in routes {
        let found = connected
            .routes
            .iter()
            .find(|(prepared, _)| prepared.config.route.id == route);
        let Some((prepared, http)) = found else {
            for kept in &records {
                swept.extend(forgotten(ports.store, &route, &kept.value.hold).await);
            }
            continue;
        };
        let quiet = prepared.config.route.delivery.quiet.as_ref();
        records.retain(|kept| quiet.is_none() || kept.value.due_at(now));
        records.sort_by_key(|kept| (kept.value.due, kept.value.opened));
        let deliver = quiet.map_or(QuietDeliver::Each, |quiet| quiet.deliver);
        let most = quiet.map_or(QUIET_MOST, |quiet| quiet.most);
        let releasing = Releasing {
            config,
            connected,
            ports,
            run,
            prepared,
            http,
        };
        let mut windows: Vec<Vec<Versioned<Pending>>> = Vec::new();
        for kept in records {
            match windows.last_mut() {
                Some(window)
                    if window
                        .last()
                        .is_some_and(|last| last.value.due == kept.value.due) =>
                {
                    window.push(kept);
                }
                _ => windows.push(vec![kept]),
            }
        }
        for window in windows {
            swept.extend(releasing.window(window, deliver, most).await);
        }
    }
    swept
}

impl<S: Store, C: Clock, G: Signer + Random, H: Http> Releasing<'_, '_, S, C, G, H> {
    fn route(&self) -> &RouteId {
        &self.prepared.config.route.id
    }

    /// What became of the records of one window's quiet hours: an edit of a
    /// post the route made, and every event where it delivers each, announced
    /// alone; the rest that the config still lets reach the route announced
    /// as one, `most` a message.
    async fn window(
        &self,
        records: Vec<Versioned<Pending>>,
        deliver: QuietDeliver,
        most: usize,
    ) -> Vec<Swept> {
        let mut swept = Vec::new();
        let mut together = Vec::new();
        for kept in records {
            let read = match self.read(kept).await {
                Ok(Some(read)) => read,
                Ok(None) => continue,
                Err(said) => {
                    swept.push(*said);
                    continue;
                }
            };
            if deliver == QuietDeliver::Each || read.event.edited() {
                swept.push(self.alone(read).await);
            } else {
                together.push(read);
            }
        }
        let mut taken = Vec::new();
        for read in together {
            match self.taken(read).await {
                Ok(Some(read)) => taken.push(read),
                Ok(None) => {}
                Err(said) => swept.push(*said),
            }
        }
        let chunks = taken.chunks(most.max(1));
        for (lead, chunk) in chunks.filter_map(|chunk| Some((chunk.first()?, chunk))) {
            swept.push(self.together(lead, chunk).await);
        }
        swept
    }

    /// The event `kept` holds, as the route reads it now; none where its
    /// record held none and is dropped; or what became of it where it is
    /// let go, or cannot be read.
    async fn read(&self, kept: Versioned<Pending>) -> Result<Option<Read>, Box<Swept>> {
        let Some(held) = kept.value.events.first().cloned() else {
            let source = SourceName::new(self.route().as_str());
            return self.forget(&kept, &source).await.map(|()| None);
        };
        match as_now(self.connected, self.ports, &held).await {
            Err(stop) => Err(Box::new(stopped(&held.source, stop))),
            Ok(None) => {
                self.forget(&kept, &held.source).await?;
                Err(Box::new(withheld(&held.source, UNLISTED)))
            }
            Ok(Some((event, reach, path))) => Ok(Some(Read {
                source: held.source,
                path,
                event,
                reach,
                kept,
            })),
        }
    }

    /// `read`, where the config still lets it reach the route and the route
    /// never announced it; none where the route announced it before, its
    /// record dropped; what became of it where it is let go.
    async fn taken(&self, read: Read) -> Result<Option<Read>, Box<Swept>> {
        let route = &self.prepared.config.route;
        let reaches = route.takes(read.reach.as_ref(), &read.source, &read.event)
            && admitted(self.config, self.route(), &read.event)
            && self.config.places(&self.prepared.config, read.event.kind());
        if !reaches {
            self.forget(&read.kept, &read.source).await?;
            return Err(Box::new(withheld(&read.source, UNROUTED)));
        }
        let member = Key::derive(self.route(), read.event.identity());
        match self.ports.store.ledger().entry(&member).await {
            Err(error) => Err(Box::new(stopped(&read.source, stored(error)))),
            Ok(Some(_)) => self.forget(&read.kept, &read.source).await.map(|()| None),
            Ok(None) => Ok(Some(read)),
        }
    }

    /// What the route did with `read` announced alone, as it announces
    /// every event, its quiet hours holding it no longer: its record dropped
    /// unless the route stopped.
    async fn alone(&self, read: Read) -> Swept {
        let routes = std::slice::from_ref(self.route());
        let holder = format!("{}/{}", self.run, self.route().as_str());
        let announced = announce_within(
            self.config,
            self.connected,
            self.ports,
            &read.source,
            &read.event,
            Within {
                routes: Some(routes),
                reach: read.reach.as_ref(),
                released: true,
                ..Within::default()
            },
            &holder,
        )
        .await;
        let settled = announced
            .iter()
            .all(|announced| !matches!(announced.outcome, Outcome::Stopped { .. }));
        if settled && let Err(said) = self.forget(&read.kept, &read.source).await {
            return *said;
        }
        let withheld = announced.is_empty().then(|| UNROUTED.to_owned());
        Swept {
            source: read.source,
            member: read.path,
            outcome: Sweep::Released {
                announced: vec![Fresh {
                    event: read.event,
                    announced,
                    held: None,
                }],
                withheld,
            },
        }
    }

    /// What the route did with `chunk` announced as one, `lead` first:
    /// once it landed, each event recorded as announced in it, its record
    /// dropped, and its project's last announcement kept.
    async fn together(&self, lead: &Read, chunk: &[Read]) -> Swept {
        let events: Vec<Event> = chunk.iter().map(|read| read.event.clone()).collect();
        let ordered: Vec<&Event> = events.iter().collect();
        let key = format!("{QUIET_KEY}{}", lead.event.identity().as_str());
        let holder = format!("{}/{}", self.run, self.route().as_str());
        let running = Run {
            ports: self.ports,
            route: self.prepared,
            kinds: &self.config.kinds,
            people: &self.config.people,
            http: self.http,
            holder: &holder,
            lease: self.config.announce.lease,
            kept: self.config.retention.ledger,
            seen: strictest(&events),
            view: None,
            advised: false,
            ruled: None,
            chatted: false,
        };
        let subject = Subject {
            event: &lead.event,
            group: Some(Group {
                key: &key,
                events: &ordered,
            }),
            view: None,
        };
        let mut outcome = running
            .announce_group(subject, &self.config.templates)
            .await;
        if matches!(outcome, Outcome::Sent { .. } | Outcome::AlreadyAnnounced) {
            outcome = match self.recorded(&key, chunk).await {
                Ok(()) => {
                    for event in &events {
                        outcome = kept_latest(
                            self.ports.store,
                            event,
                            self.route(),
                            outcome,
                            self.config.announce.latest_attempts,
                        )
                        .await;
                    }
                    outcome
                }
                Err(reason) => landed_but(outcome, reason),
            };
        }
        Swept {
            source: lead.source.clone(),
            member: lead.path.clone(),
            outcome: Sweep::Released {
                announced: vec![Fresh {
                    event: lead.event.clone(),
                    announced: vec![Announced {
                        route: self.route().clone(),
                        outcome,
                    }],
                    held: None,
                }],
                withheld: None,
            },
        }
    }

    /// Each event of `chunk` recorded as announced in the group `key`, then
    /// its record dropped, so a round that stops part-way announces none of
    /// them again.
    async fn recorded(&self, key: &str, chunk: &[Read]) -> Result<(), Stop> {
        let now = self.ports.clock.now();
        let ledger = self.ports.store.ledger();
        for read in chunk {
            let member = Key::derive(self.route(), read.event.identity());
            let entry =
                Entry::grouped(member, key, shown(&read.event), now).through(read.event.source());
            let expected = ledger
                .entry(&member)
                .await
                .map_err(stored)?
                .map(|kept| kept.version);
            if ledger.put_entry(&entry, expected).await.map_err(stored)? == Written::Conflict {
                return Err(Stop::Store(format!(
                    "another run wrote the entry of {} first",
                    read.event.identity().as_str()
                )));
            }
        }
        for read in chunk {
            self.ports
                .store
                .waiting()
                .drop_pending(&read.kept.value.hold)
                .await
                .map_err(stored)?;
        }
        Ok(())
    }

    /// The record `kept`, of an event from `source`, dropped; or what became
    /// of the event where it could not be.
    async fn forget(
        &self,
        kept: &Versioned<Pending>,
        source: &SourceName,
    ) -> Result<(), Box<Swept>> {
        self.ports
            .store
            .waiting()
            .drop_pending(&kept.value.hold)
            .await
            .map_err(|error| Box::new(stopped(source, stored(error))))
    }
}

/// Who may see the strictest of `events`, each as its origin bounds it;
/// anyone where none is bounded.
fn strictest(events: &[Event]) -> Visibility {
    events
        .iter()
        .filter_map(Event::bounded_by)
        .max()
        .unwrap_or(Visibility::Public)
}

/// A round that stopped on an event from `source`, for `reason`.
fn stopped(source: &SourceName, reason: Stop) -> Swept {
    Swept {
        source: source.clone(),
        member: None,
        outcome: Sweep::Stopped(reason),
    }
}

/// An event from `source` let go unannounced, for `why`.
fn withheld(source: &SourceName, why: &str) -> Swept {
    Swept {
        source: source.clone(),
        member: None,
        outcome: Sweep::Released {
            announced: Vec::new(),
            withheld: Some(why.to_owned()),
        },
    }
}
