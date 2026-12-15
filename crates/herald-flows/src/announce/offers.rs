//! The buttons a route's post carries that act: an offer drawn for each,
//! kept once the post lands (ADR-0098).

use std::collections::BTreeMap;

use herald_config::Config;
use herald_core::{
    Acts, Announcement, Attribute, Event, Kind, OFFER_BYTES, Offer, OfferId, Offered, REPOSITORY,
    SourceName, Step, Target, Verb,
};
use herald_ports::{Actions, Store, Written};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::Http;
use lunarlight_rand::Random;

use super::{Run, Stop, stored};
use crate::prepare::Connected;

/// The source reading the repository of `event`, the rule `source`'s
/// event, which has no origin, and its kind: the first of the rule's
/// view's sources that holds the repository, as its plans read it.
pub(crate) fn ruled<H>(
    (config, connected): (&Config, &Connected<H>),
    source: &SourceName,
    event: &Event,
) -> Option<(SourceName, &'static str)> {
    if event.origin().is_some() {
        return None;
    }
    let Some(Attribute::Text(repository)) = event.attribute(REPOSITORY) else {
        return None;
    };
    let view = config
        .views
        .get(&config.rules.get(source.as_str())?.watch.view)?;
    connected
        .sources
        .iter()
        .filter(|(prepared, _)| view.sources.contains(&prepared.name))
        .find(|(prepared, _)| {
            prepared
                .queue
                .as_ref()
                .is_some_and(|queue| queue.holds(repository))
        })
        .and_then(|(prepared, _)| {
            let kind = config.sources.get(&prepared.name)?.kind();
            Some((prepared.name.clone(), kind))
        })
}

/// Whether a merge queue of the repository of the pull request `event`
/// names, read through its source, takes a chat gesture, the source of a
/// rule's event being `ruled`'s (ADR-0098 decision 6).
pub(crate) fn chatted(
    config: &Config,
    event: &Event,
    ruled: Option<&(SourceName, &'static str)>,
) -> bool {
    Target::of(event, ruled.map(|(name, kind)| (name, *kind))).is_some_and(|target| {
        target
            .source
            .as_ref()
            .is_some_and(|source| !config.chat_queues(source, &target.repository).is_empty())
    })
}

impl<S: Store, C: Clock, G: Random, H: Http> Run<'_, S, C, G, H> {
    /// The buttons the route's post of `event` carries that act, each
    /// naming an offer of its own, where the route offers any and `event`
    /// names a pull request.
    pub(super) fn acts(&self, event: &Event) -> Result<Option<Acts>, Stop> {
        let (Some(acting), Some(_), Some(target)) = (
            &self.route.config.route.delivery.act,
            &self.route.workspace,
            Target::of(event, self.ruled.map(|(name, kind)| (name, *kind))),
        ) else {
            return Ok(None);
        };
        let mut offered = Vec::new();
        for verb in acting.acts.iter().flat_map(|act| act.verbs()) {
            let lengths = match verb {
                Verb::Rerun if target.job.is_none() => Vec::new(),
                Verb::Snooze if event.kind() != &Kind::NUDGE => Vec::new(),
                Verb::Snooze => acting.snooze.iter().copied().map(Some).collect(),
                Verb::Queue | Verb::Dequeue if !self.chatted => Vec::new(),
                _ => vec![None],
            };
            for snoozes in lengths {
                let id = drawn(self.ports.signer.bytes(OFFER_BYTES).ok())?;
                offered.push(Offered {
                    verb: *verb,
                    id,
                    snoozes,
                });
            }
        }
        if offered.is_empty() {
            return Ok(None);
        }
        Ok(Some(Acts {
            target,
            offered,
            lasts: acting.lasts,
            confirm: acting.confirm,
        }))
    }

    /// Keeps the offer each button of `announcement` names, once its post
    /// landed as `message` (ADR-0098).
    pub(super) async fn offered(
        &self,
        step: &Step,
        announcement: &Announcement,
        message: Option<&str>,
    ) -> Result<(), Stop> {
        let (Step::Post, Some(acts), Some(workspace), Some(message), Some(channel)) = (
            step,
            &announcement.acts,
            &self.route.workspace,
            message,
            self.route.config.options.place(),
        ) else {
            return Ok(());
        };
        let Some(actions) = self.ports.store.actions() else {
            return Err(Stop::Offer(
                "the store keeps no offer a press could name".to_owned(),
            ));
        };
        let expires = self
            .ports
            .clock
            .now()
            .checked_add(acts.lasts)
            .unwrap_or(Timestamp::MAX);
        let destination = &self.route.config.route.destination;
        for offered in &acts.offered {
            let id = if self.route.by_post {
                OfferId::of_post(
                    (destination, channel, message),
                    offered.verb,
                    offered.snoozes,
                )
            } else {
                offered.id.clone()
            };
            let offer = Offer {
                id,
                verb: offered.verb,
                destination: destination.clone(),
                workspace: workspace.clone(),
                channel: channel.to_owned(),
                message: message.to_owned(),
                target: acts.target.clone(),
                expires,
                confirm: acts.confirm,
                snoozes: offered.snoozes,
                signing: BTreeMap::new(),
                handing: BTreeMap::new(),
                pressed: None,
                route: Some(self.route.config.route.id.clone()),
            };
            if actions.put_offer(&offer, None).await.map_err(stored)? == Written::Conflict {
                return Err(Stop::Offer(
                    "another offer of the same id was kept first".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

/// The offer id the host's draw of `bytes` writes, where it drew them.
fn drawn(bytes: Option<Vec<u8>>) -> Result<OfferId, Stop> {
    bytes
        .and_then(|bytes| <[u8; OFFER_BYTES]>::try_from(bytes).ok())
        .map(OfferId::drawn)
        .ok_or_else(|| Stop::Offer("the host drew no random bytes for an offer's id".to_owned()))
}
