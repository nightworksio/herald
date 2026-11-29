//! The buttons a route's post carries that act: an offer drawn for each,
//! kept once the post lands (ADR-0098).

use herald_core::{Acts, Announcement, Event, OFFER_BYTES, Offer, OfferId, Offered, Step, Target};
use herald_ports::{Actions, Clock, Http, Signer, Store, Written};
use jiff::Timestamp;

use super::{Run, Stop, stored};

impl<S: Store, C: Clock, G: Signer, H: Http> Run<'_, S, C, G, H> {
    /// The buttons the route's post of `event` carries that act, each
    /// naming an offer of its own, where the route offers any and `event`
    /// names a pull request.
    pub(super) async fn acts(&self, event: &Event) -> Result<Option<Acts>, Stop> {
        let (Some(acting), Some(_), Some(target)) = (
            &self.route.config.route.delivery.act,
            &self.route.workspace,
            Target::of(event),
        ) else {
            return Ok(None);
        };
        let mut offered = Vec::new();
        for verb in &acting.verbs {
            let drawn = self
                .ports
                .signer
                .random(OFFER_BYTES)
                .await
                .and_then(|bytes| <[u8; OFFER_BYTES]>::try_from(bytes).ok())
                .ok_or_else(|| {
                    Stop::Offer("the host drew no random bytes for an offer's id".to_owned())
                })?;
            offered.push(Offered {
                verb: *verb,
                id: OfferId::drawn(drawn),
            });
        }
        Ok(Some(Acts {
            target,
            offered,
            lasts: acting.lasts,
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
        for offered in &acts.offered {
            let offer = Offer {
                id: offered.id.clone(),
                verb: offered.verb,
                destination: self.route.config.route.destination.clone(),
                workspace: workspace.clone(),
                channel: channel.to_owned(),
                message: message.to_owned(),
                target: acts.target.clone(),
                expires,
                pressed: None,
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
