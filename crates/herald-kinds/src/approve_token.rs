//! What approves a pull request as the person with their own stored Approve
//! token, and how that token is handed over (ADR-0110).

use std::fmt;

use herald_core::SecretRef;
use herald_ports::Boxed;
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;

use crate::{Approval, OpenPull, Unpolled};

/// How long before a stored token's end the press and doctor say it ends
/// soon, where the source does not say (ADR-0110 decision 1).
pub const WARN: SignedDuration = SignedDuration::from_hours(14 * 24);

/// How a person hands herald their Approve token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandOver {
    /// On a one-time page of herald's server, from a link only their press
    /// reveals.
    #[default]
    Page,
    /// Through the operator, who stores it from standard input.
    Operator,
}

/// How a source approves as the person with their stored token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenApproving {
    /// The secret every stored token of the source is sealed under.
    pub key: SecretRef,
    /// How a person hands their token over.
    pub hand_over: HandOver,
    /// Whether herald reads a stored token's end, which asks the token to
    /// read itself.
    pub expiry: bool,
    /// Whether herald reads whose a token is, by asking it for its own
    /// user, before storing it and before each approval.
    pub whose: bool,
    /// How long before that end herald says it ends soon.
    pub warn: SignedDuration,
}

/// What GitLab says of a stored token, where the source reads its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lifetime {
    /// Whether it still works.
    pub active: bool,
    /// When it ends, where it does.
    pub expires: Option<Timestamp>,
    /// The id of the GitLab user it is of, where GitLab names one.
    pub owner: Option<u64>,
}

/// What approves a pull request with a person's stored token: the pull
/// request read with the source's read credential, the one call made with
/// the token, and, where the source reads it, the token's end.
pub trait TokenApprover: fmt::Debug + Send + Sync {
    /// How the source approves with stored tokens.
    fn approving(&self) -> &TokenApproving;

    /// The open pull request `number` of `repository`, read with the
    /// source's read credential; none where it is no longer open.
    fn head<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Option<OpenPull>, Unpolled>>;

    /// `approval` given through `api`, which reaches the source's API
    /// alone, with `token`: the usernames the answer names as having
    /// approved.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused the approval.
    fn approved_by<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret<String>,
        approval: Approval<'a>,
    ) -> Boxed<'a, Result<Vec<String>, Unpolled>>;

    /// What the forge says of `token`, asked through `api` with it.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn lifetime<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret<String>,
    ) -> Boxed<'a, Result<Lifetime, Unpolled>>;

    /// The id and username of the user `token` is of, read through `api`
    /// with it.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn user<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a Secret<String>,
    ) -> Boxed<'a, Result<(u64, String), Unpolled>>;

    /// The username of the GitLab user `id`, read through `api` with the
    /// source's read credential.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn username<'a>(&'a self, api: &'a dyn DynHttp, id: u64)
    -> Boxed<'a, Result<String, Unpolled>>;

    /// The host its source's API is on, as `[people]` names a forge.
    fn host(&self) -> String;

    /// What doctor says of how a person approves with a stored token.
    fn noted(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_token_ending_within_fourteen_days_is_said_to_end_soon_where_the_source_does_not_say()
     {
        assert_eq!(WARN.as_secs(), 14 * 86_400);
    }
}
