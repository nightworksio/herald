//! `--store-secrets`: each hook's URL written into the forge's own secret
//! store, never to disk or the screen (ADR-0097 decision 4). GitHub's is
//! sealed under the repository's public key and written with an App token
//! minted last, narrowed to the one repository and revoked once done;
//! GitLab's is a masked CI/CD variable and Forgejo's an Actions secret, each
//! written with a token checked first for what the forge's documentation
//! names. An answer that echoes a value back is read for its status alone.

use herald_core::{Installation, status};
use herald_crypto::RingSigner;
use herald_sources_forge::Forge;
use herald_wire::SourceError;
use herald_wire::github_app::{self, Unminted};
use lunarlight_crypto::BoxPublicKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_forge::{
    AccessLevel, Error, Flow, Get, List, Listed, Repository, Step, VariableOptions, run,
};
use lunarlight_http::{Request, Response};
use lunarlight_rand::SystemRandom;
use lunarlight_redact::Learned;
use lunarlight_secret::{Secret, SecretText};

use super::hooks::{Held, Holding};
use super::mapped::Needed;
use super::permits;
use crate::Connect;
use crate::Connection;

/// The one scope a GitLab token writing a variable may hold.
const GITLAB_SCOPE: &str = "api";

/// The most pages of a Forgejo repository's Actions secrets read.
const MOST_SECRET_PAGES: usize = 20;

/// What a secret's write is asked as.
const WRITE: &str = "the secret's write";

/// How a GitLab variable holding a URL is kept: masked in a job's log, its
/// value taken raw, and handed to every job.
const KEPT: VariableOptions = VariableOptions::new().masked().raw();

/// The credential the secrets are written with.
pub(crate) enum Credential {
    /// A GitHub App, by its id or client ID and its private key.
    App {
        /// The App's id or client ID.
        issuer: String,
        /// Its private key.
        key: Secret<String>,
    },
    /// A GitLab or Forgejo token.
    Token(Secret<String>),
}

/// Where the secrets go, and with what.
pub(crate) struct Storing {
    /// The forge.
    pub(crate) forge: Forge,
    /// Its API base.
    pub(crate) api: String,
    /// The repository or project, by its path.
    pub(crate) repository: String,
    /// What writes them.
    pub(crate) credential: Credential,
    /// Whether a secret of the same name that exists is replaced.
    pub(crate) replace: bool,
}

/// What became of each secret, a line each, nothing of any value in it.
pub(crate) type Lines = Vec<String>;

/// The URLs `held` holds for the webhook secrets `needed` names, each
/// stored as `storing` says through `connect`, every value made known to
/// `scrubber`: a line for each.
///
/// # Errors
///
/// Where the credential is refused or holds other than the forge
/// documents for the write, or the forge cannot be reached.
pub(crate) async fn stored(
    connect: Connect<'_>,
    storing: &Storing,
    held: Vec<Held>,
    needed: &[Needed],
    scrubber: &Learned,
) -> Result<Lines, String> {
    let http = connect.reach(&storing.api)?;
    let mut lines = Vec::new();
    let mut hooks = Vec::new();
    let mut urls = Vec::new();
    for need in needed.iter().filter(|need| need.webhook) {
        let Some(held) = held.iter().find(|held| held.key == need.place) else {
            continue;
        };
        match &held.holding {
            Holding::Unstorable(why) => lines.push(format!("{} is not stored: {why}; set it to the URL shown on {}'s page in the forge's settings", need.secret, held.origin)),
            Holding::GithubHook(id) => hooks.push((need.secret.as_str(), *id)),
            Holding::Url(url) => urls.push((need.secret.as_str(), url)),
        }
    }
    if hooks.is_empty() && urls.is_empty() {
        return Ok(lines);
    }
    match &storing.credential {
        Credential::App { issuer, key } => {
            github(&http, storing, (issuer, key), &hooks, scrubber, &mut lines).await?;
        }
        Credential::Token(token) => {
            let store = Store {
                http: &http,
                storing,
                repository: repository(storing, token)?,
            };
            store.checked().await?;
            for (secret, url) in urls {
                lines.push(store.put(secret, url).await?);
            }
        }
    }
    Ok(lines)
}

/// The repository `storing` names, asked with `token`, a listing of it read
/// a page at a time.
fn repository(storing: &Storing, token: &Secret<String>) -> Result<Repository, String> {
    herald_wire::api::reached(storing.forge.into(), &storing.api, token)
        .and_then(|api| {
            let limits = api.read_within().pages(1).stop_outside();
            api.limits(limits).repository(&storing.repository)
        })
        .map_err(|error| SourceError::of_forge("the repository", &error).to_string())
}

/// Whether what a flow reads exists, told by its answer's status alone, as
/// the answer may echo a secret's value.
struct Exists<T>(Get<T>);

impl<T> Flow for Exists<T> {
    type Output = bool;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.0.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<bool>, Error> {
        if response.succeeded() {
            return Ok(Step::Done(true));
        }
        self.0.answer(response).map(|_| Step::Done(false))
    }
}

/// The page numbered `number` of a listing read a page at a time.
struct Paged<T> {
    list: List<T>,
    number: usize,
}

impl<T> Flow for Paged<T> {
    type Output = Option<Listed<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        let mut request = self.list.start();
        let url = format!("{}&page={}", *request.url.expose(), self.number);
        request.url = SecretText::plain(url);
        request
    }

    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        self.list.answer(response)
    }
}

/// What the flow `asked` finds of `what` through `http`, or the status the
/// forge refused it with.
///
/// # Errors
///
/// Where nothing answered, or the answer could not be read.
async fn asked<F: Flow<Error = Error>>(
    http: &Connection,
    what: &str,
    asked: Result<F, Error>,
) -> Result<Result<F::Output, u16>, String> {
    let found = async { run(asked?, http).await }.await;
    let error = match found {
        Ok(found) => return Ok(Ok(found)),
        Err(error) => error,
    };
    match (error.unanswered_by(), error.status()) {
        (Some(unanswered), _) => Err(format!("{what} could not be asked: {unanswered}")),
        (None, Some(status)) => Ok(Err(status)),
        (None, None) => Err(format!(
            "{what} could not be read: {}",
            SourceError::of_forge(super::ANSWER, &error)
        )),
    }
}

/// What the flow `asking` finds of `what` through `http`, or the status the
/// forge refused it with, one not there as the 404 it was answered with.
///
/// # Errors
///
/// As [`asked`] says.
async fn found<T, F: Flow<Output = Option<T>, Error = Error>>(
    http: &Connection,
    what: &str,
    asking: Result<F, Error>,
) -> Result<Result<T, u16>, String> {
    let found = asked(http, what, asking).await?;
    Ok(found.and_then(|found| found.ok_or(status::NOT_FOUND)))
}

/// That `forge` answered `status`, which says neither that what it was asked
/// of exists nor that it does not.
fn unknown(forge: &str, status: u16) -> String {
    format!("{forge} answered {status} for what it was asked of")
}

/// A GitLab or Forgejo store, its repository asked with the write token.
struct Store<'a> {
    http: &'a Connection,
    storing: &'a Storing,
    repository: Repository,
}

impl Store<'_> {
    /// That the write token is refused, and `why`.
    fn refused(&self, why: &str) -> String {
        format!(
            "the write token is refused: {why}; it must be {}",
            permits::storing(self.storing.forge)
        )
    }

    /// The token checked for what the forge documents the write needs.
    async fn checked(&self) -> Result<(), String> {
        if self.storing.forge != Forge::Forgejo {
            return self.checked_on_gitlab().await;
        }
        let access = found(
            self.http,
            "the repository",
            Ok(self.repository.own_access()),
        )
        .await?
        .map_err(|status| self.refused(&format!("Forgejo answered {status} for the repository")))?;
        if access != AccessLevel::Admin {
            return Err(
                self.refused("its user is neither the repository's owner nor an admin of it")
            );
        }
        Ok(())
    }

    /// The GitLab token checked: active, of the one scope, and its user a
    /// Maintainer of the project or above, a role a group hands down among
    /// them.
    async fn checked_on_gitlab(&self) -> Result<(), String> {
        let token = self.repository.api().token_self();
        let told = found(self.http, "the token's own record", token)
            .await?
            .map_err(|status| {
                self.refused(&format!("GitLab answered {status} for its own record"))
            })?;
        if told.active() != Some(true) {
            return Err(self.refused("GitLab says it is not active"));
        }
        if !told.granular_scopes().is_empty() {
            return Err(self.refused("it holds granular scopes, which herald does not read"));
        }
        if *told.scopes() != [GITLAB_SCOPE] {
            return Err(self.refused(&format!(
                "it holds {}",
                if told.scopes().is_empty() {
                    "no scope".to_owned()
                } else {
                    told.scopes().join(", ")
                }
            )));
        }
        let user = told
            .user_id()
            .ok_or_else(|| self.refused("GitLab names no user for it"))?;
        let member = self.repository.member_access(user);
        let role = asked(self.http, "the token's role", member)
            .await?
            .map_err(|status| unknown("GitLab", status))?;
        if role.is_none_or(|role| role.level() < AccessLevel::Maintain) {
            return Err(self.refused("its user does not hold the Maintainer role on the project"));
        }
        Ok(())
    }

    /// Whether the secret `name` exists.
    async fn exists(&self, name: &str) -> Result<bool, String> {
        if self.storing.forge == Forge::GitLab {
            let variable = self.repository.variable(name).map(Exists);
            return asked(self.http, "the variable", variable)
                .await?
                .map_err(|status| unknown("GitLab", status));
        }
        let mut read = 0;
        for number in 1..=MOST_SECRET_PAGES {
            let page = self.repository.secrets().map(|list| Paged { list, number });
            let page = found(self.http, "the Actions secrets", page)
                .await?
                .map_err(|status| format!("Forgejo answered {status} for the Actions secrets"))?;
            let listed = page.items();
            if listed.iter().any(|secret| secret.name() == name) {
                return Ok(true);
            }
            read += listed.len();
            let whole = page
                .total()
                .is_some_and(|total| usize::try_from(total).is_ok_and(|total| total <= read));
            if listed.is_empty() || whole {
                return Ok(false);
            }
        }
        Err(format!(
            "the repository lists more than {read} Actions secrets"
        ))
    }

    /// `url` stored as the secret `name`, unless one exists and is not to
    /// be replaced: the line that says which. A GitLab variable found not to
    /// exist is made and never replaced, so one another writer makes
    /// meanwhile is kept.
    async fn put(&self, name: &str, url: &Secret<String>) -> Result<String, String> {
        let (http, repository) = (self.http, &self.repository);
        let path = repository.path();
        let exists = self.exists(name).await?;
        if exists && !self.storing.replace {
            return Ok(kept(name, path));
        }
        let (wrote, stored) = if self.storing.forge == Forge::GitLab {
            let value = url.expose();
            let wrote = if exists {
                asked(http, WRITE, repository.update_variable(name, value, KEPT)).await?
            } else {
                asked(http, WRITE, repository.create_variable(name, value, KEPT)).await?
            };
            (wrote, "a masked CI/CD variable")
        } else {
            let wrote = asked(http, WRITE, repository.put_secret(name, url)).await?;
            (wrote, "an Actions secret")
        };
        wrote.map_err(|status| {
            format!(
                "a secret was not stored: the forge answered {status}; the write token must be {}",
                permits::storing(self.storing.forge)
            )
        })?;
        Ok(format!("stored {name} as {stored} of {path}"))
    }
}

/// That the secret `name` of `repository` exists and is kept.
fn kept(name: &str, repository: &str) -> String {
    format!("{name} exists in {repository}; it is not replaced without --replace")
}

/// Each of `hooks`, a GitHub repository hook by its id, stored as an
/// Actions secret with a token the App `(issuer, key)` mints last, narrowed
/// to the one repository, and revoked once done.
async fn github(
    http: &Connection,
    storing: &Storing,
    (issuer, key): (&str, &Secret<String>),
    hooks: &[(&str, u64)],
    scrubber: &Learned,
    lines: &mut Lines,
) -> Result<(), String> {
    let (api, repository) = (storing.api.as_str(), storing.repository.as_str());
    let jwt = github_app::asserted(
        &RingSigner::new(SystemRandom),
        ("github_apps.import", issuer, key),
        jiff::Timestamp::now(),
    )
    .await
    .map_err(|error| format!("the App's private key signs nothing: {error}"))?;
    let name = repository.rsplit('/').next().unwrap_or_default();
    let minted = github_app::minted_narrowed(
        http,
        (api, Installation::Repository(repository), None),
        ("github_apps.import", &jwt),
        &github_app::storing(name),
    )
    .await
    .map_err(|unminted: Unminted| {
        format!(
            "no token was minted: {unminted}; the App must be installed on {repository} with {}",
            permits::storing(Forge::GitHub)
        )
    })?;
    let minted = match minted {
        Ok(minted) => minted,
        Err(wide) => {
            let said = wide.to_string();
            let revoked = wide
                .revoked(http, api)
                .await
                .err()
                .map(|unrevoked| format!("; its revocation failed: {unrevoked}"))
                .unwrap_or_default();
            return Err(format!("{said}{revoked}"));
        }
    };
    let token = minted.token;
    scrubber.keep(&token);
    let done = github_with(http, storing, &token, hooks, scrubber).await;
    let undropped = github_app::dropped(http, api, &token)
        .await
        .err()
        .map(|undropped| {
            format!("the App's token was not revoked: {undropped}; it expires within the hour")
        });
    let written = done.map_err(|why| match &undropped {
        Some(undropped) => format!("{why}; {undropped}"),
        None => why,
    })?;
    lines.extend(written);
    lines.extend(undropped);
    Ok(())
}

/// Each of `hooks` stored with the narrowed `token`.
async fn github_with(
    http: &Connection,
    storing: &Storing,
    token: &Secret<String>,
    hooks: &[(&str, u64)],
    scrubber: &Learned,
) -> Result<Lines, String> {
    let repository = repository(storing, token)?;
    let path = repository.path();
    let public = found(http, "the repository's public key", repository.secret_key())
        .await?
        .map_err(|status| format!("GitHub answered {status} for the repository's public key"))?;
    let mut lines = Vec::new();
    for (name, id) in hooks {
        let configured = found(
            http,
            "the hook's configuration",
            repository.hook_config(*id),
        )
        .await?
        .map_err(|status| format!("GitHub answered {status} for hook {id}'s configuration"))?;
        let Some(url) = configured.url() else {
            lines.push(format!(
                "{name} is not stored: GitHub names no URL for hook {id}"
            ));
            continue;
        };
        let url = match super::hooks::posted(url.expose()) {
            Ok(posted) => Secret::named(*name, posted),
            Err(why) => {
                lines.push(format!("{name} is not stored: {why}"));
                continue;
            }
        };
        scrubber.keep(&url);
        let exists = asked(http, "the secret", repository.secret(name).map(Exists))
            .await?
            .map_err(|status| unknown("GitHub", status))?;
        if exists && !storing.replace {
            lines.push(kept(name, path));
            continue;
        }
        let sealed = sealed(public.key(), &url)?;
        let put = repository.put_sealed_secret(name, public.key_id(), &sealed);
        asked(http, WRITE, put)
            .await?
            .map_err(|status| format!("a secret was not stored: GitHub answered {status}"))?;
        lines.push(format!("stored {name} as an Actions secret of {path}"));
    }
    Ok(lines)
}

/// `value` sealed in a libsodium sealed box under `public`, the
/// repository's Curve25519 public key, as GitHub takes an Actions secret's
/// value (ADR-0097), or why it was not.
fn sealed(public: &BoxPublicKey, value: &Secret<String>) -> Result<Vec<u8>, String> {
    RustCrypto::new(SystemRandom)
        .sealed_box(public, value.expose().as_bytes())
        .map_err(|why| format!("a secret could not be sealed: {why}"))
}

#[cfg(test)]
mod tests;
