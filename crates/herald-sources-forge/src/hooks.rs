//! A webhook registered on a GitLab owner's member, whose group cannot send
//! its own on GitLab Free (ADR-0041).

use herald_core::media;
use herald_kinds::{Registered, Unpolled};
use herald_ports::{Answered as _, Answering as _};
use herald_wire::SourceError;
use lunarlight_http::{DynHttp, Method, Response};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde_json::Value;

use crate::forge::authorized;
use crate::limited::answered;
use crate::wire::read;
use crate::{Forge, Token};

/// What a project's webhooks are read as.
const HOOKS: &str = "the project's webhooks";
/// What a webhook registered is read as.
const REGISTERED: &str = "the project's new webhook";
/// The most webhooks one listing of a project's asks for.
const PER_PAGE: usize = 100;

/// A project's webhook, by where it points.
#[derive(Deserialize)]
struct Hook {
    url: String,
}

/// What a token's scopes are read as.
const SCOPED: &str = "the token's scopes";
/// The scope a GitLab token registers a project webhook with.
const API_SCOPE: &str = "api";

/// A token, by its scopes.
#[derive(Deserialize)]
struct Scoped {
    scopes: Vec<String>,
}

/// Whether `answer` to `what` is an answer, as a webhook's error: a rate
/// limit reached stops it as one, and any other failure as an answer
/// herald cannot read, as a webhook is no poll of its source that a
/// refusal fails the run for (ADR-0125).
fn checked(what: &'static str, answer: &Response) -> Result<(), Unpolled> {
    answered(Forge::GitLab, what, answer).map_err(|error| match error {
        SourceError::RateLimited { reason } => Unpolled::RateLimited(reason),
        error => Unpolled::unreadable(error),
    })
}

/// Whether the project of id `id` at `api` has a webhook pointing at
/// `url`, asked through `http` with `token`.
pub(crate) async fn found(
    http: &dyn DynHttp,
    (api, token): (&str, Option<&Token>),
    id: &str,
    url: &str,
) -> Result<bool, Unpolled> {
    let hooks = format!("{api}/projects/{id}/hooks");
    let listing = authorized(
        Forge::GitLab,
        lunarlight_http::Request::new(
            Method::Get,
            SecretText::plain(format!("{hooks}?per_page={PER_PAGE}")),
        ),
        token,
    );
    let answer = http.answer(listing).await.map_err(Unpolled::unreachable)?;
    checked(HOOKS, &answer)?;
    let found = read::<Vec<Hook>>(HOOKS, answer.whole()).map_err(Unpolled::unreadable)?;
    Ok(found.iter().any(|hook| hook.url == url))
}

/// Why `token` may not register a project webhook at `api`, asked through
/// `http`, where it may not: it names no `api` scope.
pub(crate) async fn may_register(
    http: &dyn DynHttp,
    (api, token): (&str, Option<&Token>),
) -> Result<(), String> {
    let asking = authorized(
        Forge::GitLab,
        lunarlight_http::Request::new(
            Method::Get,
            SecretText::plain(format!("{api}/personal_access_tokens/self")),
        ),
        token,
    );
    let answer = http
        .answer(asking)
        .await
        .map_err(|error| error.to_string())?;
    checked(SCOPED, &answer).map_err(Unpolled::into_reason)?;
    let scoped = read::<Scoped>(SCOPED, answer.whole()).map_err(|error| error.to_string())?;
    if scoped.scopes.iter().any(|scope| scope == API_SCOPE) {
        Ok(())
    } else {
        Err(format!(
            "its scopes are {}, and registering a project webhook needs the {API_SCOPE} scope",
            scoped.scopes.join(", ")
        ))
    }
}

/// What a project's webhook may send beside its releases and tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// Its pipelines.
    Pipelines,
    /// Its vulnerabilities.
    Vulnerabilities,
    /// Its merge requests.
    MergeRequests,
    /// Its issues.
    Issues,
    /// Its confidential issues.
    ConfidentialIssues,
    /// Its milestones.
    Milestones,
    /// Its deployments.
    Deployments,
}

impl Sent {
    /// Everything it may send.
    pub(crate) const ALL: [Self; 7] = [
        Self::Pipelines,
        Self::Vulnerabilities,
        Self::MergeRequests,
        Self::Issues,
        Self::ConfidentialIssues,
        Self::Milestones,
        Self::Deployments,
    ];

    /// The key GitLab's hook API turns it on by.
    const fn key(self) -> &'static str {
        match self {
            Self::Pipelines => "pipeline_events",
            Self::Vulnerabilities => "vulnerability_events",
            Self::MergeRequests => "merge_requests_events",
            Self::Issues => "issues_events",
            Self::ConfidentialIssues => "confidential_issues_events",
            Self::Milestones => "milestone_events",
            Self::Deployments => "deployment_events",
        }
    }
}

/// A webhook on the project of id `id` at `api`, pointing at `url` and
/// signed with `secret`, sending what `sent` says beside its releases and
/// tags, registered through `http` with `token` where it has none pointing
/// at `url`.
pub(crate) async fn registered(
    http: &dyn DynHttp,
    (api, token): (&str, Option<&Token>),
    (id, sent): (&str, &[Sent]),
    (url, secret): (&str, &Secret<String>),
) -> Result<Registered, Unpolled> {
    if found(http, (api, token), id, url).await? {
        return Ok(Registered::Found);
    }
    let hooks = format!("{api}/projects/{id}/hooks");
    let mut body = serde_json::Map::from_iter([
        ("url".to_owned(), Value::from(url)),
        ("token".to_owned(), Value::from(secret.expose().as_str())),
        ("releases_events".to_owned(), Value::Bool(true)),
        ("tag_push_events".to_owned(), Value::Bool(true)),
        ("push_events".to_owned(), Value::Bool(false)),
    ]);
    body.extend(Sent::ALL.map(|each| (each.key().to_owned(), Value::Bool(sent.contains(&each)))));
    let body = Value::Object(body);
    let registering = authorized(
        Forge::GitLab,
        lunarlight_http::Request::new(Method::Post, SecretText::plain(hooks))
            .header("Content-Type", SecretText::plain(media::JSON))
            .sealed_body(body.to_string()),
        token,
    );
    let answer = http
        .answer(registering)
        .await
        .map_err(Unpolled::unreachable)?;
    checked(REGISTERED, &answer)?;
    Ok(Registered::Made)
}

#[cfg(test)]
mod tests;
