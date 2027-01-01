use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use herald_core::status;
use herald_ports::{Boxed, StoreError};
use herald_records::{Blob, RecordBackend, RecordStore, Wrote};
use herald_wire::github::{self, GITHUB};
use herald_wire::{SourceError, github_app};
use jiff::Timestamp;
use lunarlight_forge::{
    Error, Kind, Limits, Listed, MOST_NAME, Repository, Variable, VariableOptions,
};
use lunarlight_http::{Flow, Http, Request, Response, Step, run};
use lunarlight_secret::Secret;

use crate::lock::{LockLease, LockPatience};
use crate::name;

/// What the store reads GitHub's answers as.
const VARIABLES: &str = "the repository's variables";

/// The most variables GitHub keeps in one repository.
const MOST_VARIABLES: u64 = 500;

/// Why a listing of the variables that was cut short names no records.
const CUT: &str =
    "GitHub listed more variables than a repository keeps, so not every record was read";

/// What frees room where the repository holds as many variables as GitHub
/// keeps.
const FULL: &str = "lower [store] keep_ledger and the other keeps, or keep herald's records in a store that holds more";

/// Where the records are kept: a repository's Actions variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoVariables {
    api: String,
    repository: String,
    lease: LockLease,
    patience: LockPatience,
}

/// What mints a token that may write the variables, good for minutes yet,
/// each time it is asked (ADR-0118).
pub type Mint<'a> = Arc<dyn Fn() -> Boxed<'a, Result<Secret<String>, String>> + Send + Sync + 'a>;

/// What the store writes the variables with.
#[derive(Clone)]
pub enum Writer<'a> {
    /// A token the config names.
    Token(Secret<String>),
    /// A token of a GitHub App, minted as the store writes (ADR-0118).
    Minted(Mint<'a>),
}

impl fmt::Debug for Writer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Token(token) => f.debug_tuple("Token").field(token).finish(),
            Self::Minted(_) => f.write_str("Minted"),
        }
    }
}

impl Writer<'_> {
    /// The token a request carries now.
    async fn token(&self) -> Result<Secret<String>, StoreError> {
        match self {
            Self::Token(token) => Ok(token.clone()),
            Self::Minted(mint) => (**mint)().await.map_err(StoreError::unavailable),
        }
    }
}

impl RepoVariables {
    /// The variables of `repository` (`owner/name`), reached at `api` or
    /// GitHub's own API.
    #[must_use]
    pub fn new(repository: &str, api: Option<&str>) -> Self {
        Self {
            api: github::api(api),
            repository: repository.to_owned(),
            lease: LockLease::DEFAULT,
            patience: LockPatience::DEFAULT,
        }
    }

    /// The variables, their lock held for `lease` and taken as abandoned
    /// with no time to judge it by once found held `patience` times.
    #[must_use]
    pub fn locked(self, lease: LockLease, patience: LockPatience) -> Self {
        Self {
            lease,
            patience,
            ..self
        }
    }

    /// The base URL of the API it reaches.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// The store kept in the variables, reached through `http` with what
    /// `writer` gives, taking its lock as `holder`, a value no other run
    /// takes it as.
    #[must_use]
    pub fn store<H: Http>(
        self,
        http: H,
        holder: impl Into<String>,
        writer: Writer<'_>,
    ) -> RepoVariablesStore<'_, H> {
        RecordStore::new(VariableRecords {
            variables: self,
            http,
            holder: holder.into(),
            writer,
            sighted: Arc::default(),
        })
    }
}

/// [`RepoVariables`] reached through `Http`: where a [`RepoVariablesStore`]
/// keeps its records.
#[derive(Debug, Clone)]
pub struct VariableRecords<'a, H> {
    variables: RepoVariables,
    http: H,
    holder: String,
    writer: Writer<'a>,
    sighted: Arc<Mutex<Option<(Variable, usize)>>>,
}

/// What the lock is found to be.
enum Lock {
    /// No run holds it.
    Free,
    /// Another run holds it.
    Held,
    /// It is held past its lease, as it was read.
    Abandoned(Variable),
}

/// The store [`RepoVariables`] keep.
pub type RepoVariablesStore<'a, H> = RecordStore<VariableRecords<'a, H>>;

/// The flow `F`, found with the time GitHub's last answer was sent at.
struct Dated<F>(F);

impl<F: Flow> Flow for Dated<F> {
    type Output = (F::Output, Option<Timestamp>);
    type Error = F::Error;

    fn start(&mut self) -> Request {
        self.0.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Self::Error> {
        let date = response.date();
        Ok(match self.0.answer(response)? {
            Step::Done(found) => Step::Done((found, date)),
            Step::Send(request) => Step::Send(request),
        })
    }
}

/// Lunarlight's `error` of asking GitHub for `what`, as the store says it.
fn told(what: &str, error: &Error) -> StoreError {
    if let Some(unanswered) = error.unanswered_by() {
        return StoreError::unavailable(unanswered);
    }
    match (error.reason(), error.status()) {
        (Kind::RateLimited, Some(status)) => StoreError::unavailable(format_args!(
            "{GITHUB} answered {status}: its rate limit was reached"
        )),
        (_, Some(status::FORBIDDEN)) => StoreError::unavailable(
            "GitHub answered 403: the token cannot write the repository's variables; give the store a token with the Variables permission, or its App Variables: write on the repository",
        ),
        (_, Some(status)) => StoreError::answered(GITHUB, status),
        (Kind::Malformed, None) => StoreError::unreadable(what, error.reason()),
        (_, None) => StoreError::unavailable(SourceError::of_forge(VARIABLES, error)),
    }
}

/// What `variable` holds.
///
/// # Errors
///
/// Where GitHub shows no value of it.
fn held(variable: &Variable) -> Result<&str, StoreError> {
    variable
        .value()
        .ok_or_else(|| StoreError::unreadable(variable.name(), "it is shown without its value"))
}

impl<H: Http> VariableRecords<'_, H> {
    /// The repository, asked with what the writer gives now, a listing of
    /// it read within `limits`.
    async fn repository(&self, limits: Limits) -> Result<Repository, StoreError> {
        let variables = &self.variables;
        let token = self.writer.token().await?;
        github_app::reached(&variables.api, &token)
            .and_then(|api| api.limits(limits).repository(&variables.repository))
            .map_err(|error| told(VARIABLES, &error))
    }

    /// What the flow `ask` makes of the repository finds, or why GitHub
    /// did not answer with it.
    async fn asked<F: Flow<Error = Error>>(
        &self,
        ask: impl FnOnce(&Repository) -> Result<F, Error>,
    ) -> Result<Result<F::Output, Error>, StoreError> {
        let repository = self.repository(Limits::new()).await?;
        Ok(async { run(ask(&repository)?, &self.http).await }.await)
    }

    /// The variable `name`, where there is one, with the time GitHub's
    /// answer was sent at.
    async fn variable(
        &self,
        name: &str,
    ) -> Result<(Option<Variable>, Option<Timestamp>), StoreError> {
        self.asked(|repository| repository.variable(name).map(Dated))
            .await?
            .map_err(|error| told(name, &error))
    }

    /// The repository's variables, a listing of them read within `limits`.
    async fn listed(&self, limits: Limits) -> Result<Listed<Variable>, StoreError> {
        run(self.repository(limits).await?.variables(), &self.http)
            .await
            .map_err(|error| told(VARIABLES, &error))?
            .ok_or_else(|| StoreError::answered(GITHUB, status::NOT_FOUND))
    }

    /// Whether the repository holds as many variables as GitHub keeps in
    /// one.
    async fn full(&self) -> Result<bool, StoreError> {
        let first = self.listed(Limits::new().pages(1)).await?;
        Ok(first.total().is_some_and(|total| total >= MOST_VARIABLES))
    }

    async fn created(&self, name: &str, value: &str) -> Result<Wrote, StoreError> {
        let made = self
            .asked(|repository| repository.create_variable(name, value, VariableOptions::new()))
            .await?;
        let Err(refused) = made else {
            return Ok(Wrote::Written);
        };
        if refused.status().is_none() {
            return Err(told(name, &refused));
        }
        let conflict = refused.reason() == Kind::Conflict;
        if conflict && self.variable(name).await?.0.is_some() {
            return Ok(Wrote::Conflict);
        }
        if self.full().await? {
            return Err(StoreError::refused(format_args!(
                "the repository holds {MOST_VARIABLES} variables, the most GitHub keeps in one, and each record herald keeps is one; {FULL}"
            )));
        }
        if conflict {
            Ok(Wrote::Conflict)
        } else {
            Err(told(name, &refused))
        }
    }

    /// The variable `name` set to `value`: a conflict where another run has
    /// removed it.
    async fn updated(&self, name: &str, value: &str) -> Result<Wrote, StoreError> {
        let set = self
            .asked(|repository| repository.update_variable(name, value, VariableOptions::new()))
            .await?;
        match set {
            Ok(()) => Ok(Wrote::Written),
            Err(error) if error.reason() == Kind::Missing => Ok(Wrote::Conflict),
            Err(error) => Err(told(name, &error)),
        }
    }

    /// The variable `name` removed, by this run or before it.
    async fn deleted(&self, name: &str) -> Result<Wrote, StoreError> {
        match self
            .asked(|repository| repository.delete_variable(name))
            .await?
        {
            Err(error) if error.reason() != Kind::Missing => Err(told(name, &error)),
            _ => Ok(Wrote::Written),
        }
    }

    /// What the lock is: abandoned once held longer than its lease, by the
    /// clock of GitHub's own answer, or, where there is no time to judge
    /// by, once found held and unchanged as many times as its patience.
    async fn lock(&self) -> Result<Lock, StoreError> {
        let (Some(lock), now) = self.variable(name::LOCK).await? else {
            return Ok(Lock::Free);
        };
        let lapsed = if let (Some(created), Some(now)) = (lock.created(), now) {
            now.duration_since(created) > self.variables.lease.get()
        } else {
            let mut sighted = self.sighted.lock().unwrap_or_else(PoisonError::into_inner);
            let seen = match sighted.take() {
                Some((seen, times)) if seen == lock => times + 1,
                _ => 1,
            };
            *sighted = Some((lock.clone(), seen));
            seen >= self.variables.patience.get()
        };
        Ok(if lapsed {
            Lock::Abandoned(lock)
        } else {
            Lock::Held
        })
    }

    /// Whether the lock holds this store's own value.
    async fn ours(&self) -> Result<bool, StoreError> {
        Ok(self
            .variable(name::LOCK)
            .await?
            .0
            .is_some_and(|lock| lock.value() == Some(self.holder.as_str())))
    }

    /// Takes the lock, unless another run holds it: an abandoned lock is
    /// deleted only while it is still the one found abandoned, and a lock
    /// is taken only once it is read back holding this store's value.
    async fn locked(&self) -> Result<bool, StoreError> {
        if self.created(name::LOCK, &self.holder).await? == Wrote::Written {
            return self.ours().await;
        }
        match self.lock().await? {
            Lock::Held => return Ok(false),
            Lock::Free => {}
            Lock::Abandoned(stale) => match self.variable(name::LOCK).await?.0 {
                Some(lock) if lock == stale => {
                    self.deleted(name::LOCK).await?;
                }
                Some(_) => return Ok(false),
                None => {}
            },
        }
        if self.created(name::LOCK, &self.holder).await? != Wrote::Written {
            return Ok(false);
        }
        self.ours().await
    }

    /// `change`'s outcome, holding the lock while it runs.
    async fn holding(&self, change: Change<'_>) -> Result<Wrote, StoreError> {
        if !self.locked().await? {
            return Ok(Wrote::Conflict);
        }
        let changed = self.change(change).await;
        let released = match self.ours().await {
            Ok(true) => self.deleted(name::LOCK).await.map(drop),
            Ok(false) => Ok(()),
            Err(error) => Err(error),
        };
        let wrote = changed?;
        released?;
        Ok(wrote)
    }

    async fn change(&self, change: Change<'_>) -> Result<Wrote, StoreError> {
        let name = name::of(change.path);
        let (current, _) = self.variable(&name).await?;
        let current = current.as_ref().map(held).transpose()?;
        if current != change.replacing {
            return Ok(match (change.value, change.replacing) {
                (None, _) if current.is_none() => Wrote::Written,
                _ => Wrote::Conflict,
            });
        }
        match (change.value, current) {
            (Some(value), None) => self.created(&name, value).await,
            (Some(value), Some(_)) => self.updated(&name, value).await,
            (None, _) => self.deleted(&name).await,
        }
    }
}

/// One change to make under the lock: `value` written at `path`, or the
/// record removed where `value` is `None`, if it is still `replacing`.
#[derive(Clone, Copy)]
struct Change<'a> {
    path: &'a str,
    value: Option<&'a str>,
    replacing: Option<&'a str>,
}

impl<H: Http> RecordBackend for VariableRecords<'_, H> {
    fn one_at_a_time(&self) -> bool {
        true
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        let (variable, _) = self.variable(&name::of(path)).await?;
        let value = variable.as_ref().map(held).transpose()?;
        Ok(value.map(|value| Blob {
            bytes: value.as_bytes().to_vec(),
            token: value.to_owned(),
        }))
    }

    async fn read_earlier(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        if name::of(path).len() > MOST_NAME {
            return Ok(None);
        }
        self.read(path).await
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let inside = format!("{directory}/");
        let listed = self.listed(Limits::new()).await?;
        if !listed.whole() {
            return Err(StoreError::unavailable(CUT));
        }
        Ok(listed
            .items()
            .iter()
            .filter_map(|variable| name::path(variable.name()))
            .filter(|path| path.starts_with(&inside))
            .collect())
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let value = String::from_utf8_lossy(bytes);
        self.holding(Change {
            path,
            value: Some(&value),
            replacing,
        })
        .await
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        self.holding(Change {
            path,
            value: None,
            replacing: Some(replacing),
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{Headers, HttpError, Method};
    use lunarlight_secret::SecretText;

    use super::*;

    /// A flow of as many requests as it holds, which finds nothing.
    struct Asking(usize);

    impl Asking {
        fn request() -> Request {
            Request::new(Method::Get, SecretText::plain("https://api.example/"))
        }
    }

    impl Flow for Asking {
        type Output = ();
        type Error = HttpError;

        fn start(&mut self) -> Request {
            Self::request()
        }

        fn answer(&mut self, _: Response) -> Result<Step<()>, HttpError> {
            self.0 = self.0.saturating_sub(1);
            Ok(if self.0 == 0 {
                Step::Done(())
            } else {
                Step::Send(Self::request())
            })
        }
    }

    #[test]
    fn a_flow_is_dated_by_its_last_answer() {
        let http = herald_testing::ScriptedHttp::new(
            [
                "Sun, 01 Nov 2026 12:00:00 GMT",
                "Sun, 01 Nov 2026 12:00:05 GMT",
            ]
            .map(|date| Response::new(200, Headers::received([("Date", date)]), Vec::new()))
            .into(),
        );
        let ((), date) = pollster::block_on(run(Dated(Asking(2)), &http)).unwrap();
        assert_eq!(date, "2026-11-01T12:00:05Z".parse().ok());
    }
}
