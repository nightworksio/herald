//! A Review press on a GitLab source that approves with each person's
//! stored Approve token: the presser shown how to hand theirs over where
//! none is kept, asked to confirm where one is, and on the Confirm press the
//! merge request read with the source's read credential, the token opened
//! and the one approval made with it; a token GitLab names someone else
//! for is deleted (ADR-0110).

use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, Phrase, PressAnswer, Said, SourceName, Stage, digest,
    hand_over_capability,
};
use herald_kinds::{Approval, HandOver, TokenApprover};
use herald_ports::{Actions, Clock, Http, Signer, Store, Version};
use jiff::Timestamp;

use super::signing::{SOURCELESS, written};
use super::steps::SELF_APPROVED;
use super::{Answered, Kept, PRESSLESS, Press, doing};
use crate::approve_tokens::{opened, owned};
use crate::budget::Budgeted;

/// Where the hand-over page is served, before its offer and capability.
pub(crate) const HAND_OVER: &str = "/hand-over/";

/// How many random bytes a hand-over capability is drawn from.
const CAPABILITY_BYTES: usize = 32;

/// Why a hand-over by page is refused where herald has no public address.
const UNADDRESSED: &str = "herald's config gives no [server] url, so there is no page to hand your token over at; ask the operator";

/// Why a press is refused where its stored token has ended.
const ENDED: &str = "your stored Approve token has ended, so herald deleted it; press Review again to hand over a new one";

/// The press's offer, as read, and the version it was read at.
type Pressing<'a, A> = (&'a A, Offer, Version);

impl<S: Store, C: Clock, G: Signer, H: Http> Press<'_, '_, S, C, G, H> {
    /// The Review press of `person`, known on the forge as `login`, on the
    /// source `name`, whose `approver` approves with stored tokens.
    pub(super) async fn stored<A: Actions>(
        &self,
        (actions, offer, version): Pressing<'_, A>,
        (name, approver): (&SourceName, &dyn TokenApprover),
        (person, login, kept): (String, String, Kept),
    ) -> Answered {
        let key = ApproveTokenKey {
            source: name.as_str().to_owned(),
            person,
        };
        let record = match actions.approve_token(&key).await {
            Ok(record) => record,
            Err(error) => {
                return self
                    .unavailable(format!("the stored token could not be read: {error}"), kept);
            }
        };
        let Some(record) = record else {
            return self
                .hand_over((actions, offer, version), approver, &key, kept)
                .await;
        };
        match self.pressed.button.stage {
            Stage::Pressed | Stage::Done => {
                let kept = Kept {
                    answer: PressAnswer::Confirming,
                    ..kept
                };
                let confirm = (Stage::Confirmed, Phrase::ConfirmButton);
                self.asked(&Said::Confirming(doing(&offer)), confirm, kept)
            }
            Stage::Confirmed => {
                let pressing = (actions, offer, version);
                self.approved_stored(pressing, approver, (name, &record.value), (login, kept))
                    .await
            }
        }
    }

    /// The presser shown how to hand over their token for `key`: on a
    /// one-time page whose capability `offer` keeps the digest of, written
    /// over `version`, or through the operator.
    async fn hand_over<A: Actions>(
        &self,
        (actions, mut offer, version): Pressing<'_, A>,
        approver: &dyn TokenApprover,
        key: &ApproveTokenKey,
        kept: Kept,
    ) -> Answered {
        let approving = approver.approving();
        let kept = Kept {
            answer: PressAnswer::HandingOver,
            ..kept
        };
        let said = match approving.hand_over {
            HandOver::Operator => Said::HandOverOperator {
                source: key.source.clone(),
                person: key.person.clone(),
                expiry: approving.expiry,
                whose: approving.whose,
            },
            HandOver::Page => {
                let Some(url) = &self.config.server.url else {
                    return self.refused(UNADDRESSED.to_owned(), kept);
                };
                let capability = match self.capability_kept(actions, &mut offer, version).await {
                    Ok(capability) => capability,
                    Err(trouble) => return self.unavailable(trouble, kept),
                };
                Said::HandOverPage {
                    source: key.source.clone(),
                    page: format!(
                        "{}{HAND_OVER}{}/{capability}",
                        url.trim_end_matches('/'),
                        offer.id
                    ),
                    until: offer.expires,
                    expiry: approving.expiry,
                    whose: approving.whose,
                }
            }
        };
        self.told(&said, kept)
    }

    /// A hand-over page's capability, drawn for the presser and kept as its
    /// digest in `offer`, written over `version`.
    async fn capability_kept<A: Actions>(
        &self,
        actions: &A,
        offer: &mut Offer,
        version: Version,
    ) -> Result<String, String> {
        let drawn = self
            .ports
            .signer
            .random(CAPABILITY_BYTES)
            .await
            .filter(|drawn| drawn.len() == CAPABILITY_BYTES)
            .ok_or("no capability could be drawn")?;
        let capability = hand_over_capability(&drawn);
        offer
            .handing
            .insert(self.pressed.user.clone(), digest(&capability));
        written(actions, offer, version).await?;
        Ok(capability)
    }

    /// The Confirm press of the presser known on the forge as `login`,
    /// approving `offer`'s merge request on the source `name` with the
    /// token `record` keeps.
    async fn approved_stored<A: Actions>(
        &self,
        (actions, mut offer, version): Pressing<'_, A>,
        approver: &dyn TokenApprover,
        (name, record): (&SourceName, &ApproveToken),
        (login, kept): (String, Kept),
    ) -> Answered {
        let Some(pressing) = self.pressing else {
            return self.refused(PRESSLESS.to_owned(), kept);
        };
        let approving = approver.approving();
        let now = self.ports.clock.now();
        if approving.expiry && record.expires.is_some_and(|ends| ends <= now) {
            if let Err(error) = actions.forget_approve_token(&record.key).await {
                return self.unavailable(
                    format!("the ended token could not be deleted: {error}"),
                    kept,
                );
            }
            return self.refused(ENDED.to_owned(), kept);
        }
        let Some(api) = self
            .connected
            .sources
            .iter()
            .find(|(prepared, _)| prepared.name == *name)
            .map(|(_, http)| Budgeted::new(http, self.ports.budget, self.ports.clock))
        else {
            return self.refused(SOURCELESS.to_owned(), kept);
        };
        let open = match standing(approver, &api, &offer, &login).await {
            Ok(open) => open,
            Err(why) => return self.refused(why, kept),
        };
        let token = match opened((self.ports.signer, pressing.secrets), approving, record).await {
            Ok(token) => token,
            Err(trouble) => return self.unavailable(trouble, kept),
        };
        match held_to(actions, approver, (&api, &token), (record, &login, now)).await {
            Ok(()) => {}
            Err(Ok(why)) => return self.refused(why, kept),
            Err(Err(trouble)) => return self.unavailable(trouble, kept),
        }
        offer.pressed = Some(now);
        if written(actions, &offer, version).await.is_err() {
            let kept = Kept {
                answer: PressAnswer::InHand,
                ..kept
            };
            return self.told(&Said::InHand, kept);
        }
        let approval = Approval {
            repository: &offer.target.repository,
            number: offer.target.number,
            head: &open.head,
        };
        let approvers = match approver.approved_by(&api, &token, approval).await {
            Ok(approvers) => approvers,
            Err(unpolled) => return self.refused(unpolled.into_reason(), kept),
        };
        if !approvers
            .iter()
            .any(|approver| approver.eq_ignore_ascii_case(&login))
        {
            let kept = Kept {
                answer: PressAnswer::Unowned,
                ..kept
            };
            let (mut answered, kept) = self.told(&Said::Unowned(approvers), kept);
            if let Err(error) = actions.forget_approve_token(&record.key).await {
                answered.trouble = Some(format!(
                    "the token GitLab named someone else for could not be deleted: {error}"
                ));
            }
            return (answered, kept);
        }
        let kept = Kept {
            answer: PressAnswer::Done,
            ..kept
        };
        let untold = self.tell(&offer, None, &login).await;
        let (mut answered, kept) = self.told(&Said::Done(doing(&offer), None), kept);
        if let Some(ends) = ending(record, approving, now) {
            let warned = self.wording.say(&Said::TokenEnds(ends));
            answered.said = format!("{} {warned}", answered.said);
        }
        answered.trouble = untold;
        (answered, kept)
    }
}

/// The merge request `offer` is of, read now through `api` by `approver`,
/// where it is open at the offer's head and `login` did not open it.
///
/// # Errors
///
/// Why not, in plain words.
async fn standing(
    approver: &dyn TokenApprover,
    api: &dyn herald_ports::DynHttp,
    offer: &Offer,
    login: &str,
) -> Result<herald_kinds::OpenPull, String> {
    let target = &offer.target;
    let open = approver
        .head(api, (&target.repository, target.number))
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?
        .ok_or("it is no longer open")?;
    super::queuing::unmoved(offer, &open)?;
    if open
        .author
        .as_deref()
        .is_some_and(|author| author.eq_ignore_ascii_case(login))
    {
        return Err(SELF_APPROVED.to_owned());
    }
    Ok(open)
}

/// Whether GitLab, asked through `api` by `approver`, still holds `token`,
/// kept as `record`, to the person known as `login` at `now`; one it no
/// longer holds deleted from `actions`.
///
/// # Errors
///
/// Why not, to refuse the press with; or, inside, what could not be
/// deleted, for the log.
async fn held_to<A: Actions>(
    actions: &A,
    approver: &dyn TokenApprover,
    (api, token): (&dyn herald_ports::DynHttp, &herald_ports::Secret),
    (record, login, now): (&ApproveToken, &str, Timestamp),
) -> Result<(), Result<String, String>> {
    let Err(unowned) = owned(approver, (api, token), login, now).await else {
        return Ok(());
    };
    if !unowned.spent {
        return Err(Ok(unowned.why));
    }
    actions
        .forget_approve_token(&record.key)
        .await
        .map_err(|error| {
            Err(format!(
                "a token GitLab no longer holds to its person could not be deleted: {error}"
            ))
        })?;
    Err(Ok(format!(
        "{}; herald deleted it, so press Review again to hand over your own",
        unowned.why
    )))
}

/// When `record`'s token ends, where its source reads that and it ends
/// within the source's warning of `now`.
fn ending(
    record: &ApproveToken,
    approving: &herald_kinds::TokenApproving,
    now: Timestamp,
) -> Option<Timestamp> {
    let ends = record.expires.filter(|_| approving.expiry)?;
    (ends.duration_since(now) <= approving.warn).then_some(ends)
}
