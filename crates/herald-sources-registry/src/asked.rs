//! A registry asked through Lunarlight's client, and what it answered told
//! in herald's words (ADR-0154).

use herald_core::itself::USER_AGENT;
use herald_core::{Address, status, web_url};
use herald_kinds::Unpolled;
use herald_wire::SourceError;
use herald_wire::flow::run;
use lunarlight_http::{DynHttp, Flow};
use lunarlight_registry::{Api, Error, Kind, Limits};
use lunarlight_secret::Secret;

use crate::{Registry, RegistryOptions};

/// Why a registry at an address no request goes to is not asked.
const UNADDRESSED: &str =
    "its address is not a web address that names no user, no query and no fragment";

/// Why a registry is not asked with a name it takes for none.
const UNNAMED: &str = "the package, or the username, is not written as the registry takes one; correct package or username";

/// Why a token no request can carry is not sent.
const UNCARRIED: &str = "the token holds a character a request cannot carry; correct token";

/// What the token Docker Hub exchanges an account's for is called.
const EXCHANGED: &str = "Docker Hub's access token";

/// `base` as a registry is asked below it, where it is an address one is
/// asked at: a web address that names no user, no query and no fragment.
pub(crate) fn based(registry: Registry, base: &str) -> Option<Api> {
    web_url(base)
        .then(|| Api::at_allowing_http(registry.into(), &written(base)).ok())
        .flatten()
}

/// `base` as WHATWG writes it, and as it is given where it is no web
/// address.
pub(crate) fn written(base: &str) -> String {
    Address::parse(base).map_or_else(|| base.to_owned(), |address| address.written().to_owned())
}

/// Who asks a registry, and where.
#[derive(Debug, Clone)]
pub(crate) struct Asker {
    registry: Registry,
    api: String,
    username: Option<String>,
    token: Option<Secret<String>>,
}

/// What a flow stopped on: Lunarlight's error, and how many requests it had
/// asked for.
#[derive(Debug)]
pub(crate) struct Stopped {
    pub(crate) error: Error,
    pub(crate) asked: usize,
}

impl From<Error> for Stopped {
    /// A flow stopped before it asked for anything.
    fn from(error: Error) -> Self {
        Self { error, asked: 0 }
    }
}

/// What `flow` finds, each request it asks for sent through `http`.
pub(crate) async fn found<F: Flow<Error = Error>>(
    http: &dyn DynHttp,
    flow: F,
) -> Result<F::Output, Stopped> {
    let mut asked = 0_usize;
    run(http, flow, |_| asked = asked.saturating_add(1))
        .await
        .map_err(|error| Stopped { error, asked })
}

impl Asker {
    /// Who asks `registry` as `options` say, with `token`.
    pub(crate) fn new(
        registry: Registry,
        options: &RegistryOptions,
        token: Option<Secret<String>>,
    ) -> Self {
        Self {
            registry,
            api: options.base(registry),
            username: options.username.clone(),
            token,
        }
    }

    /// The base URL of everything it asks of the registry.
    pub(crate) fn api(&self) -> &str {
        &self.api
    }

    /// The same, asking with no token.
    pub(crate) fn anonymous(&self) -> Self {
        Self {
            token: None,
            ..self.clone()
        }
    }

    /// Whether it asks with a token.
    pub(crate) const fn signed(&self) -> bool {
        self.token.is_some()
    }

    /// The registry's API as Lunarlight asks it, each answer read within
    /// `limits`.
    ///
    /// # Errors
    ///
    /// Where the registry is at no address a request goes to, or a request
    /// carries no such username or token.
    pub(crate) fn at(&self, limits: Limits) -> Result<Api, Error> {
        let api = Api::at_allowing_http(self.registry.into(), &written(&self.api))?
            .identified(USER_AGENT)
            .limits(limits);
        match (&self.username, &self.token) {
            (Some(username), Some(token)) => api.account(username, token.clone()),
            (None, Some(token)) => api.token(token.clone()),
            (_, None) => Ok(api),
        }
    }

    /// Whether `stopped` stopped on the exchange of its token for one of
    /// Docker Hub's own, which comes before anything else is asked.
    pub(crate) fn unexchanged(&self, stopped: &Stopped) -> bool {
        self.signed() && self.registry.exchanges_its_token() && stopped.asked == 1
    }

    /// Why reading `what` stopped, as `stopped` says: not reached, a token
    /// Docker Hub does not exchange, or a refusal or an answer in herald's
    /// words, with what the registry said of it.
    pub(crate) fn unpolled(&self, what: &'static str, stopped: &Stopped) -> Unpolled {
        let error = &stopped.error;
        if let Some(unanswered) = error.unanswered_by() {
            return Unpolled::unreachable(unanswered);
        }
        if self.unexchanged(stopped) {
            let status = error.status().unwrap_or(status::OK);
            let token = self.token.as_ref().and_then(Secret::name);
            return Unpolled::answered(
                status,
                SourceError::Unreadable {
                    what: EXCHANGED,
                    reason: format!(
                        "Docker Hub answered {status} to the exchange of {}; check the username and that the token may read the repository",
                        token.unwrap_or_default()
                    ),
                },
            );
        }
        let (Some(status), None) = (error.status(), error.most()) else {
            return Unpolled::unread(unread(what, error));
        };
        let refused = SourceError::Answered { what, status };
        match error.said() {
            Some(said) => Unpolled::answered(status, format!("{refused}; it said: {said}")),
            None => Unpolled::unread(refused),
        }
    }
}

/// Why an answer of `what` was not read, as `error` says.
fn unread(what: &'static str, error: &Error) -> SourceError {
    if let Some(limit) = error.most() {
        return SourceError::TooLarge { what, limit };
    }
    let reason = match error.reason() {
        Kind::BadUrl => UNADDRESSED.to_owned(),
        Kind::BadName => UNNAMED.to_owned(),
        Kind::BadToken => UNCARRIED.to_owned(),
        kind => kind.to_string(),
    };
    SourceError::Unreadable { what, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_is_written_as_an_address_is_and_what_is_none_as_it_is_given() {
        assert_eq!(
            written("HTTPS://Registry.example"),
            "https://registry.example/"
        );
        assert_eq!(written("registry"), "registry");
    }
}
