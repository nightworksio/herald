//! The one approval herald gives a GitLab merge request with the source's
//! bot token, for a press by a person whose role on the project, read with
//! the source's read credential, allows it, and what doctor says of it
//! (ADR-0111).

use herald_core::status;
use herald_kinds::{
    Approval, BotApprover, BotApproving, Holds, MOST_COMMITS, OpenPull, SignsIn as _, Unpolled,
};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, Method};
use lunarlight_secret::Secret;

use super::stored::Approved;
use super::{Access, ForgeRerunner};
use crate::forge::whole;
use crate::roles::gitlab_role;

/// What approves a GitLab merge request as herald, reading the merge
/// request and every role with the source's read credential.
#[derive(Debug)]
pub struct HeraldApprover {
    /// What reads, with the source's read credential.
    pub reads: ForgeRerunner,
    /// How the source approves as herald.
    pub approving: BotApproving,
}

/// An account, as GitLab lists users.
#[derive(serde::Deserialize)]
struct Account {
    id: u64,
    username: String,
    #[serde(default)]
    name: String,
}

/// A commit, as GitLab lists a merge request's commits.
#[derive(serde::Deserialize)]
struct Commit {
    #[serde(default)]
    author_name: String,
    #[serde(default)]
    committer_name: String,
}

impl BotApprover for HeraldApprover {
    fn approving(&self) -> &BotApproving {
        &self.approving
    }

    fn head<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Option<OpenPull>, Unpolled>> {
        self.reads.head(api, pull)
    }

    fn approvers<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        (repository, number): (&'a str, u64),
    ) -> Boxed<'a, Result<Vec<String>, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!(
                "{}/merge_requests/{number}/approvals",
                reads.base(repository)?
            );
            let approved: Approved = reads.read(api, url, "who approved").await?;
            Ok(approved.usernames())
        })
    }

    fn account<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        login: &'a str,
    ) -> Boxed<'a, Result<Option<(u64, String)>, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!("{}/users?username={}", reads.api, whole(login, "login")?);
            let accounts: Vec<Account> = reads.read(api, url, "an account").await?;
            Ok(accounts
                .into_iter()
                .find(|account| account.username.eq_ignore_ascii_case(login))
                .map(|account| (account.id, account.name)))
        })
    }

    fn committed<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        (repository, number): (&'a str, u64),
    ) -> Boxed<'a, Result<Option<Vec<String>>, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!(
                "{}/merge_requests/{number}/commits?per_page={MOST_COMMITS}",
                reads.base(repository)?
            );
            let commits: Vec<Commit> = reads.read(api, url, "a merge request's commits").await?;
            if commits.len() >= MOST_COMMITS {
                return Ok(None);
            }
            Ok(Some(
                commits
                    .into_iter()
                    .flat_map(|commit| [commit.author_name, commit.committer_name])
                    .collect(),
            ))
        })
    }

    fn role<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        (repository, id): (&'a str, u64),
    ) -> Boxed<'a, Result<Holds, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!("{}/members/all/{id}", reads.base(repository)?);
            let request = reads.request(Method::Get, url, reads.read.as_ref());
            let answer = Erased(api)
                .send(request)
                .await
                .map_err(Unpolled::unreachable)?;
            if answer.status == status::NOT_FOUND {
                return Ok(Holds::Nothing);
            }
            let what = "a person's role";
            crate::limited::checked(reads.forge, what, &answer)?;
            let access: Access =
                herald_wire::read(what, reads.parse, &answer.body).map_err(Unpolled::unreadable)?;
            Ok(gitlab_role(access.access_level).map_or(Holds::Nothing, Holds::Role))
        })
    }

    fn user<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret<String>,
    ) -> Boxed<'a, Result<(u64, String), Unpolled>> {
        Box::pin(self.reads.user_of(api, token))
    }

    fn approved_by<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret<String>,
        approval: Approval<'a>,
    ) -> Boxed<'a, Result<Vec<String>, Unpolled>> {
        Box::pin(self.reads.approved_with(api, token, approval))
    }

    fn noted(&self) -> String {
        let least = self.approving.least.name();
        let Some(token) = &self.approving.token else {
            return format!(
                "Approve acts as herald, GitLab's default, but the source gives no approve_bot, so every Review press is refused. Give approve_bot = {{ token = {{ secret = \"...\" }} }}, a project or group access token or a bot user's token with the api scope, of an account holding the Developer role or above on the project; or set approve = \"page\" to open the merge request's page, or approve = \"as-person\" to approve in the presser's own name. Pressers must hold {least} or above."
            );
        };
        let committers = if self.approving.committers {
            "It refuses a person whose GitLab name a commit of the merge request names; commits name people by name and email, not by account, so a commit under another name is not caught."
        } else {
            "It approves for a person who added commits to the merge request (committers = false)."
        };
        format!(
            "herald approves as the bot whose token is the secret {}, for a Review press the operator maps to a person holding {least} or above on the project, confirmed first; it reads the person's role, the bot's role and who approved with the source's read credential right before the call, and refuses where the bot holds less than the Developer role, where the person approved already in their own name, or where the bot approved already. The token holds the api scope, which reaches everything the bot may do through GitLab's API. Whether GitLab counts the bot's approval towards a project's approval rules is not known until tried: check it on one merge request, and decide whether the bot should count. Where it counts, each press adds one approval for its person, and herald's activity record names that person; a person who approves in their own name after the bot approved for them adds a second, which herald cannot stop. {committers} herald does not read whether the person is an eligible approver under the project's approval rules.",
            token.secret
        )
    }
}
