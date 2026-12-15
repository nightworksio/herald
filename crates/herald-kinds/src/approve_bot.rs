//! What approves a pull request as herald, with the source's own bot
//! token, for a press by a person whose verified identity and role allow it
//! (ADR-0111).

use std::fmt;

use herald_core::{Permission, SecretRef};
use herald_ports::Boxed;
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;

use crate::{Approval, Holds, OpenPull, Unpolled};

/// How a source approves as herald.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotApproving {
    /// The bot's token; none where the source gives none, so Review is
    /// refused.
    pub token: Option<SecretRef>,
    /// The least role the presser must hold on the project.
    pub least: Permission,
    /// Whether a press is refused where a commit of the pull request names
    /// the presser's forge name as its author or committer.
    pub committers: bool,
}

/// The most commits of a pull request herald reads to tell whether the
/// presser added one; a pull request with more is refused.
pub const MOST_COMMITS: usize = 100;

/// What approves a pull request as herald: the pull request, who approved
/// it, the presser's role and the bot's role read with the source's read
/// credential, the bot's own user read and the one call made with the
/// bot's token.
pub trait BotApprover: fmt::Debug + Send + Sync {
    /// How the source approves as herald.
    fn approving(&self) -> &BotApproving;

    /// The open pull request `number` of `repository`, read with the
    /// source's read credential; none where it is no longer open.
    fn head<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Option<OpenPull>, Unpolled>>;

    /// The usernames of everyone who has approved the open pull request
    /// `number` of `repository`, read with the source's read credential.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn approvers<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Vec<String>, Unpolled>>;

    /// The id and name of the account whose username is `login`, read
    /// through `api` with the source's read credential; none where the forge
    /// names none.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn account<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        login: &'a str,
    ) -> Boxed<'a, Result<Option<(u64, String)>, Unpolled>>;

    /// The names of the author and committer of each commit of the pull request `number` of `repository`, read through
    /// `api` with the source's read credential; none where it holds
    /// [`MOST_COMMITS`] or more.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn committed<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        pull: (&'a str, u64),
    ) -> Boxed<'a, Result<Option<Vec<String>>, Unpolled>>;

    /// The role the account `member.1` holds on the repository `member.0`,
    /// directly or through a group, read through `api` with the source's
    /// read credential.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or refused.
    fn role<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        member: (&'a str, u64),
    ) -> Boxed<'a, Result<Holds, Unpolled>>;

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

    /// `approval` given through `api` with `token`: the usernames the
    /// answer names as having approved.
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

    /// What doctor says of how the source approves as herald.
    fn noted(&self) -> String;
}
