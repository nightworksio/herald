//! A Review press on a GitLab source that approves as herald, with the
//! source's bot token: the presser asked to confirm, and on the Confirm
//! press the merge request, who approved it, the presser's role and the
//! bot's role read with the source's read credential, and the one approval
//! made as the bot, never for a presser or a bot that approved already
//! (ADR-0111).

use herald_core::{Offer, Permission, Phrase, PressAnswer, Said, SourceName, Stage};
use herald_kinds::{Approval, BotApprover};
use herald_ports::{Actions, Clock, DynHttp, Http, Secret, Signer, Store, Version};

use super::signing::{SOURCELESS, written};
use super::stored::standing;
use super::{Answered, Kept, PRESSLESS, Press, doing};

/// Why a Review press is refused where its source approves as herald and
/// gives no bot token.
const UNBOTTED: &str = "Approve on this GitLab source acts as herald's bot, and the operator has given it no approve_bot token, so herald approves nothing; ask the operator to give approve_bot, or approve = \"page\" to open the merge request's page";

/// Why a press is refused where GitLab names no author for the merge
/// request, so herald cannot tell whether the presser opened it.
const AUTHORLESS: &str = "GitLab names no author for this merge request, so herald cannot tell whether you opened it and approves nothing";

/// Why a press is refused where the merge request has more commits than
/// herald reads.
const UNCOUNTED: &str = "this merge request has more commits than herald reads, so herald cannot tell whether you added one and approves nothing";

/// Why a press is refused where the presser added a commit.
const COMMITTED: &str =
    "you added a commit to this merge request, so herald's bot approves nothing for you";

/// The role herald's bot must hold on the project to approve: GitLab's
/// Developer role.
const BOT_LEAST: Permission = Permission::Write;

/// The press's offer, as read, and the version it was read at.
type Pressing<'a, A> = (&'a A, Offer, Version);

impl<S: Store, C: Clock, G: Signer, H: Http> Press<'_, '_, S, C, G, H> {
    /// The Review press of the presser known on the forge as `login` on the
    /// source `name`, whose `approver` approves as herald.
    pub(super) async fn as_herald<A: Actions>(
        &self,
        (actions, mut offer, version): Pressing<'_, A>,
        (name, approver): (&SourceName, &dyn BotApprover),
        (login, kept): (String, Kept),
    ) -> Answered {
        let approving = approver.approving();
        let Some(secret) = &approving.token else {
            return self.refused(UNBOTTED.to_owned(), kept);
        };
        if self.pressed.button.stage != Stage::Confirmed {
            let kept = Kept {
                answer: PressAnswer::Confirming,
                ..kept
            };
            let confirm = (Stage::Confirmed, Phrase::ConfirmButton);
            return self.asked(&Said::Confirming(doing(&offer)), confirm, kept);
        }
        let Some(pressing) = self.pressing else {
            return self.refused(PRESSLESS.to_owned(), kept);
        };
        let Some(api) = self.source_api(name) else {
            return self.refused(SOURCELESS.to_owned(), kept);
        };
        let target = &offer.target;
        let read = approver
            .head(&api, (&target.repository, target.number))
            .await;
        let open = match standing(read, &offer, &login) {
            Ok(open) if open.author.is_some() => open,
            Ok(_) => return self.refused(AUTHORLESS.to_owned(), kept),
            Err(why) => return self.refused(why, kept),
        };
        if let Err(why) = presser_holds(approver, &api, &offer, &login).await {
            return self.refused(why, kept);
        }
        let token = match pressing.secrets.secret_boxed(&secret.secret).await {
            Ok(token) => token,
            Err(error) => {
                return self.unavailable(format!("the bot token could not be read: {error}"), kept);
            }
        };
        let bot = match bot_holds(approver, (&api, &token), &offer).await {
            Ok(bot) => bot,
            Err(why) => return self.refused(why, kept),
        };
        if let Err(why) = unapproved(approver, &api, &offer, (&login, &bot)).await {
            return self.refused(why, kept);
        }
        offer.pressed = Some(self.ports.clock.now());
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
        if !approvers.iter().any(|by| by.eq_ignore_ascii_case(&bot)) {
            return self.refused(
                format!("GitLab did not name herald's bot {bot} as having approved"),
                kept,
            );
        }
        let kept = Kept {
            answer: PressAnswer::Done,
            ..kept
        };
        let untold = self.tell(&offer, None, &login).await;
        let (mut answered, kept) = self.told(&Said::Done(doing(&offer), None), kept);
        answered.trouble = untold;
        (answered, kept)
    }
}

/// Whether `login`, as GitLab names them through `api` to `approver`, holds
/// the source's least role on `offer`'s project and, where the source
/// refuses committers, added no commit to it under their GitLab name.
///
/// # Errors
///
/// Why not, in plain words.
async fn presser_holds(
    approver: &dyn BotApprover,
    api: &dyn DynHttp,
    offer: &Offer,
    login: &str,
) -> Result<(), String> {
    let repository = &offer.target.repository;
    let least = approver.approving().least;
    let (id, name) = approver
        .account(api, login)
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?
        .ok_or_else(|| format!("GitLab names no account {login}"))?;
    if !holding(approver, api, (repository, id), least).await? {
        return Err(format!(
            "approving a pull request asks for the {} role on {repository}, which you do not hold",
            least.name()
        ));
    }
    if !approver.approving().committers {
        return Ok(());
    }
    let named = approver
        .committed(api, (repository, offer.target.number))
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?
        .ok_or(UNCOUNTED)?;
    if named.iter().any(|named| named.eq_ignore_ascii_case(&name)) {
        return Err(COMMITTED.to_owned());
    }
    Ok(())
}

/// The username of the bot `token` is of, as GitLab names it through `api`
/// to `approver`, where it holds the Developer role or above on `offer`'s
/// project.
///
/// # Errors
///
/// Why not, in plain words.
async fn bot_holds(
    approver: &dyn BotApprover,
    (api, token): (&dyn DynHttp, &Secret),
    offer: &Offer,
) -> Result<String, String> {
    let repository = &offer.target.repository;
    let (id, bot) = approver
        .user(api, token)
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?;
    if holding(approver, api, (repository, id), BOT_LEAST).await? {
        return Ok(bot);
    }
    Err(format!(
        "herald's bot {bot} holds less than GitLab's Developer role on {repository}, so it approves nothing; ask the operator to give it that role"
    ))
}

/// Whether neither `login` nor the bot `bot` has approved `offer`'s merge
/// request, as GitLab names its approvers through `api` to `approver`, so
/// that one press adds one approval and a person who approved in their own
/// name adds none through the bot.
///
/// # Errors
///
/// Why not, in plain words.
async fn unapproved(
    approver: &dyn BotApprover,
    api: &dyn DynHttp,
    offer: &Offer,
    (login, bot): (&str, &str),
) -> Result<(), String> {
    let target = &offer.target;
    let approvers = approver
        .approvers(api, (&target.repository, target.number))
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?;
    let named = |who: &str| approvers.iter().any(|by| by.eq_ignore_ascii_case(who));
    if named(login) {
        return Err(
            "you approved this merge request already in your own name, so herald's bot adds no approval for you"
                .to_owned(),
        );
    }
    if named(bot) {
        return Err(format!(
            "herald's bot {bot} approved this merge request already, for an earlier press"
        ));
    }
    Ok(())
}

/// Whether the account `member.1` holds `least` or above on the
/// repository `member.0`, read through `api` by `approver`.
///
/// # Errors
///
/// Why the role could not be read.
async fn holding(
    approver: &dyn BotApprover,
    api: &dyn DynHttp,
    member: (&str, u64),
    least: Permission,
) -> Result<bool, String> {
    let held = approver
        .role(api, member)
        .await
        .map_err(herald_kinds::Unpolled::into_reason)?;
    Ok(held.role().is_some_and(|role| role >= least))
}
