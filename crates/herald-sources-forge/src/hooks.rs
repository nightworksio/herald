//! A webhook registered on a GitLab owner's member, whose group cannot send
//! its own on GitLab Free (ADR-0041).

use herald_kinds::{Registered, Unpolled};
use herald_wire::{PARSE_LIMIT, SourceError};
use lunarlight_forge::{Error, HookEvent, Kind, Limits, NewHook, Repository, run};
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;

use crate::asked::{Unasked, at, found as read, unasked};
use crate::{Forge, Token};

/// What a project's webhooks are read as.
const HOOKS: &str = "the project's webhooks";
/// What a webhook registered is read as.
const REGISTERED: &str = "the project's new webhook";
/// What a token's scopes are read as.
const SCOPED: &str = "the token's scopes";
/// The scope a GitLab token registers a project webhook with.
const API_SCOPE: &str = "api";
/// Why a project whose listing was cut short is not said to have no webhook
/// to herald.
const CUT: &str = "it has more than herald reads, so whether one points at herald is not known";

/// Why a webhook was not read or registered: a rate limit reached stops it
/// as one, and any other failure as an answer herald cannot read, as a
/// webhook is no poll of its source that a refusal fails the run for
/// (ADR-0125).
fn stopped(unasked: Unasked) -> Unpolled {
    match unasked {
        Unasked::Unreachable(error) => Unpolled::unreachable(error),
        Unasked::Unread(SourceError::RateLimited { reason }) => Unpolled::RateLimited(reason),
        Unasked::Unread(error) => Unpolled::unreadable(error),
    }
}

/// The project of id `id` at `api`, asked with `token`.
fn project((api, token): (&str, Option<&Token>), id: &str) -> Result<Repository, Error> {
    let api = at(Forge::GitLab, api, token, Limits::new().answer(PARSE_LIMIT))?;
    api.project(id.parse().unwrap_or(u64::MAX))
}

/// Whether the project of id `id` at `api` has a webhook pointing at
/// `url`, asked through `http` with `token`.
pub(crate) async fn found(
    http: &dyn DynHttp,
    asking: (&str, Option<&Token>),
    id: &str,
    url: &str,
) -> Result<bool, Unpolled> {
    let listing = project(asking, id).map(|project| project.hooks());
    let hooks = read(http, HOOKS, listing).await.map_err(stopped)?;
    let pointed = hooks
        .items()
        .iter()
        .filter_map(|hook| hook.url())
        .any(|hook| hook.expose() == url);
    if pointed || hooks.whole() {
        Ok(pointed)
    } else {
        Err(Unpolled::unreadable(SourceError::Unreadable {
            what: HOOKS,
            reason: CUT.to_owned(),
        }))
    }
}

/// Why `token` may not register a project webhook at `api`, asked through
/// `http`, where it may not: it names no `api` scope.
pub(crate) async fn may_register(
    http: &dyn DynHttp,
    (api, token): (&str, Option<&Token>),
) -> Result<(), String> {
    let asked = at(Forge::GitLab, api, token, Limits::new().answer(PARSE_LIMIT))
        .and_then(|api| api.token_self());
    let token = read(http, SCOPED, asked)
        .await
        .map_err(|unasked| stopped(unasked).into_reason())?;
    if token.scopes().iter().any(|scope| scope == API_SCOPE) {
        Ok(())
    } else {
        Err(format!(
            "its scopes are {}, and registering a project webhook needs the {API_SCOPE} scope",
            token.scopes().join(", ")
        ))
    }
}

/// A webhook on the project of id `id` at `api`, pointing at `url` and
/// signed with `secret`, sending what `sent` says beside its releases and
/// tags, registered through `http` with `token` where it has none pointing
/// at `url`. One GitLab says it made is made, whatever else it answers.
pub(crate) async fn registered(
    http: &dyn DynHttp,
    asking: (&str, Option<&Token>),
    (id, sent): (&str, &[HookEvent]),
    (url, secret): (&str, &Secret<String>),
) -> Result<Registered, Unpolled> {
    if found(http, asking, id, url).await? {
        return Ok(Registered::Found);
    }
    let events = [&[HookEvent::Release, HookEvent::Tag], sent].concat();
    let refused = |error: Error| stopped(unasked(REGISTERED, &error));
    let making = project(asking, id)
        .and_then(|project| project.create_hook(&NewHook::new(url, secret.clone(), &events)))
        .map_err(refused)?;
    match run(making, http).await {
        Ok(_) => Ok(Registered::Made),
        Err(error) if error.reason() == Kind::Malformed => Ok(Registered::Made),
        Err(error) => Err(refused(error)),
    }
}

#[cfg(test)]
mod tests;
