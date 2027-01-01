use std::sync::Arc;

use herald_core::itself::USER_AGENT;
use herald_core::{Address, Validators, unreserved};
use herald_core::{media, status};
use herald_kinds::{Credential, Minted, Unpolled};
use herald_ports::Asking as _;
use herald_wire::Reading;
use lunarlight_forge::{Error, Limits, ReadRaw, Tagging};
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_webhook::{Scheme, vendors};
use serde::Deserialize;

use crate::asked::{at, polled};
use crate::options::SourceOptions;
use crate::{forgejo, github, gitlab};

/// Why a GitLab webhook may go unserved (ADR-0007).
const UNSIGNED: &str = "GitLab signs a webhook only with a signing token, which an older self-managed instance does not offer; where it cannot sign, remove webhook and let herald poll the project.";

/// A forge whose releases herald announces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forge {
    /// GitHub, or a GitHub Enterprise Server.
    GitHub,
    /// GitLab.com, or a self-managed GitLab.
    GitLab,
    /// Forgejo or Gitea, such as Codeberg.
    Forgejo,
}

/// The most names a GitLab project's path holds: its top group, 20
/// subgroups and its own name.
const GITLAB_DEPTH: usize = 22;

/// How a forge's API is asked, and what each of its answers is called in
/// an error.
pub(crate) struct Api {
    /// The base URL of its public instance.
    pub(crate) url: &'static str,
    /// The query parameter that sizes a page.
    pub(crate) page: &'static str,
    pub(crate) event: &'static str,
    pub(crate) repository: &'static str,
    pub(crate) releases: &'static str,
    pub(crate) release: &'static str,
    pub(crate) tags: &'static str,
    pub(crate) tag: &'static str,
    /// What its listing of an owner's repositories is called.
    pub(crate) listing: &'static str,
    /// What a file it serves raw is called.
    pub(crate) file: &'static str,
    /// What its listing of packages is called.
    pub(crate) packages: &'static str,
    /// What its listing of a package's versions is called.
    pub(crate) versions: &'static str,
    /// The page size an owner's listing asks for where `listed_page` is
    /// absent.
    pub(crate) listed_page: std::num::NonZeroUsize,
}

/// Why a webhook delivery of a repository the owner source does not take
/// announces nothing.
pub(crate) const UNSELECTED: &str = "the repository is not one the source takes";
/// A repository, as its forge names it: its numeric id outlives a rename.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Repository {
    /// The numeric id.
    pub id: u64,
    /// The name, without its owner.
    pub name: String,
    /// Its web page, where the forge names it.
    #[serde(default, rename = "html_url", alias = "web_url")]
    pub page: Option<String>,
}

/// The token a request carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A token the config names.
    Named(Secret<String>),
    /// The CI run's own token, such as `GITHUB_TOKEN` or GitLab's
    /// `CI_JOB_TOKEN`.
    Run(Secret<String>),
    /// A GitHub App's installation token, refreshed before each round, and
    /// none where its minting failed (ADR-0041).
    Minted(Arc<Minted>),
}

impl Token {
    /// What `credential` reads with.
    #[must_use]
    pub fn of(credential: Credential) -> Self {
        match credential {
            Credential::Named(secret) => Self::Named(secret),
            Credential::Minted(minted) => Self::Minted(minted),
        }
    }

    /// What a request through Lunarlight's client carries, where it holds a
    /// secret now.
    pub(crate) fn carried(&self) -> Option<lunarlight_forge::Token> {
        let secret = self.held()?;
        Some(match self {
            Self::Run(_) => lunarlight_forge::Token::Job(secret),
            Self::Named(_) | Self::Minted(_) => lunarlight_forge::Token::Access(secret),
        })
    }

    /// The secret it reads with now, where it holds one.
    pub(crate) fn held(&self) -> Option<Secret<String>> {
        match self {
            Self::Named(secret) | Self::Run(secret) => Some(secret.clone()),
            Self::Minted(minted) => minted.current(),
        }
    }
}

/// One repository on one forge, whose releases are asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    forge: Forge,
    api: String,
    repository: String,
    reading: Reading,
}

impl Forge {
    /// Who signs its webhooks, and how.
    #[must_use]
    pub const fn scheme(self) -> Scheme<'static> {
        match self {
            Self::GitHub => vendors::GITHUB,
            Self::GitLab => vendors::GITLAB,
            Self::Forgejo => vendors::FORGEJO_GITEA,
        }
    }

    /// What a webhook from the forge leaves to it, where anything.
    #[must_use]
    pub const fn unsigned(self) -> Option<&'static str> {
        match self {
            Self::GitLab => Some(UNSIGNED),
            Self::GitHub | Self::Forgejo => None,
        }
    }

    /// How many names a repository's path holds on the forge.
    #[must_use]
    pub const fn names(self) -> std::ops::RangeInclusive<usize> {
        match self {
            Self::GitHub | Self::Forgejo => 2..=2,
            Self::GitLab => 2..=GITLAB_DEPTH,
        }
    }

    /// How many names an owner's path holds on the forge: a GitLab group's
    /// holds its top group and up to 20 subgroups.
    #[must_use]
    pub const fn owners(self) -> std::ops::RangeInclusive<usize> {
        match self {
            Self::GitHub | Self::Forgejo => 1..=1,
            Self::GitLab => 1..=GITLAB_DEPTH - 1,
        }
    }

    /// How an owner is written on the forge.
    #[must_use]
    pub const fn owner_shape(self) -> &'static str {
        match self {
            Self::GitHub | Self::Forgejo => "an organization's or a user's name",
            Self::GitLab => "a group's full path, such as group/subgroup, or a user's name",
        }
    }

    /// How a repository is written on the forge.
    #[must_use]
    pub const fn shape(self) -> &'static str {
        match self {
            Self::GitHub | Self::Forgejo => "owner/name",
            Self::GitLab => "the project's full path, such as group/subgroup/name",
        }
    }

    /// Every forge.
    pub const ALL: [Self; 3] = [Self::GitHub, Self::GitLab, Self::Forgejo];

    /// Its name, as a source's `kind` in `herald.toml` writes it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
            Self::Forgejo => "forgejo",
        }
    }

    pub(crate) const fn api(self) -> &'static Api {
        match self {
            Self::GitHub => &github::API,
            Self::GitLab => &gitlab::API,
            Self::Forgejo => &forgejo::API,
        }
    }

    /// Whether the repositories of `owner`, with its subgroups' where
    /// `subgroups` says so on GitLab, include those `holder` holds.
    pub(crate) fn holds(self, (owner, subgroups): (&str, bool), holder: &str) -> bool {
        let (holder, lowered) = (holder.to_ascii_lowercase(), owner.to_ascii_lowercase());
        holder == lowered
            || (subgroups && self == Self::GitLab && holder.starts_with(&format!("{lowered}/")))
    }

    /// Whether the forge's answer to a listing says nothing changed since the
    /// cursor's validators.
    #[must_use]
    pub fn unchanged(response: &Response) -> bool {
        response.status == status::NOT_MODIFIED
    }
}

pub(crate) use herald_wire::validators;

/// `request` to `forge`, as the forge is asked: with the headers it reads,
/// and carrying `token` where there is one.
pub(crate) fn authorized(forge: Forge, request: Request, token: Option<&Token>) -> Request {
    let request = match forge {
        Forge::GitHub => herald_wire::github::headed(request),
        Forge::GitLab | Forge::Forgejo => request.accepting(media::JSON).identified(USER_AGENT),
    };
    let current;
    let token = match token {
        Some(Token::Minted(minted)) => {
            current = minted.current().map(Token::Named);
            current.as_ref()
        }
        token => token,
    };
    match (forge, token) {
        (_, None | Some(Token::Minted(_))) => request,
        (Forge::GitLab, Some(Token::Run(token))) => {
            request.header("JOB-TOKEN", SecretText::secret(token.clone()))
        }
        (Forge::Forgejo, Some(Token::Named(token) | Token::Run(token))) => {
            herald_wire::forgejo::authorized(request, token.clone())
        }
        (Forge::GitHub | Forge::GitLab, Some(Token::Named(token) | Token::Run(token))) => {
            request.bearing(token.clone())
        }
    }
}

/// The API base URL `options` give on `forge`, without a trailing `/`.
pub(crate) fn api_of(forge: Forge, options: &SourceOptions) -> String {
    options
        .api
        .as_deref()
        .unwrap_or(forge.api().url)
        .trim_end_matches('/')
        .to_owned()
}

/// The host a forge's repositories are named on, from its API's base URL
/// `api`: without the `api.` label GitHub's and a GHE.com tenant's API
/// carry.
pub(crate) fn host_of(forge: Forge, api: &str) -> String {
    let authority = Address::parse(api)
        .as_ref()
        .map(Address::authority)
        .unwrap_or_default();
    match forge {
        Forge::GitHub => authority
            .strip_prefix("api.")
            .unwrap_or(&authority)
            .to_owned(),
        Forge::GitLab | Forge::Forgejo => authority,
    }
}

/// `path`, each of its `/`-separated parts escaped.
pub(crate) fn segments(path: &str) -> String {
    path.split('/')
        .map(unreserved)
        .collect::<Vec<_>>()
        .join("/")
}

/// What a request names the repository it asks of.
pub(crate) const REPOSITORY: &str = "repository's path";
/// What a request names the owner it asks of.
pub(crate) const OWNER: &str = "owner";

/// `text` as one segment of a URL's path, `/` encoded too, as the `what`
/// a request names; or why it names nothing (ADR-0067).
///
/// # Errors
///
/// Where it is empty, `.` or `..`.
pub(crate) fn whole(text: &str, what: &str) -> Result<String, Unpolled> {
    herald_core::segment(text).ok_or_else(|| {
        Unpolled::Unreadable(format!(
            "the {what} \"{text}\" is empty or a dot segment, or holds one, which names nothing in a URL path, so it is not asked for"
        ))
    })
}

/// `path`, each of its `/`-separated parts through the one segment
/// encoder, as the `what` a request names; or why it names nothing
/// (ADR-0067).
///
/// # Errors
///
/// Where a part is empty, `.` or `..`.
pub(crate) fn named(path: &str, what: &str) -> Result<String, Unpolled> {
    path.split('/')
        .map(|part| whole(part, what))
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join("/"))
}

/// The base URL of an [`Origin`]'s repository, made only by
/// [`Origin::checked`] once its path is checked.
pub(crate) struct Checked<'o> {
    origin: &'o Origin,
    base: String,
}

impl Checked<'_> {
    /// The request for `path` under the repository, carrying `token`.
    pub(crate) fn get(&self, path: &str, token: Option<&Token>) -> Request {
        let request = Request::new(
            Method::Get,
            SecretText::plain(format!("{}{path}", self.base)),
        )
        .at_most(self.origin.reading.parse);
        authorized(self.origin.forge, request, token)
    }
}

impl Origin {
    /// `repository` on `forge`, asked as `options` say.
    #[must_use]
    pub fn new(forge: Forge, options: &SourceOptions, repository: &str) -> Self {
        Self {
            forge,
            api: api_of(forge, options),
            repository: repository.to_owned(),
            reading: options.reading(forge),
        }
    }

    /// The host its repositories are named on.
    #[must_use]
    pub fn host(&self) -> String {
        host_of(self.forge, &self.api)
    }

    /// How a poll of it reads.
    #[must_use]
    pub const fn reading(&self) -> Reading {
        self.reading
    }

    /// The forge.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.forge
    }

    /// The repository's full path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.repository
    }

    /// The base URL of everything it asks.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// The request for `path` under the repository, carrying `token`, the
    /// repository's path through the one segment encoder.
    ///
    /// # Errors
    ///
    /// Where a part of the repository's path is empty, `.` or `..`, which
    /// would reach another path of the API (ADR-0067).
    pub(crate) fn get(&self, path: &str, token: Option<&Token>) -> Result<Request, Unpolled> {
        Ok(self.checked()?.get(path, token))
    }

    /// The base URL of the repository, its path through the one segment
    /// encoder, from which each request under it is made with no check
    /// left to fail.
    ///
    /// # Errors
    ///
    /// Where a part of the repository's path is empty, `.` or `..`, which
    /// would reach another path of the API (ADR-0067).
    pub(crate) fn checked(&self) -> Result<Checked<'_>, Unpolled> {
        let repository = named(&self.repository, REPOSITORY)?;
        let base = match self.forge {
            Forge::GitHub | Forge::Forgejo => format!("{}/repos/{repository}", self.api),
            Forge::GitLab => gitlab::project(&self.api, &self.repository),
        };
        Ok(Checked { origin: self, base })
    }

    /// The request for `path` under the API's base URL, carrying `token`.
    pub(crate) fn rooted(&self, path: &str, token: Option<&Token>) -> Request {
        let request = Request::new(
            Method::Get,
            SecretText::plain(format!("{}{path}", self.api)),
        )
        .at_most(self.reading.parse);
        authorized(self.forge, request, token)
    }

    /// The request for the newest tags, conditional on `validators` where
    /// there are any.
    ///
    /// # Errors
    ///
    /// Where the repository's path names nothing in a URL path.
    pub fn tags_request(
        &self,
        validators: Option<&Validators>,
        token: Option<&Token>,
    ) -> Result<Request, Unpolled> {
        Ok(self.get(&self.tags_path(), token)?.conditional(
            validators.and_then(|validators| validators.etag.as_deref()),
            validators.and_then(|validators| validators.last_modified.as_deref()),
        ))
    }

    /// The path, under the repository, of its newest tags.
    pub(crate) fn tags_path(&self) -> String {
        let page = self.forge.api().page;
        match self.forge {
            Forge::GitLab => format!(
                "/repository/tags?order_by=updated&sort=desc&{page}={}",
                self.reading.page
            ),
            Forge::GitHub | Forge::Forgejo => format!("/tags?{page}={}", self.reading.page),
        }
    }

    /// The read of the file at `path` on `reference`, or on the default
    /// branch, with `token`, no further than `most` bytes.
    ///
    /// # Errors
    ///
    /// Where the path, the reference or the repository's path names nothing
    /// in a URL path (ADR-0067).
    pub(crate) fn raw(
        &self,
        (path, reference): (&str, Option<&str>),
        token: Option<&Token>,
        most: usize,
    ) -> Result<ReadRaw, Error> {
        self.asked(token, most)?.raw(path, reference)
    }

    /// The read of the tag `name` with `token`: its commit, and what an
    /// annotated one says of itself.
    ///
    /// # Errors
    ///
    /// Where the tag or the repository's path names nothing in a URL path.
    pub(crate) fn tag(&self, name: &str, token: Option<&Token>) -> Result<Tagging, Error> {
        self.asked(token, self.reading.parse)?.tag(name)
    }

    /// The repository, asked with `token` through Lunarlight's client, each
    /// answer read no further than `most` bytes, and a listing no further
    /// than a page whose next is outside the API.
    pub(crate) fn asked(
        &self,
        token: Option<&Token>,
        most: usize,
    ) -> Result<lunarlight_forge::Repository, Error> {
        let limits = Limits::new()
            .answer(most)
            .page(self.reading.page)
            .stop_outside();
        self.within(token, limits)
    }

    /// The repository, asked with `token` through Lunarlight's client within
    /// `limits`.
    pub(crate) fn within(
        &self,
        token: Option<&Token>,
        limits: Limits,
    ) -> Result<lunarlight_forge::Repository, Error> {
        self.reached(token, limits)?.repository(&self.repository)
    }

    /// Its forge's API, asked with `token` through Lunarlight's client within
    /// `limits`.
    pub(crate) fn reached(
        &self,
        token: Option<&Token>,
        limits: Limits,
    ) -> Result<lunarlight_forge::Api, Error> {
        at(self.forge, &self.api, token, limits)
    }

    /// What a listing read no further than its first page of `size` items is
    /// read within, wherever its next page is.
    pub(crate) fn one_page(&self, size: usize) -> Limits {
        Limits::new()
            .answer(self.reading.parse)
            .page(size)
            .items(usize::MAX)
            .pages(1)
            .stop_outside()
    }

    /// The repository, asked with `token` through Lunarlight's client, each
    /// listing of it read no further than its first page of `size` items.
    ///
    /// # Errors
    ///
    /// Where its path names nothing in a URL path (ADR-0067), or its API
    /// cannot be asked.
    pub(crate) fn paged(
        &self,
        token: Option<&Token>,
        size: usize,
    ) -> Result<lunarlight_forge::Repository, Unpolled> {
        self.checked()?;
        polled("the repository", self.within(token, self.one_page(size)))
    }

    /// The repository, written to with `token` through Lunarlight's client,
    /// its forge's GraphQL API asked at `graphql`.
    pub(crate) fn written(
        &self,
        token: &Token,
        graphql: &str,
    ) -> Result<lunarlight_forge::Repository, Error> {
        let limits = Limits::new().answer(self.reading.parse);
        at(self.forge, &self.api, Some(token), limits)?
            .graphql_at(graphql)?
            .repository(&self.repository)
    }
}

#[cfg(test)]
mod tests;
