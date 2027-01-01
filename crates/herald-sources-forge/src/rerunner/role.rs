//! The role a person signed in at GitHub or GitLab holds on a repository,
//! read with their own token (ADR-0068, ADR-0099 decision 6).

use herald_core::Permission;
use herald_kinds::{Granted, Unpolled};
use herald_ports::OperatorToken;
use lunarlight_forge::{AccessLevel, run};
use lunarlight_http::DynHttp;

use super::ForgeRerunner;
use crate::asked::polled;
use crate::forge::Token;
use crate::roles::role_of;

/// What the role is read as where it cannot be.
pub(super) const WHAT: &str = "the operator's role on the repository";

impl ForgeRerunner {
    /// What the holder of `token` may do on `repository`, asked through
    /// `api` with it: none where the forge has no such repository, or shows
    /// them none.
    pub(super) async fn held_on(
        &self,
        api: &dyn DynHttp,
        token: &OperatorToken,
        repository: &str,
    ) -> Result<Option<AccessLevel>, Unpolled> {
        let token = Token::Named(token.sent());
        let asked = polled(WHAT, self.repository(repository, Some(&token)))?.own_access();
        polled(WHAT, run(asked, api).await)
    }
}

/// Whether `level` is the role `least` or above.
pub(super) fn granted(level: AccessLevel, least: Permission) -> Granted {
    if role_of(level).is_some_and(|role| role >= least) {
        Granted::Enough
    } else {
        Granted::Short(level.name().to_owned())
    }
}
