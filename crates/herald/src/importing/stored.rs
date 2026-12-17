//! `--store-secrets`: each hook's URL written into the forge's own secret
//! store, never to disk or the screen (ADR-0097 decision 4). GitHub's is
//! sealed under the repository's public key and written with an App token
//! minted last, narrowed to the one repository and revoked once done;
//! GitLab's is a masked CI/CD variable and Forgejo's an Actions secret, each
//! written with a token checked first for what the forge's documentation
//! names. An answer that echoes a value back is read for its status alone.

use herald_core::itself::USER_AGENT;
use herald_core::{Installation, unreserved};
use herald_crypto::RingSigner;
use herald_ports::{Answered as _, Answering as _, Asking as _, signature};
use herald_sources_forge::Forge;
use herald_wire::github_app::{self, Unminted};
use lunarlight_crypto::{Algorithm, BOX_KEY_LENGTH, BoxPublicKey, decode_base64, encode_base64};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Method, Request, Response};
use lunarlight_rand::SystemRandom;
use lunarlight_redact::Learned;
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;

use super::hooks::{Held, Holding};
use super::mapped::Needed;
use super::permits;
use crate::Connect;
use crate::Connection;

/// The GitLab role a project's CI/CD variables take: Maintainer.
const MAINTAINER: u64 = 40;

/// The one scope a GitLab token writing a variable may hold.
const GITLAB_SCOPE: &str = "api";

/// How many of a Forgejo repository's Actions secrets one page lists.
const SECRETS_PAGE: usize = 50;

/// The most pages of a Forgejo repository's Actions secrets read.
const MOST_SECRET_PAGES: usize = 20;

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

/// GitHub's or GitLab's answer naming a token's own record.
#[derive(Deserialize)]
struct TokenSelf {
    #[serde(default)]
    active: bool,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    granular_scopes: Vec<serde::de::IgnoredAny>,
    user_id: Option<u64>,
}

/// A project member's role, as GitLab answers it.
#[derive(Deserialize)]
struct Member {
    access_level: u64,
}

/// A Forgejo repository's permissions for the token's user.
#[derive(Deserialize)]
struct Permitted {
    #[serde(default)]
    permissions: Permissions,
}

/// What the token's user may do on a Forgejo repository.
#[derive(Deserialize, Default)]
struct Permissions {
    #[serde(default)]
    admin: bool,
}

/// A Forgejo Actions secret, by its name alone.
#[derive(Deserialize)]
struct Listed {
    name: String,
}

/// A repository's public key, as GitHub answers it.
#[derive(Deserialize)]
struct PublicKey {
    key_id: String,
    key: String,
}

/// A hook's configuration, its URL alone.
#[derive(Deserialize)]
struct Configured {
    url: Option<String>,
}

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
                token,
            };
            store.checked().await?;
            for (secret, url) in urls {
                lines.push(store.put(secret, url).await?);
            }
        }
    }
    Ok(lines)
}

/// A request to `url` as `forge` takes it, carrying `token`.
fn request(forge: Forge, method: Method, url: String, token: &Secret<String>) -> Request {
    let request = Request::new(method, SecretText::plain(url));
    match forge {
        Forge::GitHub => herald_wire::github::headed(request).bearing(token.clone()),
        Forge::GitLab => request.identified(USER_AGENT).bearing(token.clone()),
        Forge::Forgejo => {
            herald_wire::forgejo::authorized(request.identified(USER_AGENT), token.clone())
        }
    }
}

/// `request` sent through `http`, or why it reached nothing.
async fn sent(http: &Connection, request: Request, what: &str) -> Result<Response, String> {
    http.answer(request)
        .await
        .map_err(|error| format!("{what} could not be asked: {error}"))
}

/// `T` read from `answer` to `what`, or why not.
fn read<T: serde::de::DeserializeOwned>(answer: &Response, what: &str) -> Result<T, String> {
    herald_wire::read(super::ANSWER, herald_wire::PARSE_LIMIT, answer.whole())
        .map_err(|error| format!("{what} could not be read: {error}"))
}

/// Whether what `forge` answered `status` for exists: a success says it
/// does, `404` that it does not, and anything else is why neither is known.
fn presence(forge: &str, status: u16) -> Result<bool, String> {
    match status {
        status if (200..300).contains(&status) => Ok(true),
        herald_core::status::NOT_FOUND => Ok(false),
        status => Err(format!(
            "{forge} answered {status} for what it was asked of"
        )),
    }
}

/// A GitLab or Forgejo store, written with `token`.
struct Store<'a> {
    http: &'a Connection,
    storing: &'a Storing,
    token: &'a Secret<String>,
}

impl Store<'_> {
    /// The request to `path` under the API.
    fn request(&self, method: Method, path: &str) -> Request {
        request(
            self.storing.forge,
            method,
            format!("{}{path}", self.storing.api),
            self.token,
        )
    }

    /// The token checked for what the forge documents the write needs.
    async fn checked(&self) -> Result<(), String> {
        let needs = permits::storing(self.storing.forge);
        let refused = |why: &str| format!("the write token is refused: {why}; it must be {needs}");
        if self.storing.forge == Forge::Forgejo {
            let path = format!("/repos/{}", self.storing.repository);
            let answer = sent(
                self.http,
                self.request(Method::Get, &path),
                "the repository",
            )
            .await?;
            if !answer.succeeded() {
                return Err(refused(&format!(
                    "Forgejo answered {} for the repository",
                    answer.status
                )));
            }
            let permitted: Permitted = read(&answer, "the repository")?;
            return if permitted.permissions.admin {
                Ok(())
            } else {
                Err(refused(
                    "its user is neither the repository's owner nor an admin of it",
                ))
            };
        }
        let answer = sent(
            self.http,
            self.request(Method::Get, "/personal_access_tokens/self"),
            "the token's own record",
        )
        .await?;
        if !answer.succeeded() {
            return Err(refused(&format!(
                "GitLab answered {} for its own record",
                answer.status
            )));
        }
        let told: TokenSelf = read(&answer, "the token's own record")?;
        if !told.active {
            return Err(refused("GitLab says it is not active"));
        }
        if !told.granular_scopes.is_empty() {
            return Err(refused(
                "it holds granular scopes, which herald does not read",
            ));
        }
        if told.scopes != [GITLAB_SCOPE] {
            return Err(refused(&format!(
                "it holds {}",
                if told.scopes.is_empty() {
                    "no scope".to_owned()
                } else {
                    told.scopes.join(", ")
                }
            )));
        }
        let user = told
            .user_id
            .ok_or_else(|| refused("GitLab names no user for it"))?;
        let path = format!(
            "/projects/{}/members/all/{user}",
            unreserved(&self.storing.repository)
        );
        let answer = sent(
            self.http,
            self.request(Method::Get, &path),
            "the token's role",
        )
        .await?;
        let role = if presence("GitLab", answer.status)? {
            read::<Member>(&answer, "the token's role")?.access_level
        } else {
            0
        };
        if role < MAINTAINER {
            return Err(refused(
                "its user does not hold the Maintainer role on the project",
            ));
        }
        Ok(())
    }

    /// Whether the secret `name` exists.
    async fn exists(&self, name: &str) -> Result<bool, String> {
        let repository = self.storing.repository.as_str();
        if self.storing.forge == Forge::GitLab {
            let path = format!(
                "/projects/{}/variables/{}",
                unreserved(repository),
                unreserved(name)
            );
            let answer = sent(self.http, self.request(Method::Get, &path), "the variable").await?;
            return presence("GitLab", answer.status);
        }
        for page in 1..=MOST_SECRET_PAGES {
            let path =
                format!("/repos/{repository}/actions/secrets?limit={SECRETS_PAGE}&page={page}");
            let answer = sent(
                self.http,
                self.request(Method::Get, &path),
                "the Actions secrets",
            )
            .await?;
            if !answer.succeeded() {
                return Err(format!(
                    "Forgejo answered {} for the Actions secrets",
                    answer.status
                ));
            }
            let listed: Vec<Listed> = read(&answer, "the Actions secrets")?;
            if listed.iter().any(|secret| secret.name == name) {
                return Ok(true);
            }
            if listed.len() < SECRETS_PAGE {
                return Ok(false);
            }
        }
        Err(format!(
            "the repository lists more than {} Actions secrets",
            MOST_SECRET_PAGES * SECRETS_PAGE
        ))
    }

    /// `url` stored as the secret `name`, unless one exists and is not to
    /// be replaced: the line that says which.
    async fn put(&self, name: &str, url: &Secret<String>) -> Result<String, String> {
        let repository = self.storing.repository.as_str();
        let exists = self.exists(name).await?;
        if exists && !self.storing.replace {
            return Ok(format!(
                "{name} exists in {repository}; it is not replaced without --replace"
            ));
        }
        let (request, stored) = if self.storing.forge == Forge::GitLab {
            let project = unreserved(repository);
            let (method, path) = if exists {
                (
                    Method::Put,
                    format!("/projects/{project}/variables/{}", unreserved(name)),
                )
            } else {
                (Method::Post, format!("/projects/{project}/variables"))
            };
            let body = serde_json::json!({ "key": name, "value": url.expose(), "masked": true, "raw": true, "protected": false });
            (
                self.request(method, &path),
                (body, format!("a masked CI/CD variable of {repository}")),
            )
        } else {
            let path = format!("/repos/{repository}/actions/secrets/{}", unreserved(name));
            let body = serde_json::json!({ "data": url.expose() });
            (
                self.request(Method::Put, &path),
                (body, format!("an Actions secret of {repository}")),
            )
        };
        let (body, kept) = stored;
        let request = request
            .header("Content-Type", SecretText::plain(herald_core::media::JSON))
            .sealed_body(body.to_string());
        let answer = sent(self.http, request, "the secret's write").await?;
        if answer.succeeded() {
            Ok(format!("stored {name} as {kept}"))
        } else {
            Err(format!(
                "a secret was not stored: the forge answered {}; the write token must be {}",
                answer.status,
                permits::storing(self.storing.forge)
            ))
        }
    }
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
    let assertion = github_app::assertion(issuer, jiff::Timestamp::now());
    let signature = signature(
        &RingSigner::new(SystemRandom),
        Algorithm::RsaPkcs1Sha256,
        key,
        assertion.as_bytes(),
    )
    .await
    .map_err(|error| format!("the App's private key signs nothing: {error}"))?;
    let jwt = github_app::jwt("github_apps.import", &assertion, &signature);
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
    let (api, repository) = (storing.api.as_str(), storing.repository.as_str());
    let get = |path: String| {
        request(
            Forge::GitHub,
            Method::Get,
            format!("{api}/repos/{repository}{path}"),
            token,
        )
    };
    let answer = sent(
        http,
        get("/actions/secrets/public-key".to_owned()),
        "the repository's public key",
    )
    .await?;
    if !answer.succeeded() {
        return Err(format!(
            "GitHub answered {} for the repository's public key",
            answer.status
        ));
    }
    let public: PublicKey = read(&answer, "the repository's public key")?;
    let key = decode_base64(&public.key)
        .ok_or_else(|| "the repository's public key is not base64".to_owned())?;
    let mut lines = Vec::new();
    for (name, id) in hooks {
        let answer = sent(
            http,
            get(format!("/hooks/{id}/config")),
            "the hook's configuration",
        )
        .await?;
        if !answer.succeeded() {
            return Err(format!(
                "GitHub answered {} for hook {id}'s configuration",
                answer.status
            ));
        }
        let configured: Configured = read(&answer, "the hook's configuration")?;
        let Some(url) = configured.url else {
            lines.push(format!(
                "{name} is not stored: GitHub names no URL for hook {id}"
            ));
            continue;
        };
        let classified = super::hooks::posted(&url);
        drop(url);
        let url = match classified {
            Ok(posted) => Secret::named(*name, posted),
            Err(why) => {
                lines.push(format!("{name} is not stored: {why}"));
                continue;
            }
        };
        scrubber.keep(&url);
        let secret_path = format!("/actions/secrets/{}", unreserved(name));
        let answer = sent(http, get(secret_path.clone()), "the secret").await?;
        let exists = presence("GitHub", answer.status)?;
        if exists && !storing.replace {
            lines.push(format!(
                "{name} exists in {repository}; it is not replaced without --replace"
            ));
            continue;
        }
        let sealed = sealed(&key, &url)?;
        let body = serde_json::json!({ "encrypted_value": encode_base64(&sealed), "key_id": public.key_id });
        let put = request(
            Forge::GitHub,
            Method::Put,
            format!("{api}/repos/{repository}{secret_path}"),
            token,
        )
        .header("Content-Type", SecretText::plain(herald_core::media::JSON))
        .sealed_body(body.to_string());
        let answer = sent(http, put, "the secret's write").await?;
        if !answer.succeeded() {
            return Err(format!(
                "a secret was not stored: GitHub answered {}",
                answer.status
            ));
        }
        lines.push(format!(
            "stored {name} as an Actions secret of {repository}"
        ));
    }
    Ok(lines)
}

/// `value` sealed in a libsodium sealed box under `public`, the
/// repository's Curve25519 public key, as GitHub takes an Actions secret's
/// value (ADR-0097), or why it was not.
fn sealed(public: &[u8], value: &Secret<String>) -> Result<Vec<u8>, String> {
    let unsealed = |why: String| format!("a secret could not be sealed: {why}");
    let key = BoxPublicKey::new(public).map_err(|_| {
        unsealed(format!(
            "the public key is {} bytes long, not the {BOX_KEY_LENGTH} of a Curve25519 key",
            public.len()
        ))
    })?;
    RustCrypto::new(SystemRandom)
        .sealed_box(&key, value.expose().as_bytes())
        .map_err(|why| unsealed(why.to_string()))
}

#[cfg(test)]
mod tests;
