//! A Done press finished: the presser's token asked after once, their
//! signed-in login held to the one the operator names, their role read
//! right before the step, the offer taken in hand by compare-and-set, and
//! the step taken: a planned job re-run once as `herald rerun --apply`
//! re-runs it (ADR-0068), a rule's nudges of the pull request snoozed, a
//! chat gesture recorded for its merge queues, or the pull request approved
//! with the presser's own token (ADR-0098 decision 7, ADR-0109). The step is told in
//! one line where the route's `act_line` says (ADR-0108), and the token is
//! revoked once the step is taken, where the forge lets a public client
//! revoke it.

use herald_core::{Offer, Permission, PressAnswer, Printed, Said, SnoozeKey, Snoozed, Verb};
use herald_kinds::{Approval, Granted, Unpolled};
use herald_ports::{Actions, OperatorToken, Store, Version, Written};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer};
use lunarlight_http::Http;
use lunarlight_rand::Random;

use super::signing::{Reading, written};
use super::{Answered, Kept, Press, doing};
use crate::applying::{Done, rerun_pressed};
use crate::budget::Budgeted;

/// Why a snooze is refused where its presser neither wrote the pull
/// request, nor was asked to review it, nor holds the role.
const UNSNOOZABLE: &str = "a snooze is the author's, a requested reviewer's or a writer's, and you are none of them on this pull request";

/// Why a press is refused where the plan or nudge it names no longer
/// stands.
const UNSTANDING: &str = "the rule that offered it no longer reads this pull request";

/// Why a Review press approving as the person is refused where the presser
/// opened the pull request, as GitHub refuses an author's approval and
/// GitLab does unless a project allows it.
const SELF_APPROVED: &str =
    "herald approves no pull request in its author's name, and you opened this one";

/// Why a Review press approving is refused where the forge names no author
/// for the pull request, so whether the presser opened it is not known.
const AUTHORLESS: &str = "the forge names no author for this pull request, so herald cannot tell whether you opened it and approves nothing";

/// Whether a pull request the forge names `author` for may be approved in
/// the name of `login`: refused where the forge names no author, or names
/// `login`.
///
/// # Errors
///
/// Why not, in plain words.
pub(super) fn approvable(author: Option<&str>, login: &str) -> Result<(), String> {
    match author {
        None => Err(AUTHORLESS.to_owned()),
        Some(author) if author.eq_ignore_ascii_case(login) => Err(SELF_APPROVED.to_owned()),
        Some(_) => Ok(()),
    }
}

impl<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http> Press<'_, '_, S, C, G, H> {
    /// The Done press of a presser signed in as `login`, finished.
    pub(super) async fn done<A: Actions>(
        &self,
        (actions, mut offer, version): (&A, Offer, Version),
        (login, kept): (String, Kept),
    ) -> Answered {
        let reading = match self.reading(&offer) {
            Ok(reading) => reading,
            Err(why) => return self.refused(why, kept),
        };
        let user = self.pressed.user.as_str();
        let signing = offer.signing.contains_key(user);
        let token = match self.polled(&reading, &mut offer).await {
            Ok(token) => token,
            Err(refusal) => {
                let (said, answer) = *refusal;
                if signing && !offer.signing.contains_key(user) {
                    drop(written(actions, &offer, version).await);
                }
                return self.told(&said, Kept { answer, ..kept });
            }
        };
        let (mut answered, revoke) = self
            .signed((actions, offer, version), (&reading, &token), (login, kept))
            .await;
        if revoke && let Err(unrevoked) = reading.signs.revoked(&reading.web, &token).await {
            let unrevoked = format!(
                "the presser's token was not revoked: {}",
                unrevoked.into_reason()
            );
            let troubles: Vec<String> = answered
                .0
                .trouble
                .take()
                .into_iter()
                .chain([unrevoked])
                .collect();
            answered.0.trouble = Some(troubles.join("; "));
        }
        answered
    }

    /// The press of a presser signed in with `token`, checked and its step
    /// taken; and whether `token` is to be revoked.
    async fn signed<A: Actions>(
        &self,
        (actions, mut offer, version): (&A, Offer, Version),
        (reading, token): (&Reading<'_, H>, &OperatorToken),
        (login, kept): (String, Kept),
    ) -> (Answered, bool) {
        let signed_in = match self.operator(reading, token).await {
            Ok(signed_in) => signed_in,
            Err(why) => {
                drop(written(actions, &offer, version).await);
                return (self.refused(why, kept), true);
            }
        };
        let kept = Kept {
            signed_in: Some(signed_in.clone()),
            ..kept
        };
        if !signed_in.eq_ignore_ascii_case(&login) {
            drop(written(actions, &offer, version).await);
            let kept = Kept {
                answer: PressAnswer::Differs,
                ..kept
            };
            return (self.told(&Said::Differs(signed_in), kept), true);
        }
        let least = match self.least(&offer, reading) {
            Ok(least) => least,
            Err(why) => {
                drop(written(actions, &offer, version).await);
                return (self.refused(why, kept), true);
            }
        };
        let api = Budgeted::new(reading.api, self.ports.budget, self.ports.clock);
        let granted = reading
            .signs
            .granted(&api, token, (&offer.target.repository, least))
            .await;
        let enough = match granted {
            Ok(Granted::Enough) => true,
            Ok(Granted::Short(_)) => false,
            Err(unpolled) => {
                drop(written(actions, &offer, version).await);
                return (self.refused(unpolled.into_reason(), kept), true);
            }
        };
        let allowed = (signed_in.as_str(), least, enough);
        if let Err(why) = self.authorised(&offer, reading, allowed).await {
            drop(written(actions, &offer, version).await);
            return (self.refused(why, kept), true);
        }
        offer.pressed = Some(self.ports.clock.now());
        if written(actions, &offer, version).await.is_err() {
            let kept = Kept {
                answer: PressAnswer::InHand,
                ..kept
            };
            return (self.told(&Said::InHand, kept), true);
        }
        let stepped = match offer.verb {
            Verb::Rerun => self.reran(&offer, reading, (token, &signed_in)).await,
            Verb::Queue | Verb::Dequeue => self
                .chat_marked(actions, &offer, &signed_in)
                .await
                .map(|()| None),
            Verb::Snooze => self.snoozed(actions, &offer, &signed_in).await,
            Verb::Review => self.approved(&offer, reading, token).await,
        };
        let answered = match stepped {
            Ok(until) => {
                let kept = Kept {
                    answer: PressAnswer::Done,
                    ..kept
                };
                let untold = self.tell(&offer, until, &signed_in).await;
                let mut answered = self.told(&Said::Done(doing(&offer), until), kept);
                answered.0.trouble = untold;
                answered
            }
            Err(why) => self.refused(why, kept),
        };
        (answered, true)
    }

    /// Whether the presser signed in as `login`, holding `least` or above
    /// where `enough`, may take `offer`'s step, the pull request read now
    /// through `reading` where the step asks: a re-run is a writer's; a
    /// queue is one holding the least role of the repository's chat
    /// queues, on the head the post names; taking it out is also its
    /// author's; a snooze is the author's, a requested reviewer's or a
    /// writer's; an approval is a writer's who did not open the pull
    /// request, on the head the post names.
    async fn authorised(
        &self,
        offer: &Offer,
        reading: &Reading<'_, H>,
        (login, least, enough): (&str, Permission, bool),
    ) -> Result<(), String> {
        let named = |name: &str| name.eq_ignore_ascii_case(login);
        let short = |doing: &str| {
            Err(format!(
                "{doing} asks for the {} role on {}, which you do not hold",
                least.name(),
                offer.target.repository
            ))
        };
        match offer.verb {
            Verb::Queue => {
                let open = self.open(offer, reading).await?;
                super::queuing::unmoved(offer, &open)?;
                if enough {
                    Ok(())
                } else {
                    short("queuing a pull request")
                }
            }
            Verb::Review => {
                let open = self.open(offer, reading).await?;
                super::queuing::unmoved(offer, &open)?;
                approvable(open.author.as_deref(), login)?;
                if enough {
                    Ok(())
                } else {
                    short("approving a pull request")
                }
            }
            Verb::Dequeue | Verb::Snooze | Verb::Rerun if enough => Ok(()),
            Verb::Dequeue => {
                let open = self.open(offer, reading).await?;
                if open.author.as_deref().is_some_and(named) {
                    Ok(())
                } else {
                    Err(format!(
                        "taking a pull request out of a merge queue is its author's, or asks for the {} role on {}, and you are neither",
                        least.name(),
                        offer.target.repository
                    ))
                }
            }
            Verb::Snooze => {
                let pull = self.pull(offer).await?;
                if pull.author.as_deref().is_some_and(named)
                    || pull.reviewers.iter().any(|reviewer| named(reviewer))
                {
                    Ok(())
                } else {
                    Err(UNSNOOZABLE.to_owned())
                }
            }
            Verb::Rerun => short("re-running a job"),
        }
    }

    /// The least role a presser of `offer`'s button holds, read through
    /// `reading`: a queue's for a Queue or Dequeue, else the one the
    /// source's sign-in asks.
    fn least(&self, offer: &Offer, reading: &Reading<'_, H>) -> Result<Permission, String> {
        match offer.verb {
            Verb::Queue | Verb::Dequeue => self.queue_least(offer),
            Verb::Rerun | Verb::Snooze | Verb::Review => reading
                .signs
                .signing()
                .map(|signing| signing.least)
                .map_err(str::to_owned),
        }
    }

    /// The pull request `offer` is of, read now through the view of the
    /// rule that offered it.
    async fn pull(&self, offer: &Offer) -> Result<herald_core::Pull, String> {
        let rule = offer.target.rule.as_deref().ok_or(UNSTANDING)?;
        let view = self
            .config
            .rules
            .get(rule)
            .and_then(|rule| self.config.views.get(&rule.watch.view))
            .ok_or(UNSTANDING)?;
        let sources = crate::report::sources(self.connected, view).map_err(|stop| stop.reason())?;
        let read = crate::report::read_pulls((self.config, &sources, self.ports), (view, false))
            .await
            .map_err(|halted| halted.said(Printed::Configured).reason())?;
        read.pulls
            .into_iter()
            .find(|pull| {
                pull.repository == offer.target.repository && pull.number == offer.target.number
            })
            .ok_or_else(|| UNSTANDING.to_owned())
    }

    /// The job `offer` names re-run once, as `herald rerun --apply` re-runs
    /// it, by the presser signed in with `token` as `login`.
    async fn reran(
        &self,
        offer: &Offer,
        reading: &Reading<'_, H>,
        (token, login): (&OperatorToken, &str),
    ) -> Result<Option<Timestamp>, String> {
        let pressing = self.pressing.ok_or(super::PRESSLESS)?;
        let (Some(rule), Some(job), Some(head)) = (
            offer.target.rule.as_deref(),
            offer.target.job.as_ref(),
            offer.target.head.as_deref(),
        ) else {
            return Err(UNSTANDING.to_owned());
        };
        let flow = (self.config, self.connected, self.ports);
        let applied = rerun_pressed(
            flow,
            (pressing.secrets, pressing.connect),
            (rule, &job.job, head),
            (reading.name, token, login),
        )
        .await?;
        match applied.done {
            Done::Rerun => Ok(None),
            Done::Refused(why) => Err(why),
            Done::Declined(status) => Err(format!("the forge refused the re-run with {status}")),
            Done::Unsettled | Done::Unrecorded(_) => Err(
                "herald could not settle what the call came to, so it never asks for this job again".to_owned(),
            ),
        }
    }

    /// The pull request `offer` is of approved at the post's head with the
    /// presser's `token`, through the source's approver.
    async fn approved(
        &self,
        offer: &Offer,
        reading: &Reading<'_, H>,
        token: &OperatorToken,
    ) -> Result<Option<Timestamp>, String> {
        let approver = reading.approver.as_ref().ok_or(UNSTANDING)?;
        let head = offer.target.head.as_deref().ok_or(UNSTANDING)?;
        let approval = Approval {
            repository: &offer.target.repository,
            number: offer.target.number,
            head,
        };
        let api = Budgeted::new(reading.api, self.ports.budget, self.ports.clock);
        approver
            .approved(&api, token, approval)
            .await
            .map(|()| None)
            .map_err(Unpolled::into_reason)
    }

    /// The rule's nudges of the pull request `offer` is of snoozed for its
    /// length, by `login`; until when.
    async fn snoozed<A: Actions>(
        &self,
        actions: &A,
        offer: &Offer,
        login: &str,
    ) -> Result<Option<Timestamp>, String> {
        let (Some(rule), Some(lasts)) = (offer.target.rule.as_ref(), offer.snoozes) else {
            return Err(UNSTANDING.to_owned());
        };
        let key = SnoozeKey {
            rule: rule.clone(),
            host: offer.target.host.clone(),
            repository: offer.target.repository.clone(),
            number: offer.target.number,
        };
        let until = self
            .ports
            .clock
            .now()
            .checked_add(lasts)
            .unwrap_or(Timestamp::MAX);
        let kept = actions
            .snoozed(&key)
            .await
            .map_err(|error| format!("the snooze could not be read: {error}"))?;
        let record = Snoozed {
            key,
            until,
            by: login.to_owned(),
        };
        match actions
            .put_snoozed(&record, kept.map(|kept| kept.version))
            .await
        {
            Ok(Written::Written(_)) => Ok(Some(until)),
            Ok(Written::Conflict) => Err("another press snoozed it first".to_owned()),
            Err(error) => Err(format!("the snooze could not be written: {error}")),
        }
    }
}
