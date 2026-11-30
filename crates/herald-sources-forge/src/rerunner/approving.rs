//! The one approval a person signed in through a GitHub App or a GitLab
//! application of its own gives a pull request with their own token, and
//! what doctor says of it (ADR-0098 decision 7, ADR-0109).

use herald_kinds::{Approval, Approver, SignIn, Unpolled};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, Method, OperatorToken};

use super::ForgeRerunner;
use crate::Forge;
use crate::forge::{Token, authorized};
use crate::options::GITLAB_APPROVE_SCOPE;

impl Approver for ForgeRerunner {
    fn approved<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a OperatorToken,
        approval: Approval<'a>,
    ) -> Boxed<'a, Result<(), Unpolled>> {
        Box::pin(async move {
            let base = self.base(approval.repository)?;
            let (url, body) = match self.forge {
                Forge::GitLab => (
                    format!("{base}/merge_requests/{}/approve", approval.number),
                    serde_json::json!({ "sha": approval.head }),
                ),
                Forge::GitHub | Forge::Forgejo => (
                    format!("{base}/pulls/{}/reviews", approval.number),
                    serde_json::json!({ "event": "APPROVE", "commit_id": approval.head }),
                ),
            };
            let request = authorized(
                self.forge,
                crate::graphql::sent(Method::Post, &url, &body, self.parse),
                Some(&Token::Named(token.sent())),
            );
            let answer = Erased(api)
                .send(request)
                .await
                .map_err(Unpolled::unreachable)?;
            crate::limited::checked(self.forge, "the approval", &answer)
        })
    }

    fn noted(&self) -> String {
        self.signing
            .as_ref()
            .map(|signing| self.signed_note(signing))
            .unwrap_or_default()
    }
}

impl ForgeRerunner {
    /// Whether `held`, the scopes GitLab names for a person's token approving
    /// as them, is [`GITLAB_APPROVE_SCOPE`] alone.
    ///
    /// # Errors
    ///
    /// Where it is not.
    pub(super) fn approving_scopes(held: &[String]) -> Result<(), Unpolled> {
        if held.iter().map(String::as_str).eq([GITLAB_APPROVE_SCOPE]) {
            return Ok(());
        }
        let named = if held.is_empty() {
            "none".to_owned()
        } else {
            held.join(", ")
        };
        Err(Unpolled::Unreadable(format!(
            "GitLab names the scopes {named} for the token, not {GITLAB_APPROVE_SCOPE} alone, so herald approves nothing with it; give approve_sign_in the client id of a GitLab application with the {GITLAB_APPROVE_SCOPE} scope alone"
        )))
    }

    /// What doctor says of how a person approves through `signing`.
    fn signed_note(&self, signing: &SignIn) -> String {
        let (web, client_id, least) = (&signing.web, &signing.client_id, signing.least.name());
        match self.forge {
            Forge::GitLab => format!(
                "they sign in at {web} through the GitLab application {client_id}, which must have the device flow turned on and the {GITLAB_APPROVE_SCOPE} scope alone, and must hold {least} or above on the project, GitLab's Developer role being write. The {GITLAB_APPROVE_SCOPE} scope reaches everything they may do through GitLab's API, not only approving. Their token is held for that one call, never kept, and revoked at GitLab right after it; where the revocation fails it lasts until GitLab expires it or they revoke it."
            ),
            Forge::GitHub | Forge::Forgejo => format!(
                "they sign in at {web} through the GitHub App {client_id}, which must hold pull_requests: write and metadata: read alone and have user token expiry turned on, and must hold {least} or above on the repository. Their token is held for that one call and never kept; herald holds no App secret to revoke it with, so it lasts until GitHub expires it, eight hours after the sign-in as GitHub documents, or they revoke it."
            ),
        }
    }
}
