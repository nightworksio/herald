use std::sync::{Arc, Mutex, PoisonError};

use herald_compose::{Answer, Left, Told, asked_query, told};
use herald_config::Config;
use herald_core::status;
use herald_flows::{Admission, Inbound, Reply, Round, Route, refusal};
use http::header::{CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER};
use http::{Method, Request, StatusCode};
use lunarlight_moth::{App, Group, Limits, Path, Peer, Response, RouteError, Stage, Unread};
use lunarlight_rand::Random;

use crate::engine::Engine;
use crate::lazily::unstarted;
use crate::refused::worded;
use crate::request::HostRequest;

/// herald as one application, each request answered by `E` once its route
/// is found.
pub struct Application<E> {
    app: App<E>,
    most: usize,
}

/// What a host sends for a request, and what it does and says besides.
#[derive(Debug)]
pub struct Reached {
    /// The response.
    pub response: Response,
    /// Why the request was refused, and its id, for the log alone
    /// (ADR-0007).
    pub refused: Option<String>,
    /// The work to do once the response is sent.
    pub left: Option<Left>,
    /// What a round it asked for did, in words.
    pub said: Vec<Told>,
    /// Whether it wakes the merge queues whose steps the host's own alarm
    /// takes (ADR-0087).
    pub wake: bool,
}

impl From<Answer> for Reached {
    /// What an answer given apart from herald's application comes to.
    fn from(answer: Answer) -> Self {
        reached(carrying(answer))
    }
}

impl Reached {
    /// What a request is answered where herald could not start for `why`.
    #[must_use]
    pub fn unstarted(why: &str) -> Self {
        unstarted(why).into()
    }

    /// What its host logs of it: why it was refused, and what a round it
    /// asked for did.
    pub fn told(&self) -> impl Iterator<Item = Told> {
        self.refused
            .as_deref()
            .map(told::refused)
            .into_iter()
            .chain(self.said.iter().cloned())
    }
}

/// What an answer holds beside its response.
#[derive(Default)]
struct Beside {
    refused: Option<String>,
    left: Option<Left>,
    said: Vec<Told>,
    wake: bool,
}

/// [`Beside`], as a response carries it through the application to its host.
#[derive(Clone, Default)]
struct Carried(Arc<Mutex<Beside>>);

impl Carried {
    fn taken(&self) -> Beside {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `reply` as a response.
fn response(reply: Reply) -> Response {
    let mut response = Response::new(reply.body);
    *response.status_mut() =
        StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(reply.kind));
    if let Some(after) = reply.retry_after {
        headers.insert(RETRY_AFTER, HeaderValue::from(after));
    }
    for (name, value) in &reply.headers {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(value),
        ) {
            headers.append(name, value);
        }
    }
    response
}

/// `answer` as a response that carries what it holds beside its reply.
fn carrying(answer: Answer) -> Response {
    let mut response = response(answer.reply);
    let beside = Beside {
        refused: answer.refused,
        left: answer.left,
        said: answer.said,
        wake: answer.wake,
    };
    response
        .extensions_mut()
        .insert(Carried(Arc::new(Mutex::new(beside))));
    response
}

/// What `engine` answers `request`, which came by `route` with `path`
/// naming what its template names.
async fn routed<E: Engine>(
    engine: Arc<E>,
    route: Route,
    path: Path,
    request: Request<Vec<u8>>,
) -> Response {
    let (parts, body) = request.into_parts();
    let named: Vec<&str> = path.values().map(|(_, value)| value).collect();
    let headers: Vec<(&str, &str)> = parts
        .headers
        .iter()
        .filter_map(|(name, value)| Some((name.as_str(), value.to_str().ok()?)))
        .collect();
    let query = asked_query(parts.uri.query().map(ToOwned::to_owned));
    let inbound = Inbound {
        method: parts.method.as_str(),
        path: parts.uri.path(),
        query: query.as_deref(),
        headers: &headers,
        body: &body,
        peer: Peer::of(&parts).map(Peer::address),
    };
    let admission = parts.extensions.get::<Admission>().copied();
    carrying(
        engine
            .answer((route, &named), &inbound, admission.unwrap_or_default())
            .await,
    )
}

/// What comes of `round`, which `request` asks `engine` for.
async fn rounded<E: Engine>(engine: Arc<E>, round: Round, headers: http::HeaderMap) -> Response {
    let authorization = headers
        .get(http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    carrying(engine.round(round, authorization).await)
}

/// Where the template `under` lies under `base`: the root of a base both
/// with its last slash and without.
fn templates(base: &str, under: &'static str) -> Vec<&'static str> {
    if under == "/" && !base.is_empty() {
        vec!["", "/"]
    } else {
        vec![under]
    }
}

impl<E: Engine> Application<E> {
    /// herald as `config` serves it, on a host that keeps the store's
    /// database itself where `keeps` says so (ADR-0119), each request that
    /// names no id given one drawn from `random`.
    ///
    /// # Errors
    ///
    /// Where `[server] base` is no path routes lie under.
    pub fn new(
        config: &Config,
        engine: E,
        keeps: bool,
        random: impl Random + Send + 'static,
    ) -> Result<Self, RouteError> {
        let base = config.server.base.as_str();
        let app = App::new(engine)
            .random(random)
            .limits(Limits::new().body(config.server.body))
            .without(Stage::Logs)
            .refusals(|refused, _| Some(carrying(worded(refused).into())));
        let app = app.group(Group::new(base), |app| {
            Route::ALL
                .into_iter()
                .filter(|route| route.served(config, keeps))
                .flat_map(|route| {
                    let under = templates(base, route.template());
                    under.into_iter().map(move |template| (route, template))
                })
                .try_fold(app, |app, (route, template)| {
                    app.route(
                        route.method().into(),
                        template,
                        move |engine: Arc<E>, path: Path, request: Request<Vec<u8>>| {
                            routed(engine, route, path, request)
                        },
                    )
                })
                .and_then(|app| {
                    Round::ALL.into_iter().try_fold(app, |app, round| {
                        app.route(
                            Method::POST,
                            round.path(),
                            move |engine: Arc<E>, headers: http::HeaderMap| {
                                rounded(engine, round, headers)
                            },
                        )
                    })
                })
        })?;
        Ok(Self {
            app,
            most: config.server.body,
        })
    }

    /// What answers each request once its route is found.
    #[must_use]
    pub const fn engine(&self) -> &Arc<E> {
        self.app.context()
    }

    /// The most bytes of a body it takes: a longer one is refused.
    #[must_use]
    pub const fn most_body(&self) -> usize {
        self.most
    }

    /// Each route, its method and the template of its whole path.
    pub fn routes(&self) -> impl Iterator<Item = (&Method, &str)> {
        self.app
            .routes()
            .map(|(method, template)| (method, template.as_str()))
    }

    /// What comes of `request`.
    pub async fn answer(&self, request: Request<Vec<u8>>) -> Reached {
        reached(self.app.answer(request).await)
    }

    /// What comes of `request`, whose body its host could not read whole,
    /// as `unread` says.
    pub async fn unread(&self, request: Request<()>, unread: Unread) -> Reached {
        reached(self.app.answer_unread(request, unread).await)
    }

    /// What comes of `asked`; one whose method, address or a header the
    /// `http` crate does not hold is refused as unreadable.
    pub async fn reach(&self, asked: HostRequest) -> Reached {
        match Request::try_from(asked) {
            Ok(request) => self.answer(request).await,
            Err(error) => unread(&error),
        }
    }

    /// What comes of `asked`, whose body broke off before its host read it
    /// whole.
    pub async fn broken(&self, asked: HostRequest) -> Reached {
        match Request::try_from(asked) {
            Ok(request) => self.unread(request.map(|_| ()), Unread::Broken).await,
            Err(error) => unread(&error),
        }
    }
}

/// What a request is answered that the `http` crate does not hold, for
/// `error`.
fn unread(error: &http::Error) -> Reached {
    let why = format!("it is no request herald reads: {error}");
    Answer::from(refusal(status::BAD_REQUEST, why)).into()
}

/// `response`, and what it carried beside it.
fn reached(mut response: Response) -> Reached {
    let beside = response
        .extensions_mut()
        .remove::<Carried>()
        .unwrap_or_default()
        .taken();
    let id = response
        .headers()
        .get(lunarlight_moth::RequestIds::new().header_name())
        .and_then(|id| id.to_str().ok());
    let refused = beside.refused.map(|why| match id {
        Some(id) => format!("{why} (request {id})"),
        None => why,
    });
    Reached {
        refused,
        left: beside.left,
        said: beside.said,
        wake: beside.wake,
        response,
    }
}

#[cfg(test)]
mod tests;
