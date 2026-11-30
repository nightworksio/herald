//! How Approve on the post of a pull request acts: by the pull request's
//! review page, or as the person who presses it, signed in through a GitHub
//! App of its own (ADR-0098 decision 7) or a GitLab application of its own
//! with the `api` scope (ADR-0109).

use herald_core::{Permission, web_url};
use herald_kinds::SignIn as Signing;

use super::SourceOptions;
use super::write::{client_id, web_of};
use crate::Forge;
use crate::forge::api_of;

/// The one scope a GitLab sign-in approving as the person asks for and
/// holds (ADR-0109).
pub const GITLAB_APPROVE_SCOPE: &str = "api";

/// Why `approve = "as-person"` is refused on Forgejo.
pub const UNAPPROVING: &str = "approve = \"as-person\" is a GitHub or GitLab source's: on Forgejo Approve is the review page; drop it";

/// Why `approve = "as-person"` is refused on GitHub with no App to sign in
/// through.
pub const APPROVE_UNSIGNED: &str = "approve = \"as-person\" signs the person in through a GitHub App of its own; give approve_sign_in = { client_id = \"...\" }, an App holding pull_requests: write and metadata: read alone, with user token expiry turned on";

/// Why `approve = "as-person"` is refused on GitLab with no application to
/// sign in through.
pub const APPROVE_UNSIGNED_GITLAB: &str = "approve = \"as-person\" signs the person in through a GitLab application of its own with the api scope, which reaches everything they may do through GitLab's API until herald revokes the token right after the approval; give approve_sign_in = { client_id = \"...\" }, an application with the device flow turned on and the api scope alone";

/// Why `approve_sign_in` is refused where Approve opens the review page.
pub const APPROVE_SIGN_IN_UNREAD: &str =
    "approve_sign_in is read only where approve = \"as-person\"; set that, or drop approve_sign_in";

/// Why `approve_sign_in` is refused where it names the read-only sign-in's
/// App.
pub const APPROVE_SIGN_IN_READS: &str = "approve_sign_in.client_id is sign_in's, an application that only reads; give the App or application that approves a client id of its own";

/// How Approve on the post of a pull request acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Approving {
    /// Approve opens the pull request's review page; herald writes nothing.
    #[default]
    Page,
    /// Approve approves the pull request as the person who presses it,
    /// signed in at the forge through `approve_sign_in`'s App or
    /// application, with their own token, for one call.
    AsPerson,
}

/// The GitHub App or GitLab application a person signs in through to
/// approve as themselves.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveSignIn {
    /// The client id of a GitHub App with the device flow and user token
    /// expiry turned on, holding `pull_requests: write` and
    /// `metadata: read` and no other permission, installed on the
    /// repository's account; or of a GitLab application with the device
    /// flow turned on and the `api` scope alone. Never the one `sign_in`
    /// or a `write` names.
    pub client_id: String,
    /// The web root the device flow is asked at; where absent, the API's:
    /// `https://github.com` for `https://api.github.com`, a GHE.com
    /// tenant's `https://acme.ghe.com` for `https://api.acme.ghe.com`, and
    /// a GitHub Enterprise Server's or a self-managed GitLab's host for an
    /// API ending in `/api/v3` or `/api/v4`.
    pub web: Option<String>,
    /// The least the person must be allowed on the repository: "write"
    /// (GitHub's write role, GitLab's Developer role, or above), "maintain"
    /// or "admin"; "write" where absent.
    pub least: Option<Permission>,
}

impl SourceOptions {
    /// Whether how Approve acts is sound on `forge`: as the person only on
    /// GitHub and GitLab and through an App or application of its own,
    /// whose client id and web root can be asked.
    pub(super) fn approve_check(&self, forge: Forge) -> Result<(), String> {
        let as_person = self.approve == Some(Approving::AsPerson);
        let Some(sign_in) = &self.approve_sign_in else {
            return match (as_person, forge) {
                (false, _) => Ok(()),
                (true, Forge::GitHub) => Err(APPROVE_UNSIGNED.to_owned()),
                (true, Forge::GitLab) => Err(APPROVE_UNSIGNED_GITLAB.to_owned()),
                (true, Forge::Forgejo) => Err(UNAPPROVING.to_owned()),
            };
        };
        if !as_person {
            return Err(APPROVE_SIGN_IN_UNREAD.to_owned());
        }
        if forge == Forge::Forgejo {
            return Err(UNAPPROVING.to_owned());
        }
        if !client_id(&sign_in.client_id) {
            return Err(format!(
                "approve_sign_in.client_id \"{}\" is not a client id; give it as the App's or application's settings page shows it",
                sign_in.client_id
            ));
        }
        if self
            .sign_in
            .as_ref()
            .is_some_and(|reads| reads.client_id == sign_in.client_id)
        {
            return Err(APPROVE_SIGN_IN_READS.to_owned());
        }
        match &sign_in.web {
            Some(web) if !web_url(web) => Err(format!(
                "approve_sign_in.web \"{web}\" is not a web address; give the forge's web root, such as https://github.com or https://gitlab.com"
            )),
            _ => Ok(()),
        }
    }

    /// How a person signs in at the source on `forge` to approve as
    /// themselves: on GitLab asking for [`GITLAB_APPROVE_SCOPE`]; none where
    /// Approve opens the review page.
    #[must_use]
    pub fn approving(&self, forge: Forge) -> Option<Signing> {
        if forge == Forge::Forgejo || self.approve != Some(Approving::AsPerson) {
            return None;
        }
        let sign_in = self.approve_sign_in.as_ref()?;
        Some(Signing {
            web: sign_in.web.as_ref().map_or_else(
                || web_of(forge, &api_of(forge, self)),
                |web| web.trim_end_matches('/').to_owned(),
            ),
            client_id: sign_in.client_id.clone(),
            scopes: match forge {
                Forge::GitLab => vec![GITLAB_APPROVE_SCOPE.to_owned()],
                Forge::GitHub | Forge::Forgejo => Vec::new(),
            },
            least: sign_in.least.unwrap_or_default(),
        })
    }
}
