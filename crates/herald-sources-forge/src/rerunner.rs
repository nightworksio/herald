//! What applies a planned re-run on GitHub or GitLab: the operator's
//! sign-in by the forge's device flow, what their token may do and their
//! role on the repository, the job read right before the call, and the call
//! re-running that one job, made with the source's write credential alone
//! (ADR-0068); and the one approval a person signed in through a GitHub
//! App or a GitLab application of its own gives a pull request with their
//! own token (ADR-0098 decision 7, ADR-0109).

use std::collections::{BTreeMap, BTreeSet};

use herald_core::{Permission, Rerun};
use herald_kinds::{
    Called, Credential, Device, Granted, OpenPull, Polled, Rerunner, RunNow, SignIn, SignsIn,
    Unpolled,
};
use herald_ports::{Answered as _, Answering as _, Boxed, OperatorToken};
use lunarlight_forge::{
    Api, CheckState, Error, Flow, Job, JobQuery, Limits, Repository, State, run,
};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::Forge;
use crate::asked::{found, not_found, polled, refusing};
use crate::forge::{Token, authorized};
use crate::options::{read_only, unread};
use crate::queue::{PAGE, failed};

/// The header GitHub names an OAuth token's scopes in.
const GITHUB_SCOPES_HEADER: &str = "X-OAuth-Scopes";

/// The most pages of a listing read whole: a pipeline's jobs, to learn
/// whether one was retried, or the installations a GitHub App's user token
/// reaches, to learn what it may do.
const MOST_PAGES: usize = 10;

/// The one permission level an installation a GitHub App's user token
/// reaches may hold.
const READ: &str = "read";

/// The permissions, each with its level, that the App a person approves
/// through holds, and no other.
const APPROVING: [(&str, &str); 2] = [("metadata", "read"), ("pull_requests", "write")];

/// What the operator is told where the code expired.
pub const EXPIRED: &str = "the code expired before the sign-in finished; run the command again";

/// What the operator is told where they declined the sign-in.
pub const DENIED: &str = "the sign-in was declined at the forge, so nothing was re-run";

/// What the operator is told where the forge ended the sign-in otherwise.
pub const ENDED: &str = "the forge ended the sign-in without a token; check sign_in.client_id and that the application has the device flow turned on";

/// What the operator is told where a run's or a job's id is not a number.
pub const UNNUMBERED: &str = "a run's or a job's id is a number, so it is not asked for";

/// What the operator is told where a pipeline holds more jobs than herald
/// reads.
pub const UNCOUNTED: &str = "the pipeline holds more jobs than herald reads, so whether this job was retried is unknown and herald leaves it";

/// The documented prefix of a GitHub OAuth application's token.
pub const GITHUB_OAUTH_TOKEN: &str = "gho_";

/// The documented prefix of a GitHub App's user token.
pub const GITHUB_APP_USER_TOKEN: &str = "ghu_";

/// What a GitHub token an operator signs in with is, by its documented
/// prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GithubToken {
    /// An OAuth application's: the scopes GitHub names decide.
    OAuth,
    /// A GitHub App's user token: the installations it reaches decide.
    AppUser,
}

/// Each GitHub token an operator may sign in with, by its prefix.
const GITHUB_TOKENS: [(&str, GithubToken); 2] = [
    (GITHUB_OAUTH_TOKEN, GithubToken::OAuth),
    (GITHUB_APP_USER_TOKEN, GithubToken::AppUser),
];

/// What the operator is told where GitHub named no scopes for their OAuth
/// application's token.
pub const UNSCOPED: &str = "GitHub named no scopes for the operator's OAuth token, so what it may do is unknown and herald signs nobody in with it";

/// What the operator is told where the installations or the App their
/// GitHub App's user token reaches could not be read whole.
pub const UNINSTALLED: &str = "the installations and the App the operator's GitHub App token reaches could not be read whole, so what it may do is unknown and herald signs nobody in with it";

/// What the operator is told where their token is neither an OAuth
/// application's nor a GitHub App's user token.
pub const UNKNOWN_TOKEN: &str = "the operator's token is neither an OAuth application's nor a GitHub App's user token, so herald signs nobody in with it";

/// What the operator is told where their GitHub App's user token reaches
/// no installation naming its App.
pub const UNNAMED_APP: &str = "the operator's GitHub App token reaches no installation naming its App, so the App's permissions cannot be read and herald signs nobody in with it; install the sign-in App on the repository's account";

/// What the operator is told where their token reaches an installation of
/// another App than the one they signed in through.
pub const FOREIGN_APP: &str = "the operator's token reaches an installation of another App than the client id it signed in through names, so it is not that App's user token and herald signs nobody in with it";

/// What the operator is told where their token reaches an installation of
/// the write App.
pub const WRITER_REACHED: &str = "the operator's token reaches an installation of the GitHub App the source writes as, so it is that App's user token; give sign_in the client id of an application that only reads";

/// What a person approving as themselves is told where their token is not
/// a GitHub App's user token.
pub const UNAPPROVING_TOKEN: &str = "approving as the person takes a user token of approve_sign_in's GitHub App, and this token is not one, so herald approves nothing with it";

/// What a person approving as themselves is told where GitHub's answer
/// named no expiry for their token.
pub const UNEXPIRING: &str = "GitHub named no expiry for the token, so the App that approves has user token expiry turned off and its token would last until revoked; turn on user token expiry in the App's settings";

/// What a person approving as themselves is told where GitLab's answer
/// named no expiry for their token.
pub const UNEXPIRING_GITLAB: &str = "GitLab named no expiry for the token, so it could last until revoked and herald approves nothing with it";

/// What a sign-in's token may do on the forge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// Read alone: an operator's, or a presser's whose step herald takes
    /// with a credential of its own (ADR-0068, ADR-0098 decision 4).
    Reads,
    /// Approve a pull request, its answer naming an expiry: a GitHub App's
    /// user token whose App holds `pull_requests: write` and
    /// `metadata: read` alone (ADR-0098 decision 7), or a GitLab token
    /// holding the `api` scope alone (ADR-0109).
    Approves,
}

/// The account GitHub says a token is of.
#[derive(Deserialize)]
struct User {
    login: Option<String>,
}

/// A GitHub or GitLab source's re-runs: its API, its read and write
/// credentials, and how an operator signs in.
#[derive(Debug)]
pub struct ForgeRerunner {
    /// The forge.
    pub forge: Forge,
    /// The REST API's base URL.
    pub api: String,
    /// The most of an answer read.
    pub parse: usize,
    /// What it reads with.
    pub read: Option<Token>,
    /// The write credential's name.
    pub credential: String,
    /// How an operator signs in, or why none can.
    pub signing: Result<SignIn, &'static str>,
    /// What the token signed in with may do.
    pub holds: Holds,
}

/// The answer to `request`, sent through `http`, read as `what` where it
/// succeeded.
async fn succeeded<T: DeserializeOwned>(
    (forge, http): (Forge, &dyn DynHttp),
    request: Request,
    (what, parse): (&'static str, usize),
) -> Result<T, Unpolled> {
    let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
    crate::limited::checked(forge, what, &answer)?;
    herald_wire::read(what, parse, answer.whole()).map_err(Unpolled::unreadable)
}

/// The id a run or a job is asked for by.
///
/// # Errors
///
/// Where `id` is no number.
pub(crate) fn id(id: &str) -> Result<u64, Unpolled> {
    id.parse()
        .ok()
        .filter(|_| id.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| Unpolled::Unreadable(UNNUMBERED.to_owned()))
}

impl ForgeRerunner {
    /// The sign-in, where an operator can sign in.
    fn sign_in(&self) -> Result<&SignIn, Unpolled> {
        self.signing
            .as_ref()
            .map_err(|reason| Unpolled::Unreadable((*reason).to_owned()))
    }

    /// The forge's API, asked with `token` through Lunarlight's client: an
    /// answer read no further than herald parses, and a listing no further
    /// than [`MOST_PAGES`] nor than a page whose next is outside the API.
    fn asked(&self, token: Option<&Token>) -> Result<Api, Error> {
        let limits = Limits::new()
            .answer(self.parse)
            .page(PAGE)
            .pages(MOST_PAGES)
            .stop_outside();
        crate::asked::at(self.forge, &self.api, token, limits)
    }

    /// `repository`, asked with `token` through Lunarlight's client.
    fn repository(&self, repository: &str, token: Option<&Token>) -> Result<Repository, Error> {
        self.asked(token)?.repository(repository)
    }

    /// A read of `url` with the source's read credential, read as `what`.
    async fn read<T: DeserializeOwned>(
        &self,
        api: &dyn DynHttp,
        url: String,
        what: &'static str,
    ) -> Result<T, Unpolled> {
        let request = self.request(Method::Get, url, self.read.as_ref());
        succeeded((self.forge, api), request, (what, self.parse)).await
    }

    /// How many times the jobs named `name` of the GitLab pipeline `run` of
    /// `repository` were retried, every page read.
    ///
    /// # Errors
    ///
    /// Where a page could not be read, or the pipeline holds more pages
    /// than herald reads.
    async fn retried(
        &self,
        api: &dyn DynHttp,
        (repository, run): (&Repository, u64),
        name: &str,
    ) -> Result<u64, Unpolled> {
        let jobs = found(
            api,
            "a pipeline's jobs",
            repository.jobs(run, &JobQuery::new().retried()),
        )
        .await?;
        if !jobs.whole() {
            return Err(Unpolled::Unreadable(UNCOUNTED.to_owned()));
        }
        let of_it = |job: &&Job| job.retried() && job.name() == name;
        Ok(jobs.items().iter().filter(of_it).count() as u64)
    }

    /// What a GitHub `token` is by its documented prefix, where it is one an
    /// operator may sign in with.
    fn github_token(token: &OperatorToken) -> Option<GithubToken> {
        let sent = token.sent();
        GITHUB_TOKENS
            .iter()
            .find(|(prefix, _)| sent.expose().starts_with(prefix))
            .map(|(_, kind)| *kind)
    }

    /// Why `permissions`, of an installation the token reaches or of the
    /// App it names as `what`, are more than the token may hold: any level
    /// but read where it reads, anything but [`APPROVING`] exactly where it
    /// approves.
    fn unheld(&self, permissions: &[(String, String)], what: &str) -> Option<String> {
        let permissions: BTreeMap<_, _> = permissions.iter().cloned().collect();
        match self.holds {
            Holds::Reads => permissions
                .iter()
                .find(|(_, level)| level.as_str() != READ)
                .map(|(permission, level)| {
                    format!(
                        "{what} holds {permission}: {level}, which can do more than read, so herald signs nobody in with it; give sign_in the client id of a GitHub App whose permissions only read, its account permissions among them"
                    )
                }),
            Holds::Approves => {
                let held = permissions
                    .iter()
                    .map(|(permission, level)| (permission.as_str(), level.as_str()));
                (!held.eq(APPROVING)).then(|| {
                    let named = permissions
                        .iter()
                        .map(|(permission, level)| format!("{permission}: {level}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "{what} holds {{{named}}}, not pull_requests: write and metadata: read alone, so herald approves nothing with the token; give approve_sign_in the client id of a GitHub App holding those two alone"
                    )
                })
            }
        }
    }

    /// What `asked` finds with the operator's token through `api`, `what`,
    /// or why the installations and the App could not be read whole.
    async fn reached<F, T>(
        api: &dyn DynHttp,
        what: &'static str,
        asked: Result<F, Error>,
    ) -> Result<T, Unpolled>
    where
        F: Flow<Error = Error, Output = Option<T>>,
    {
        found(api, what, asked).await.map_err(|unread| {
            let unpolled = Unpolled::from(unread);
            Unpolled::Unreadable(format!("{UNINSTALLED}: {}", unpolled.into_reason()))
        })
    }

    /// Every installation a GitHub App's user `token` reaches, asked
    /// through `api`, each page read: none may hold a permission but read,
    /// be of the write App `writer`, named by its id or client id, or name
    /// another client id than the sign-in's; then
    /// each App they name, read once by its slug, may hold no permission
    /// but read, its account permissions among them.
    ///
    /// # Errors
    ///
    /// Where an installation or an App holds more, an installation is the
    /// write App's or another App's, none names its App, or any of them
    /// could not be read.
    async fn installed(
        &self,
        api: &dyn DynHttp,
        token: &OperatorToken,
        writer: Option<&str>,
    ) -> Result<(), Unpolled> {
        let sign_in = self.sign_in()?;
        let token = Token::Named(token.sent());
        let asked = polled("the operator's GitHub App token", self.asked(Some(&token)))?;
        let what = "the installations the operator's token reaches";
        let installations = Self::reached(api, what, asked.user_installations()).await?;
        let mut slugs = BTreeSet::new();
        for installation in installations.items() {
            let what = "an installation the operator's token reaches";
            if let Some(why) = self.unheld(installation.permissions(), what) {
                return Err(Unpolled::Unreadable(why));
            }
            let id = installation.app().map(|id| id.to_string());
            let named = [id.as_deref(), installation.client_id()];
            if writer.is_some_and(|writer| named.contains(&Some(writer))) {
                return Err(Unpolled::Unreadable(WRITER_REACHED.to_owned()));
            }
            if installation
                .client_id()
                .is_some_and(|client_id| client_id != sign_in.client_id)
            {
                return Err(Unpolled::Unreadable(FOREIGN_APP.to_owned()));
            }
            match installation.slug() {
                Some(slug) if !slug.is_empty() => slugs.insert(slug.to_owned()),
                _ => return Err(Unpolled::Unreadable(UNNAMED_APP.to_owned())),
            };
        }
        if !installations.whole() {
            return Err(Unpolled::Unreadable(format!(
                "{UNINSTALLED}: they span more than {MOST_PAGES} pages"
            )));
        }
        if slugs.is_empty() {
            return Err(Unpolled::Unreadable(UNNAMED_APP.to_owned()));
        }
        for slug in &slugs {
            let what = "the App the operator's token is of";
            let app = Self::reached(api, what, asked.app(slug)).await?;
            let what = "the GitHub App the operator signed in through";
            if let Some(why) = self.unheld(app.permissions(), what) {
                return Err(Unpolled::Unreadable(why));
            }
        }
        Ok(())
    }

    /// The scopes GitHub names for the operator's `token` in the header of
    /// `user`, its answer naming them, once what the token is was found by
    /// its prefix: an OAuth application's token must carry the header; a
    /// GitHub App's user token must reach, through `api`, installations and
    /// an App that only read, read whole, none of the write App `writer`;
    /// any other token is refused, naming no part of it.
    ///
    /// # Errors
    ///
    /// Where the token is of neither kind, an OAuth token's scopes are not
    /// named, or an App's user token's installations or App hold more or
    /// could not be read whole.
    async fn github_scopes(
        &self,
        api: &dyn DynHttp,
        (token, user): (&OperatorToken, &Response),
        writer: Option<&str>,
    ) -> Result<Vec<String>, Unpolled> {
        let named = user
            .headers
            .get(GITHUB_SCOPES_HEADER)
            .map(|value| value.expose().to_string());
        match Self::github_token(token) {
            None => return Err(Unpolled::Unreadable(UNKNOWN_TOKEN.to_owned())),
            Some(GithubToken::OAuth) if self.holds == Holds::Approves => {
                return Err(Unpolled::Unreadable(UNAPPROVING_TOKEN.to_owned()));
            }
            Some(GithubToken::OAuth) if named.is_none() => {
                return Err(Unpolled::Unreadable(UNSCOPED.to_owned()));
            }
            Some(GithubToken::OAuth) => {}
            Some(GithubToken::AppUser) => self.installed(api, token, writer).await?,
        }
        Ok(named
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|scope| !scope.is_empty())
            .map(ToOwned::to_owned)
            .collect())
    }

    /// The login of the operator holding `token`, asked through `api`, once
    /// the scopes the forge says it holds were found to read alone: GitHub
    /// names an OAuth token's in a header of that answer and a GitHub App's
    /// user token is held to its installations and App
    /// ([`Self::github_scopes`]); GitLab names its token's on its token's
    /// page, asked through `web`.
    ///
    /// # Errors
    ///
    /// Where a scope, an installation or an App can do more than read, the
    /// token is the write App's or of no kind herald knows, or the forge
    /// could not be asked.
    async fn scoped(
        &self,
        (api, web): (&dyn DynHttp, &dyn DynHttp),
        token: &OperatorToken,
        writer: Option<&str>,
    ) -> Result<String, Unpolled> {
        let (login, held) = if self.forge == Forge::GitLab {
            let (_, login) = self.user_of(api, &token.sent()).await?;
            let held = self.token_scopes(web, token).await?;
            if self.holds == Holds::Approves {
                return Self::approving_scopes(&held).map(|()| login);
            }
            (login, held)
        } else {
            let what = "the signed-in operator";
            let url = format!("{}/user", self.api);
            let request = self.request(Method::Get, url, Some(&Token::Named(token.sent())));
            let user = api.answer(request).await.map_err(Unpolled::unreachable)?;
            crate::limited::checked(self.forge, what, &user)?;
            let held = self.github_scopes(api, (token, &user), writer).await?;
            let named: User =
                herald_wire::read(what, self.parse, user.whole()).map_err(Unpolled::unreadable)?;
            (named.login.unwrap_or_default(), held)
        };
        match unread(self.forge, held.iter().map(String::as_str)) {
            Some(scope) => Err(Unpolled::Unreadable(format!(
                "the operator's token holds the scope \"{scope}\", which can do more than read, so herald signs nobody in with it; give sign_in the client id of an application that asks for {} alone",
                read_only(self.forge).join(", ")
            ))),
            None => Ok(login),
        }
    }

    /// A request for `url` with `token`, as the forge is asked.
    fn request(&self, method: Method, url: String, token: Option<&Token>) -> Request {
        authorized(
            self.forge,
            Request::new(method, SecretText::plain(url)).at_most(self.parse),
            token,
        )
    }
}

impl ForgeRerunner {
    /// Why an approving `token` the forge named no expiry for is refused,
    /// once it is revoked where the forge lets a public client revoke it,
    /// and why it was not where that failed.
    async fn unexpiring(&self, web: &dyn DynHttp, token: &OperatorToken) -> String {
        let why = match self.forge {
            Forge::GitLab => UNEXPIRING_GITLAB,
            Forge::GitHub | Forge::Forgejo => UNEXPIRING,
        };
        match self.revoked(web, token).await {
            Ok(_) => why.to_owned(),
            Err(unrevoked) => format!(
                "{why}; herald could not revoke it: {}",
                unrevoked.into_reason()
            ),
        }
    }
}

impl SignsIn for ForgeRerunner {
    fn signing(&self) -> Result<&SignIn, &'static str> {
        self.signing.as_ref().map_err(|reason| *reason)
    }

    fn device<'a>(&'a self, web: &'a dyn DynHttp) -> Boxed<'a, Result<Device, Unpolled>> {
        Box::pin(self.coded(web))
    }

    fn polled<'a>(
        &'a self,
        web: &'a dyn DynHttp,
        device: &'a Device,
    ) -> Boxed<'a, Result<Polled, Unpolled>> {
        Box::pin(self.waited(web, device))
    }

    fn operator<'a>(
        &'a self,
        (api, web): (&'a dyn DynHttp, &'a dyn DynHttp),
        token: &'a OperatorToken,
        writer: Option<&'a str>,
    ) -> Boxed<'a, Result<String, Unpolled>> {
        Box::pin(async move {
            let login = self.scoped((api, web), token, writer).await?;
            Some(login)
                .filter(|login| !login.is_empty())
                .ok_or_else(|| {
                    Unpolled::Unreadable("the forge named no login for the operator".to_owned())
                })
        })
    }

    fn revoked<'a>(
        &'a self,
        web: &'a dyn DynHttp,
        token: &'a OperatorToken,
    ) -> Boxed<'a, Result<bool, Unpolled>> {
        Box::pin(self.taken_back(web, token))
    }

    fn granted<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a OperatorToken,
        (repository, least): (&'a str, Permission),
    ) -> Boxed<'a, Result<Granted, Unpolled>> {
        Box::pin(async move {
            self.held_on(api, token, repository)
                .await?
                .map(|level| role::granted(level, least))
                .ok_or_else(|| Unpolled::unread(not_found(role::WHAT)))
        })
    }

    fn head<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        (repository, number): (&'a str, u64),
    ) -> Boxed<'a, Result<Option<OpenPull>, Unpolled>> {
        Box::pin(async move {
            let asked = self
                .repository(repository, self.read.as_ref())
                .and_then(|repository| repository.pull(number));
            let pull = found(api, "a pull request's head", asked).await?;
            let open = pull.state() == State::Open && !pull.locked();
            Ok(pull.head_sha().filter(|_| open).map(|head| OpenPull {
                head: head.to_owned(),
                author: pull.author().map(|author| author.login().to_owned()),
            }))
        })
    }
}

impl Rerunner for ForgeRerunner {
    fn credential(&self) -> &str {
        &self.credential
    }

    fn api(&self) -> &str {
        &self.api
    }

    fn run<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        (repository, rerun): (&'a str, &'a Rerun),
    ) -> Boxed<'a, Result<RunNow, Unpolled>> {
        Box::pin(async move {
            let (run, job) = (id(&rerun.run)?, id(&rerun.job)?);
            let repository = polled("a job", self.repository(repository, self.read.as_ref()))?;
            let of_it = found(api, "a job", repository.job(job)).await?;
            if of_it.run() != Some(run) {
                return Err(Unpolled::Unreadable(format!(
                    "the job {job} is not of the run {run} the plan named, so nothing is re-run"
                )));
            }
            let head = of_it.sha().unwrap_or_default().to_owned();
            if self.forge == Forge::GitLab {
                return Ok(RunNow {
                    reruns: self.retried(api, (&repository, run), of_it.name()).await?,
                    head,
                    failed: of_it.said() == "failed",
                });
            }
            let attempts = found(api, "a run", repository.run(run)).await?;
            Ok(RunNow {
                head,
                failed: of_it.state() == CheckState::Failed && failed(of_it.said()),
                reruns: attempts.attempt().unwrap_or(1).saturating_sub(1),
            })
        })
    }

    fn rerun<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        credential: Credential,
        (repository, rerun): (&'a str, &'a Rerun),
    ) -> Boxed<'a, Result<Called, Unpolled>> {
        Box::pin(async move {
            let credential = Token::of(credential);
            let job = id(&rerun.job)?;
            let asked = self
                .repository(repository, Some(&credential))
                .and_then(|repository| repository.rerun_job(job));
            Ok(match run(polled("the job", asked)?, write).await {
                Ok(()) => Called::Took,
                Err(error) => error
                    .status()
                    .filter(|status| refusing(*status))
                    .map_or(Called::Lost, Called::Refused),
            })
        })
    }
}

mod approving;
mod herald;
mod role;
mod signing;
mod stored;
mod viewing;

pub use herald::HeraldApprover;
pub use stored::StoredApprover;

#[cfg(test)]
mod tests;
