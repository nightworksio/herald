//! How Approve on the post of a pull request acts: by the pull request's
//! review page, or as the person who presses it, signed in through a GitHub
//! App of its own (ADR-0098 decision 7) or a GitLab application of its own
//! with the `api` scope (ADR-0109), or with their own stored GitLab Approve
//! token (ADR-0110), or as herald with the source's bot token for a press
//! by a person whose identity and role allow it (ADR-0111).

use herald_core::{Duration, Permission, SecretRef, web_url};
use herald_kinds::{BotApproving, HandOver, SignIn as Signing, TokenApproving, WARN};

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

/// Why `approve_token` is refused on GitHub and Forgejo.
pub const APPROVE_TOKEN_GITLAB: &str = "approve_token is a GitLab source's; on GitHub give approve_sign_in, and on Forgejo Approve is the review page";

/// Why `approve_token` is refused where Approve opens the review page.
pub const APPROVE_TOKEN_UNREAD: &str =
    "approve_token is read only where approve = \"as-person\"; set that, or drop approve_token";

/// Why a source naming both ways of approving as the person is refused.
pub const APPROVE_BOTH: &str =
    "a source approves as the person one way: give approve_sign_in or approve_token, not both";

/// Why `approve_token.warn` is refused where herald reads no token's end.
pub const WARN_UNREAD: &str =
    "approve_token.warn is read only where approve_token.expiry = true; set that, or drop warn";

/// Why `approve_token.warn` is refused where it is no length.
pub const WARN_NONE: &str = "approve_token.warn is no length; give one such as \"14d\"";

/// Why `approve = "as-herald"` is refused on GitHub and Forgejo.
pub const AS_HERALD_GITLAB: &str = "approve = \"as-herald\" is a GitLab source's; on GitHub give \"as-person\" or \"page\", and on Forgejo Approve is the review page";

/// Why `approve_bot` is refused on GitHub and Forgejo.
pub const APPROVE_BOT_GITLAB: &str =
    "approve_bot is a GitLab source's; on GitHub and Forgejo drop it";

/// Why `approve_bot` is refused where Approve does not act as herald.
pub const APPROVE_BOT_UNREAD: &str = "approve_bot is read only where Approve acts as herald, approve = \"as-herald\", a GitLab source's default; drop approve, or drop approve_bot";

/// Why `approve_bot` is refused where its token is one the source reads or
/// re-runs with.
pub const APPROVE_BOT_SHARED: &str = "approve_bot.token names the secret the source reads with or re-runs with; give the bot a token of its own";

/// Why `approve_sign_in` is refused where Approve opens the review page.
pub const APPROVE_SIGN_IN_UNREAD: &str =
    "approve_sign_in is read only where approve = \"as-person\"; set that, or drop approve_sign_in";

/// Why `approve_sign_in` is refused where it names the read-only sign-in's
/// App.
pub const APPROVE_SIGN_IN_READS: &str = "approve_sign_in.client_id is sign_in's, an application that only reads; give the App or application that approves a client id of its own";

/// How Approve on the post of a pull request acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Approving {
    /// Approve opens the pull request's review page; herald writes nothing.
    Page,
    /// Approve approves the pull request as the person who presses it,
    /// signed in at the forge through `approve_sign_in`'s App or
    /// application, with their own token, for one call.
    AsPerson,
    /// On GitLab, Approve approves the merge request as herald, with
    /// `approve_bot`'s token, for a press by a person whose verified chat
    /// identity and role on the project allow it.
    AsHerald,
}

/// The bot GitLab account herald approves as (ADR-0111).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveBot {
    /// The bot's token: a project or group access token, or a bot user's
    /// personal access token, with the `api` scope, of an account holding
    /// the Developer role or above on the project, the least herald
    /// approves with as its bot, where GitLab lets the Planner role and
    /// above approve, Planner and Reporter only where the project allows
    /// it. Never the source's `token` or `write`.
    pub token: SecretRef,
    /// The least the presser must be allowed on the project: "write"
    /// (GitLab's Developer role), "maintain" (Maintainer) or "admin";
    /// "maintain" where absent.
    pub least: Option<Permission>,
    /// Whether a press is refused where a commit of the merge request names
    /// the presser's GitLab name as its author or committer; true where
    /// absent. Commits name people by name and email alone, not by
    /// account, so a commit under another name is not caught.
    pub committers: Option<bool>,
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

/// How a person hands herald their Approve token (ADR-0110).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HandingOver {
    /// On a one-time page of herald's server, from a link only their
    /// Review press reveals, lasting no longer than its offer; needs
    /// `[server] url`.
    #[default]
    Page,
    /// Through the operator, who runs `herald approve-token store`, which
    /// reads it from standard input.
    Operator,
}

/// How each person's own GitLab Approve token is kept and handed over
/// (ADR-0110).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveToken {
    /// The secret every stored token of the source is sealed under, bound
    /// to the source and the person; never kept in the store.
    pub key: SecretRef,
    /// How a person hands their token over: "page" or "operator"; "page"
    /// where absent.
    pub hand_over: Option<HandingOver>,
    /// Whether herald reads a token's end and whether it still works from
    /// GitLab when it is stored and at doctor, and refuses one that has
    /// ended; the token must then also hold "Personal Access Token: Read".
    /// false where absent.
    pub expiry: Option<bool>,
    /// Whether herald reads whose a token is from GitLab before storing it
    /// and before each approval, and refuses one that is not the person's
    /// `[people]` login on the source's host; the token must then also
    /// hold "User: Read". Where false, a token holding Approve alone is
    /// taken and checked only by whom GitLab names as having approved
    /// after the call. true where absent.
    pub whose: Option<bool>,
    /// How long before a token's end the press and doctor say it ends
    /// soon, where `expiry = true`; "14d" where absent.
    pub warn: Option<Duration>,
}

impl SourceOptions {
    /// Whether how Approve acts is sound on `forge`: as the person only on
    /// GitHub and GitLab and through an App or application of its own,
    /// whose client id and web root can be asked; as herald only on GitLab,
    /// with a bot token that is neither the source's `token` nor its
    /// `write` token.
    pub(super) fn approve_check(&self, forge: Forge) -> Result<(), String> {
        if forge != Forge::GitLab {
            if self.approve == Some(Approving::AsHerald) {
                return Err(AS_HERALD_GITLAB.to_owned());
            }
            if self.approve_bot.is_some() {
                return Err(APPROVE_BOT_GITLAB.to_owned());
            }
        }
        if self.approve_bot.is_some() && self.approves(forge) != Approving::AsHerald {
            return Err(APPROVE_BOT_UNREAD.to_owned());
        }
        if let Some(bot) = &self.approve_bot {
            let held = [
                self.token.as_ref(),
                self.write.as_ref().and_then(|write| write.token.as_ref()),
            ];
            if held.into_iter().flatten().any(|held| *held == bot.token) {
                return Err(APPROVE_BOT_SHARED.to_owned());
            }
        }
        let as_person = self.approve == Some(Approving::AsPerson);
        if let Some(token) = &self.approve_token {
            return Self::approve_token_check(
                token,
                forge,
                as_person,
                self.approve_sign_in.as_ref(),
            );
        }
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
                "approve_sign_in.web {} is not a web address; give the forge's web root, such as https://github.com or https://gitlab.com",
                herald_core::quoted_url(web)
            )),
            _ => Ok(()),
        }
    }

    /// Whether `token` is sound on `forge`: on GitLab alone, where Approve
    /// acts as the person and no `approve_sign_in` is given, its warning
    /// read only where its end is.
    fn approve_token_check(
        token: &ApproveToken,
        forge: Forge,
        as_person: bool,
        sign_in: Option<&ApproveSignIn>,
    ) -> Result<(), String> {
        if forge != Forge::GitLab {
            return Err(APPROVE_TOKEN_GITLAB.to_owned());
        }
        if !as_person {
            return Err(APPROVE_TOKEN_UNREAD.to_owned());
        }
        if sign_in.is_some() {
            return Err(APPROVE_BOTH.to_owned());
        }
        match token.warn {
            Some(_) if token.expiry != Some(true) => Err(WARN_UNREAD.to_owned()),
            Some(Duration(warn)) if !warn.is_positive() => Err(WARN_NONE.to_owned()),
            _ => Ok(()),
        }
    }

    /// How the source approves as the person with their own stored token
    /// on `forge`: on GitLab alone, where `approve_token` is given and
    /// Approve acts as the person.
    #[must_use]
    pub fn token_approving(&self, forge: Forge) -> Option<TokenApproving> {
        if forge != Forge::GitLab || self.approve != Some(Approving::AsPerson) {
            return None;
        }
        let token = self.approve_token.as_ref()?;
        Some(TokenApproving {
            key: token.key.clone(),
            hand_over: match token.hand_over.unwrap_or_default() {
                HandingOver::Page => HandOver::Page,
                HandingOver::Operator => HandOver::Operator,
            },
            expiry: token.expiry.unwrap_or_default(),
            whose: token.whose.unwrap_or(true),
            warn: token.warn.map_or(WARN, |Duration(warn)| warn),
        })
    }

    /// How Approve acts on `forge`: as `approve` says, and where it says
    /// nothing as herald on GitLab and by the review page elsewhere.
    #[must_use]
    pub fn approves(&self, forge: Forge) -> Approving {
        self.approve.unwrap_or(match forge {
            Forge::GitLab => Approving::AsHerald,
            Forge::GitHub | Forge::Forgejo => Approving::Page,
        })
    }

    /// How the source approves as herald on `forge`: on GitLab alone, where
    /// Approve acts as herald, with `approve_bot`'s token where it is given.
    #[must_use]
    pub fn bot_approving(&self, forge: Forge) -> Option<BotApproving> {
        if forge != Forge::GitLab || self.approves(forge) != Approving::AsHerald {
            return None;
        }
        let bot = self.approve_bot.as_ref();
        Some(BotApproving {
            token: bot.map(|bot| bot.token.clone()),
            least: bot
                .and_then(|bot| bot.least)
                .unwrap_or(Permission::Maintain),
            committers: bot.and_then(|bot| bot.committers).unwrap_or(true),
        })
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
