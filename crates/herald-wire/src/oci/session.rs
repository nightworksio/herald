//! A registry as a source reaches it, and one poll's requests to it.

use herald_core::itself::USER_AGENT;
use herald_core::{Address, Glob, ReadFailure, Visibility, status, unreserved, web_url};
use herald_ports::{Answered as _, Answering as _};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};

use super::wire::{self, Challenge};
use super::{GHCR, GHCR_BLOBS, LISTED_PAGE, MOST_TAGS};
use crate::{Reading, SourceError};

/// A registry as a source reaches it: where it asks, who may hand out its
/// tokens and serve its blobs, and how it reads.
#[derive(Debug)]
pub struct Reached {
    /// The registry's base URL.
    pub registry: String,
    /// The registry's origin.
    pub origin: String,
    /// The one other origin whose token service it trusts, where there is
    /// one.
    pub auth: Option<String>,
    /// The origins a config blob may be redirected to.
    pub blobs: Vec<String>,
    /// Every base URL it asks, the registry's first, where it asks more
    /// than the registry.
    pub bases: Vec<String>,
    /// The registry's name in each tag's identity.
    pub name: String,
    /// Whether the registry is Docker Hub's.
    pub docker_hub: bool,
    /// The account and token it is asked with, where it is given one.
    pub credentials: Option<(String, Secret<String>)>,
    /// How a poll reads.
    pub reading: Reading,
    /// How many entries one page of a listing asks for.
    pub listed_page: usize,
    /// The most tags a repository's listing reads.
    pub most_tags: usize,
    /// The tags that move.
    pub moving: Vec<Glob>,
    /// Who may see its repositories.
    pub visibility: Visibility,
    /// How many of the newest tags a first poll announces.
    pub backfill: usize,
}

/// The origin of `url`, where it is a web address naming no user.
#[must_use]
pub fn origin_of(url: &str) -> Option<String> {
    Address::parse(url)
        .filter(|address| web_url(url) && !address.names_a_user())
        .map(|address| address.origin())
}

/// What a source names of a registry it reaches.
#[derive(Debug)]
pub struct Reach {
    /// The registry's base URL.
    pub registry: String,
    /// The base URL of the one other origin whose token service it trusts,
    /// where there is one.
    pub auth: Option<String>,
    /// The base URLs of the origins a config blob may be redirected to.
    pub blobs: Vec<String>,
    /// The registry's name in each tag's identity.
    pub name: String,
    /// Whether the registry is Docker Hub's.
    pub docker_hub: bool,
    /// The account its token belongs to, where it is given one.
    pub username: Option<String>,
    /// How a poll reads.
    pub reading: Reading,
    /// How many entries one page of a listing asks for.
    pub listed_page: usize,
    /// The most tags a repository's listing reads.
    pub most_tags: usize,
    /// The tags that move.
    pub moving: Vec<Glob>,
    /// Who may see its repositories.
    pub visibility: Visibility,
    /// How many of the newest tags a first poll announces.
    pub backfill: usize,
}

impl Reached {
    /// The registry `reach` names, asked with `token` where it names a
    /// username.
    #[must_use]
    pub fn new(reach: Reach, token: Option<Secret<String>>) -> Self {
        let registry = reach.registry.trim_end_matches('/').to_owned();
        let auth = reach.auth.map(|auth| auth.trim_end_matches('/').to_owned());
        let mut bases = vec![registry.clone()];
        bases.extend(auth.iter().cloned());
        bases.extend(
            reach
                .blobs
                .iter()
                .map(|blob| blob.trim_end_matches('/').to_owned()),
        );
        Self {
            origin: origin_of(&registry).unwrap_or_default(),
            auth: auth.as_deref().and_then(origin_of),
            blobs: reach
                .blobs
                .iter()
                .filter_map(|blob| origin_of(blob))
                .collect(),
            bases: if bases.len() > 1 { bases } else { Vec::new() },
            registry,
            name: reach.name,
            docker_hub: reach.docker_hub,
            credentials: reach.username.zip(token),
            reading: reach.reading,
            listed_page: reach.listed_page,
            most_tags: reach.most_tags,
            moving: reach.moving,
            visibility: reach.visibility,
            backfill: reach.backfill,
        }
    }

    /// The registry whose base URL is `registry`, read by a source that
    /// names its images, asked with `credentials`, a username and token,
    /// where it is given them and with no credential otherwise: every tag
    /// read, none moving, and GitHub's blob host trusted beside ghcr.io.
    #[must_use]
    pub fn naming(registry: &str, credentials: Option<(String, Secret<String>)>) -> Self {
        let host = Address::parse(registry)
            .map(|address| address.authority())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let blobs: &[&str] = if host == GHCR { GHCR_BLOBS } else { &[] };
        Self::new(
            Reach {
                registry: registry.to_owned(),
                auth: None,
                blobs: blobs.iter().map(|&blob| blob.to_owned()).collect(),
                name: host,
                docker_hub: false,
                username: credentials.as_ref().map(|(username, _)| username.clone()),
                reading: Reading::of(None, Some(MOST_TAGS), None, crate::PARSE_LIMIT),
                listed_page: LISTED_PAGE,
                most_tags: MOST_TAGS.get(),
                moving: Vec::new(),
                visibility: Visibility::Public,
                backfill: 0,
            },
            credentials.map(|(_, token)| token),
        )
    }

    /// Every base URL it asks: the registry's, its token service's and
    /// its blobs' hosts.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        if self.bases.is_empty() {
            vec![self.registry.clone()]
        } else {
            self.bases.clone()
        }
    }
}

/// The key a failure names where the credential asked with is refused.
const REFUSED: &str = "token";

/// Why asking the registry failed: the key of an `oci` source's table to
/// look at, why, whether the registry could not be reached at all, and the
/// status it refused with, where it answered one that is no success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The key of an `oci` source's table to look at.
    pub key: &'static str,
    /// Why it failed.
    pub why: String,
    /// Whether the registry could not be reached at all.
    pub unreachable: bool,
    /// The status the registry or its token service answered with, where
    /// it answered one that is no success.
    pub status: Option<u16>,
}

impl Failure {
    /// A failure at `key`, for `why`.
    #[must_use]
    pub fn at(key: &'static str, why: impl Into<String>) -> Self {
        Self {
            key,
            why: why.into(),
            unreachable: false,
            status: None,
        }
    }

    /// A failure at `key`, the registry having answered with `status`, for
    /// `why`.
    #[must_use]
    pub fn answered(key: &'static str, status: u16, why: impl Into<String>) -> Self {
        Self {
            status: Some(status),
            ..Self::at(key, why)
        }
    }

    /// A failure at `key`, the registry not reached, as `error` says.
    #[must_use]
    pub fn unreached(key: &'static str, error: impl std::fmt::Display) -> Self {
        Self {
            unreachable: true,
            ..Self::at(key, error.to_string())
        }
    }

    /// A failure at `key`, as `error` says.
    #[must_use]
    pub fn read(key: &'static str, error: &SourceError) -> Self {
        match error {
            SourceError::Answered { status, .. } => Self::answered(key, *status, error.to_string()),
            error => Self::at(key, error.to_string()),
        }
    }

    /// Whether the registry or its token service refused the credential
    /// asked with, or asked for one where none was given.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.key == REFUSED
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl ReadFailure for Failure {
    fn reached(&self) -> bool {
        !self.unreachable
    }

    fn status(&self) -> Option<u16> {
        self.status
    }
}

/// A config blob's answer, or the origin it was redirected to that the
/// source may not reach.
#[derive(Debug)]
pub enum Blob {
    /// The blob's answer.
    Read(Response),
    /// The origin, or a placeholder where the location names none, as the
    /// location itself may carry a signed credential.
    Redirected(String),
}

/// What a blob's redirected address, which may sign its own access, is
/// shown as.
const LOCATION: &str = "the blob's redirected address";

/// What a redirect to an address that is no web URL naming no user is
/// shown as, as its location may carry a signed credential.
const UNPARSED: &str = "an address that is not a web URL";

/// The statuses that redirect a blob.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

/// One poll's requests to a registry, answering its challenge once and
/// asking on with what it was given.
pub struct Session<'a> {
    reached: &'a Reached,
    http: &'a dyn DynHttp,
    scope: String,
    authorization: Option<SecretText>,
}

impl<'a> Session<'a> {
    /// Requests to `reached` through `http`, for a token of `scope` where
    /// the challenge names none.
    #[must_use]
    pub fn new(reached: &'a Reached, http: &'a dyn DynHttp, scope: String) -> Self {
        Self {
            reached,
            http,
            scope,
            authorization: None,
        }
    }

    /// A request for `path` under the registry.
    #[must_use]
    pub fn get(&self, path: &str) -> Request {
        herald_ports::request(
            Method::Get,
            SecretText::plain(format!("{}{path}", self.reached.registry)),
        )
        .at_most(self.reached.reading.parse)
        .identified(USER_AGENT)
    }

    /// The registry's answer to `request`, asked again with a credential
    /// where it challenges for one.
    ///
    /// # Errors
    ///
    /// When the registry or its token service cannot be reached, its
    /// challenge names a token service it may not trust, or it refuses the
    /// credential.
    pub async fn send(&mut self, request: Request) -> Result<Response, Failure> {
        let answer = self.sent(request.clone()).await?;
        let challenge = (answer.status == status::UNAUTHORIZED)
            .then(|| {
                answer
                    .headers
                    .get("www-authenticate")
                    .and_then(|header| wire::challenge(&header.expose()))
            })
            .flatten();
        let Some(challenge) = challenge else {
            return Ok(answer);
        };
        self.authorization = Some(self.authorized(challenge).await?);
        let answer = self.sent(request).await?;
        if answer.refuses_credential() {
            return Err(Failure::answered(
                REFUSED,
                answer.status,
                format!(
                    "the registry answered {} with the credential its challenge asked for; give a username and token that may read {}",
                    answer.status, self.scope
                ),
            ));
        }
        Ok(answer)
    }

    async fn sent(&self, request: Request) -> Result<Response, Failure> {
        let request = match &self.authorization {
            Some(authorization) => request.replacing("Authorization", authorization.clone()),
            None => request,
        };
        self.http
            .answer(request)
            .await
            .map_err(|error| Failure::unreached("registry", error))
    }

    /// The credential `challenge` asks for.
    async fn authorized(&self, challenge: Challenge) -> Result<SecretText, Failure> {
        let Challenge::Bearer {
            realm,
            service,
            scope,
        } = challenge
        else {
            return self.basic().ok_or_else(|| {
                Failure::at(
                    REFUSED,
                    "the registry asks for a username and password; give username and token",
                )
            });
        };
        let origin = origin_of(&realm);
        let trusted = origin.as_ref().is_some_and(|origin| {
            *origin == self.reached.origin || Some(origin) == self.reached.auth.as_ref()
        });
        let Some(origin) = origin.clone().filter(|_| trusted) else {
            let shown = origin.unwrap_or_else(|| UNPARSED.to_owned());
            return Err(Failure::at(
                "auth",
                format!(
                    "the registry sends its tokens from {shown}, which is neither its own origin nor auth's; set auth to that service's base URL where it is the registry's own"
                ),
            ));
        };
        let mut query = Vec::new();
        query.extend(service.map(|service| format!("service={}", unreserved(&service))));
        query.push(format!(
            "scope={}",
            unreserved(scope.as_deref().unwrap_or(&self.scope))
        ));
        let separator = if realm.contains('?') { '&' } else { '?' };
        let mut request = herald_ports::request(
            Method::Get,
            SecretText::plain(format!("{realm}{separator}{}", query.join("&"))),
        )
        .at_most(wire::TOKEN_ANSWER)
        .identified(USER_AGENT);
        if let Some(basic) = self.basic() {
            request = request.header("Authorization", basic);
        }
        let answer = self
            .http
            .answer(request)
            .await
            .map_err(|error| Failure::unreached("auth", error))?;
        if !answer.succeeded() {
            let key = if answer.refuses_credential() {
                REFUSED
            } else {
                "auth"
            };
            return Err(Failure::answered(
                key,
                answer.status,
                format!(
                    "the token service at {origin} answered {}; check username and token",
                    answer.status
                ),
            ));
        }
        let token = wire::issued(answer.whole()).map_err(|error| Failure::read("auth", &error))?;
        let name = self.reached.credentials.as_ref().map_or_else(
            || wire::TOKEN.to_owned(),
            |(_, secret)| secret.name().unwrap_or_default().to_owned(),
        );
        Ok(SecretText::plain("Bearer ").and_secret(Secret::named(name, token)))
    }

    /// The credentials as HTTP Basic, where the source has them.
    fn basic(&self) -> Option<SecretText> {
        self.reached.credentials.as_ref().map(|(username, token)| {
            SecretText::plain("Basic ").and_secret(Secret::named_if(
                token.name(),
                herald_core::basic(username, token.expose()),
            ))
        })
    }

    /// The registry's answer to `request` for a blob, followed once where
    /// it redirects to an origin the source may reach, without the
    /// registry's credential.
    ///
    /// # Errors
    ///
    /// As [`Session::send`] fails, or where the redirect's origin cannot
    /// be reached.
    pub async fn blob(&mut self, request: Request) -> Result<Blob, Failure> {
        let answer = self.send(request).await?;
        if !REDIRECTS.contains(&answer.status) {
            return Ok(Blob::Read(answer));
        }
        let location = answer
            .headers
            .get("location")
            .map(|value| value.expose().to_string())
            .unwrap_or_default();
        let target = if location.starts_with('/') && !location.starts_with("//") {
            format!("{}{location}", self.reached.origin)
        } else {
            location
        };
        let request = herald_ports::request(
            Method::Get,
            SecretText::secret(Secret::named(LOCATION, target.clone())),
        )
        .at_most(self.reached.reading.parse)
        .identified(USER_AGENT);
        match origin_of(&target) {
            Some(origin) if origin == self.reached.origin => {
                self.send(request).await.map(Blob::Read)
            }
            Some(origin) if self.reached.blobs.contains(&origin) => self
                .http
                .answer(request)
                .await
                .map(Blob::Read)
                .map_err(|error| Failure::unreached("blobs", error)),
            origin => Ok(Blob::Redirected(
                origin.unwrap_or_else(|| UNPARSED.to_owned()),
            )),
        }
    }
}
