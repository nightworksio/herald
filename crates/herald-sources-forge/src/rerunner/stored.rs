//! The one approval a person gives a GitLab merge request with their own
//! stored Approve token, the usernames GitLab then names as having
//! approved, and what GitLab says of the token where the source reads its
//! end (ADR-0110).

use herald_kinds::{
    Approval, HandOver, Lifetime, OpenPull, SignsIn as _, TokenApprover, TokenApproving, Unpolled,
};
use herald_ports::{Boxed, DynHttp, Method, Secret};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::Deserialize;

use super::{ForgeRerunner, GitlabAuthor, succeeded};
use crate::forge::Token;

/// What approves a GitLab merge request with a person's stored token,
/// reading the merge request as its source does.
#[derive(Debug)]
pub struct StoredApprover {
    /// What reads the merge request, with the source's read credential.
    pub reads: ForgeRerunner,
    /// How the source approves with stored tokens.
    pub approving: TokenApproving,
}

#[derive(Deserialize)]
struct Approved {
    #[serde(default)]
    approved_by: Vec<ApprovedBy>,
}

#[derive(Deserialize)]
struct ApprovedBy {
    user: GitlabAuthor,
}

#[derive(Deserialize)]
struct TokenUser {
    id: u64,
    username: String,
}

#[derive(Deserialize)]
struct TokenSelf {
    active: bool,
    expires_at: Option<Date>,
    #[serde(default)]
    user_id: Option<u64>,
}

impl TokenApprover for StoredApprover {
    fn approving(&self) -> &TokenApproving {
        &self.approving
    }

    fn head<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Option<OpenPull>, Unpolled>> {
        self.reads.head(api, pull)
    }

    fn approved_by<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret,
        approval: Approval<'a>,
    ) -> Boxed<'a, Result<Vec<String>, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let base = reads.base(approval.repository)?;
            let url = format!("{base}/merge_requests/{}/approve", approval.number);
            let body = serde_json::json!({ "sha": approval.head });
            let request = crate::forge::authorized(
                reads.forge,
                crate::graphql::sent(Method::Post, &url, &body, reads.parse),
                Some(&Token::Named(token.clone())),
            );
            let approved: Approved =
                succeeded((reads.forge, api), request, ("the approval", reads.parse)).await?;
            Ok(approved
                .approved_by
                .into_iter()
                .map(|by| by.user.username)
                .collect())
        })
    }

    fn lifetime<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret,
    ) -> Boxed<'a, Result<Lifetime, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!("{}/personal_access_tokens/self", reads.api);
            let request = reads.request(Method::Get, url, Some(&Token::Named(token.clone())));
            let told: TokenSelf = succeeded(
                (reads.forge, api),
                request,
                ("the token's own record", reads.parse),
            )
            .await?;
            Ok(Lifetime {
                active: told.active,
                expires: told.expires_at.and_then(ended),
                owner: told.user_id,
            })
        })
    }

    fn user<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret,
    ) -> Boxed<'a, Result<(u64, String), Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!("{}/user", reads.api);
            let request = reads.request(Method::Get, url, Some(&Token::Named(token.clone())));
            let user: TokenUser = succeeded(
                (reads.forge, api),
                request,
                ("the token's user", reads.parse),
            )
            .await?;
            Ok((user.id, user.username))
        })
    }

    fn username<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        id: u64,
    ) -> Boxed<'a, Result<String, Unpolled>> {
        Box::pin(async move {
            let reads = &self.reads;
            let url = format!("{}/users/{id}", reads.api);
            let request = reads.request(Method::Get, url, reads.read.as_ref());
            let user: GitlabAuthor = succeeded(
                (reads.forge, api),
                request,
                ("the token's owner", reads.parse),
            )
            .await?;
            Ok(user.username)
        })
    }

    fn host(&self) -> String {
        herald_core::Address::parse(&self.reads.api)
            .map(|address| address.host().to_owned())
            .unwrap_or_default()
    }

    fn noted(&self) -> String {
        let handed = match self.approving.hand_over {
            HandOver::Page => {
                "on a one-time page of herald's server, from a link only their Review press shows them"
            }
            HandOver::Operator => {
                "through the operator, who runs herald approve-token store and gives it on standard input"
            }
        };
        let whose = if self.approving.whose {
            "It must also hold \"User: Read\": herald reads whose it is when it is stored and before each approval, and refuses one that is not the person's."
        } else {
            "herald reads no token's user before the call, and deletes one whose approval GitLab names someone else for."
        };
        let ends = if self.approving.expiry {
            format!(
                "It must also hold \"Personal Access Token: Read\": herald reads its end when it is stored and here, refuses one that has ended, and says so {} before.",
                jiff::fmt::friendly::SpanPrinter::new().duration_to_string(&self.approving.warn)
            )
        } else {
            "herald reads no token's end; GitLab refuses one that has ended.".to_owned()
        };
        format!(
            "each person hands herald their own fine-grained personal access token holding \"Merge Request: Approve\" on the projects they choose, {handed}; it is kept sealed under the secret {}, used only for a Review press the operator maps to them and confirmed, and deleted by herald approve-token delete or revoked at GitLab. {whose} {ends}",
            self.approving.key.secret
        )
    }
}

/// When a token expiring on `date` stops working: the start of that day,
/// UTC, the earliest GitLab's day could mean.
fn ended(date: Date) -> Option<Timestamp> {
    date.to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}
