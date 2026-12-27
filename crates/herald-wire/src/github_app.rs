//! A GitHub App's installation tokens: the JWT the App asserts itself with,
//! its installation and its App looked up, and a token minted for it
//! (ADR-0041), narrowed for a re-run (ADR-0068).

use std::fmt;

use herald_core::itself::USER_AGENT;
use herald_core::{Address, Installation};
use herald_ports::{Answered as _, Answering as _};
use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, Key, Signer};
use lunarlight_forge::{Api, App, Error, Flow, Forge, Installed, Limits, Narrowing, Token, run};
use lunarlight_http::{DynHttp, Method};
use lunarlight_secret::Secret;
use serde::Deserialize;

use crate::{PARSE_LIMIT, SourceError, answered, github};

/// What an installation's lookup is read as.
const INSTALLATION: &str = "the App's installation";
/// What a minted token is read as.
const MINTED: &str = "the App's installation token";
/// What the revocation of a minted token is read as.
const REVOKED: &str = "the revocation of the App's installation token";
/// Why an App's JWT is not signed where its key is not why.
const UNASSERTED: &str = "the App names no issuer, or the time is none a JWT holds";

/// Why no token was minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unminted {
    /// GitHub could not be reached.
    Unreachable(String),
    /// GitHub's answer minted nothing, for this reason.
    Unreadable(String),
}

/// A token GitHub minted for a narrowed mint holding more than it was asked
/// for: never used, and revoked with itself by [`Wide::revoked`] outside
/// any budget. Made only by [`narrowed`].
#[derive(Debug)]
pub struct Wide(Secret<String>, Permissions);

impl Wide {
    /// The token revoked at `api` through `http` with itself, and dropped.
    ///
    /// # Errors
    ///
    /// Where GitHub could not be asked or did not revoke it.
    pub async fn revoked(self, http: &dyn DynHttp, api: &str) -> Result<(), Unminted> {
        revoked(http, api, &self.0).await
    }
}

impl fmt::Display for Wide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let asked = self
            .1
            .iter()
            .map(|(permission, level)| format!("{permission}: {level}"))
            .collect::<Vec<_>>()
            .join(" and ");
        write!(
            f,
            "the token GitHub minted holds other than {asked} on the one repository, so herald never uses it"
        )
    }
}

impl Unminted {
    fn unreachable(error: &impl fmt::Display) -> Self {
        Self::Unreachable(error.to_string())
    }

    fn unreadable(error: &SourceError) -> Self {
        Self::Unreadable(error.to_string())
    }

    /// Lunarlight's `error` of asking for `what`, as herald words it.
    fn refused(what: &'static str, error: &Error) -> Self {
        error.unanswered_by().map_or_else(
            || Self::unreadable(&SourceError::of_forge(what, error)),
            Self::unreachable,
        )
    }
}

impl fmt::Display for Unminted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(reason) | Self::Unreadable(reason) => f.write_str(reason),
        }
    }
}

/// The permissions a narrowed token is minted with, each with its level.
pub type Permissions = &'static [(&'static str, &'static str)];

/// The permissions a narrowed token for one call is minted with, and what
/// GitHub's pages say the call needs (ADR-0100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mint {
    /// Each permission, GitHub's name with its level.
    pub permissions: Permissions,
    /// The permissions the call needs, as GitHub's pages name them.
    pub titled: &'static str,
}

/// The one permission a re-run's token is minted with.
pub const RERUN_PERMISSIONS: Mint = Mint {
    permissions: &[("actions", "write")],
    titled: "Actions: write",
};
/// The permissions a token that hands a pull request to the merge queue is
/// minted with (ADR-0087).
pub const HAND_OFF_PERMISSIONS: Mint = Mint {
    permissions: &[("contents", "write"), ("pull_requests", "write")],
    titled: "Contents: write and Pull requests: write",
};
/// What a merge queue's update of a pull request's branch asks of a write
/// App: the pull request, and the head repository's contents (ADR-0087).
pub const UPDATE_PERMISSIONS: Mint = Mint {
    permissions: HAND_OFF_PERMISSIONS.permissions,
    titled: "Pull requests: write, and for a GitHub App also Contents: write on the head repository",
};
/// What a merge queue's merge asks of a write App: its contents alone.
pub const MERGE_PERMISSIONS: Mint = Mint {
    permissions: &[("contents", "write")],
    titled: "Contents: write",
};
/// What the repo-variables store's token is minted with: the repository's
/// Actions variables written, and nothing else (ADR-0118).
pub const VARIABLES_PERMISSIONS: Mint = Mint {
    permissions: &[("actions_variables", "write")],
    titled: "Variables: write",
};
/// What an import storing a hook's URL as an Actions secret asks: the
/// hook's configuration read, and the secret written (ADR-0097).
const STORE_PERMISSIONS: Permissions = &[
    ("secrets", "write"),
    ("repository_hooks", "read"),
    METADATA_PERMISSION,
];
/// The one permission GitHub adds to every token it mints.
const METADATA_PERMISSION: (&str, &str) = ("metadata", "read");

/// The App an installation asked for by its id is of, read without its
/// account, which an enterprise's names no login of (ADR-0149).
#[derive(Deserialize)]
struct Looked {
    app_id: Option<u64>,
}

/// An installation GitHub named: its id, and its App's id where the answer
/// named it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// The installation's id.
    pub id: u64,
    /// The id of the App it is of.
    pub app: Option<u64>,
}

/// An installation token GitHub minted: the token, when it expires, and the
/// installation it is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallationToken {
    /// The token.
    pub token: Secret<String>,
    /// When it expires.
    pub expires: Timestamp,
    /// The id of the installation it is of.
    pub installation: u64,
    /// The id of the App it is of, where the installation's lookup named it.
    pub app: Option<u64>,
}

/// A mint narrowed to one call's permissions on one repository: what it is
/// asked with, the permissions, and the repository the token must name
/// alone (ADR-0068, ADR-0087).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narrowed {
    narrowing: Narrowing,
    permissions: Permissions,
    repository: String,
}

impl Narrowed {
    /// The permissions the mint asks for, each GitHub's name with its
    /// level.
    #[must_use]
    pub const fn permissions(&self) -> &'static [(&'static str, &'static str)] {
        self.permissions
    }

    /// Whether `minted` holds each permission asked, and at most `metadata:
    /// read` beside them, on this repository alone, its name as it was asked
    /// for, case and all.
    fn holds(&self, minted: &lunarlight_forge::InstallationToken) -> bool {
        minted.within(&self.narrowing)
            && matches!(minted.repositories(), Some([one]) if one.name() == self.repository)
    }

    /// A mint narrowed to `permissions` on the repository named `name`,
    /// without its owner, alone.
    fn of(permissions: Permissions, name: &str) -> Self {
        let narrowing = permissions.iter().fold(
            Narrowing::new().repository(name),
            |narrowing, (permission, level)| narrowing.permission(permission, level),
        );
        Self {
            narrowing,
            permissions,
            repository: name.to_owned(),
        }
    }
}

/// Why an App asserts nothing: what its key could not sign, or what no JWT
/// holds.
fn unasserted(error: &Error) -> String {
    error
        .crypto()
        .map_or_else(|| UNASSERTED.to_owned(), ToString::to_string)
}

/// The JWT the App issued by `issuer` asserts itself with at `now`, signed
/// by `signer` with its private key `key`, named `name`.
///
/// # Errors
///
/// Why `key` signs nothing, or the App asserts nothing.
pub async fn asserted<S: Signer + ?Sized>(
    signer: &S,
    (name, issuer, key): (&str, &str, &Secret<String>),
    now: Timestamp,
) -> Result<Secret<String>, String> {
    let key = Key::read(Algorithm::RsaPkcs1Sha256, key).map_err(|error| error.to_string())?;
    let jwt = App::new(issuer)
        .sign(signer, key.signing(), now)
        .await
        .map_err(|error| unasserted(&error))?;
    Ok(Secret::named(name, jwt.expose().as_str()))
}

/// GitHub's REST API at `api`, as a client reaches it, each request carrying
/// `token`.
///
/// # Errors
///
/// Where `api` is no address it can be asked at, or no header carries
/// `token`.
pub fn reached(api: &str, token: &Secret<String>) -> Result<Api, Error> {
    let address = Address::parse(api);
    let base = address.as_ref().map_or(api, Address::written);
    Api::at_allowing_http(Forge::GitHub, base)?
        .identified(USER_AGENT)
        .limits(Limits::new().answer(PARSE_LIMIT))
        .token(Token::Access(token.clone()))
}

/// What the flow `asked` finds of `what` through `http`.
async fn found<F: Flow<Error = Error>>(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<F, Error>,
) -> Result<F::Output, Unminted> {
    let refused = |error: Error| Unminted::refused(what, &error);
    run(asked.map_err(refused)?, http).await.map_err(refused)
}

/// `installation` at `api`, asked through `http` with `jwt`: `known` where
/// the installation was found before or is named, its App unnamed, or else
/// looked up, an owner as an organization and then as a user, with its
/// App.
///
/// # Errors
///
/// Where the App is not installed there, or the lookup could not be made.
pub async fn installation_id(
    http: &(dyn DynHttp + '_),
    (api, installation, known): (&str, Installation<'_>, Option<u64>),
    jwt: &Secret<String>,
) -> Result<Found, Unminted> {
    let installed = match (known, installation) {
        (Some(id), _) | (None, Installation::Fixed(id)) => return Ok(Found { id, app: None }),
        (None, Installation::Owner(owner)) => Installed::Owner(owner),
        (None, Installation::Repository(repository)) => Installed::Repository(repository),
    };
    let finding = reached(api, jwt).and_then(|api| api.installation(installed));
    match found(http, INSTALLATION, finding).await? {
        Some(installation) => Ok(Found {
            id: installation.id(),
            app: installation.app(),
        }),
        None => Err(Unminted::unreadable(&SourceError::Unreadable {
            what: INSTALLATION,
            reason: "the App is not installed there; install it on the owner or the repository"
                .to_owned(),
        })),
    }
}

/// The id of the App whose installation `id` is at `api`, asked through
/// `http` with the App's `jwt`.
///
/// # Errors
///
/// Where the installation could not be read, or names no App.
pub async fn app_of(
    http: &(dyn DynHttp + '_),
    (api, id): (&str, u64),
    jwt: &Secret<String>,
) -> Result<u64, Unminted> {
    let answer = http
        .answer(github::request(
            Method::Get,
            format!("{}/app/installations/{id}", github::api(Some(api))),
            jwt.clone(),
        ))
        .await
        .map_err(|error| Unminted::unreachable(&error))?;
    answered(INSTALLATION, &answer).map_err(|error| Unminted::unreadable(&error))?;
    crate::read::<Looked>(INSTALLATION, PARSE_LIMIT, answer.whole())
        .map_err(|error| Unminted::unreadable(&error))?
        .app_id
        .ok_or_else(|| {
            Unminted::Unreadable(format!("GitHub named no App for the installation {id}"))
        })
}

/// A mint narrowed to re-running jobs of the repository named `name`,
/// without its owner, alone: `actions: write` and nothing else
/// (ADR-0068).
#[must_use]
pub fn rerunning(name: &str) -> Narrowed {
    Narrowed::of(RERUN_PERMISSIONS.permissions, name)
}

/// A mint narrowed to handing pull requests of the repository named
/// `name`, without its owner, to its merge queue alone: `contents: write`
/// and `pull_requests: write` and nothing else (ADR-0087).
#[must_use]
pub fn handing_off(name: &str) -> Narrowed {
    Narrowed::of(HAND_OFF_PERMISSIONS.permissions, name)
}

/// A token for a merge queue's update of a pull request's branch in
/// `name`, without its owner: `contents: write` and `pull_requests: write`
/// and nothing else (ADR-0087).
#[must_use]
pub fn updating(name: &str) -> Narrowed {
    Narrowed::of(UPDATE_PERMISSIONS.permissions, name)
}

/// A token for a merge queue's merge of a pull request in `name`, without
/// its owner: `contents: write` and nothing else (ADR-0087).
#[must_use]
pub fn merging(name: &str) -> Narrowed {
    Narrowed::of(MERGE_PERMISSIONS.permissions, name)
}

/// A token for an import's storing of hook URLs as Actions secrets of
/// `name`, without its owner: `secrets: write`, `repository_hooks: read`
/// and `metadata: read`, and nothing else (ADR-0097).
#[must_use]
pub fn storing(name: &str) -> Narrowed {
    Narrowed::of(STORE_PERMISSIONS, name)
}

/// A token for the repo-variables store's records in `name`, without its
/// owner: `actions_variables: write` and nothing else (ADR-0118).
#[must_use]
pub fn keeping_variables(name: &str) -> Narrowed {
    Narrowed::of(VARIABLES_PERMISSIONS.permissions, name)
}

/// `token`, an installation token minted at `api`, revoked through `http`
/// with itself, once whatever it was minted for is done.
///
/// # Errors
///
/// Where GitHub could not be asked or did not revoke it.
pub async fn dropped(
    http: &dyn DynHttp,
    api: &str,
    token: &Secret<String>,
) -> Result<(), Unminted> {
    revoked(http, api, token).await
}

/// `token`, an installation token minted at `api`, revoked through `http`
/// with itself.
///
/// # Errors
///
/// Where GitHub could not be asked or did not revoke it.
async fn revoked(http: &dyn DynHttp, api: &str, token: &Secret<String>) -> Result<(), Unminted> {
    let revoking = reached(api, token).and_then(|api| api.revoke_installation_token());
    found(http, REVOKED, revoking).await
}

/// A token minted at `api` through `http` for `installation`, the App
/// asserting itself with `jwt`, asked for what `narrowing` names; with the
/// installation it is of.
///
/// # Errors
///
/// Where the installation is not found, or no token is minted for it.
async fn mint(
    http: &dyn DynHttp,
    (api, installation, known): (&str, Installation<'_>, Option<u64>),
    jwt: &Secret<String>,
    narrowing: &Narrowing,
) -> Result<(Found, lunarlight_forge::InstallationToken), Unminted> {
    let of = installation_id(http, (api, installation, known), jwt).await?;
    let minting = reached(api, jwt).and_then(|api| api.installation_token(of.id, narrowing));
    Ok((of, found(http, MINTED, minting).await?))
}

impl InstallationToken {
    /// The token GitHub `minted` for the installation `of`, named `name`.
    fn named(name: &str, of: Found, minted: &lunarlight_forge::InstallationToken) -> Self {
        Self {
            token: Secret::named(name, minted.token().expose().as_str()),
            expires: minted.expires(),
            installation: of.id,
            app: of.app,
        }
    }
}

/// A token minted at `api` through `http` for `installation`, the App
/// asserting itself with `jwt`, named `name`, holding every permission of
/// the installation on each of its repositories.
///
/// # Errors
///
/// Where the installation is not found, or no token is minted for it.
pub async fn minted(
    http: &dyn DynHttp,
    installation: (&str, Installation<'_>, Option<u64>),
    (name, jwt): (&str, &Secret<String>),
) -> Result<InstallationToken, Unminted> {
    let (of, minted) = mint(http, installation, jwt, &Narrowing::new()).await?;
    Ok(InstallationToken::named(name, of, &minted))
}

/// A token minted at `api` through `http` for `installation`, the App
/// asserting itself with `jwt`, named `name`, holding the permissions and
/// repository `narrowed` names alone; or, where GitHub's answer says it
/// holds more, that token as [`Wide`], never to be used.
///
/// # Errors
///
/// Where the installation is not found, or no token is minted for it.
pub async fn minted_narrowed(
    http: &dyn DynHttp,
    installation: (&str, Installation<'_>, Option<u64>),
    (name, jwt): (&str, &Secret<String>),
    narrowed: &Narrowed,
) -> Result<Result<InstallationToken, Wide>, Unminted> {
    let (of, answered) = mint(http, installation, jwt, &narrowed.narrowing).await?;
    let minted = InstallationToken::named(name, of, &answered);
    Ok(if narrowed.holds(&answered) {
        Ok(minted)
    } else {
        Err(Wide(minted.token, narrowed.permissions))
    })
}

#[cfg(test)]
mod tests;
