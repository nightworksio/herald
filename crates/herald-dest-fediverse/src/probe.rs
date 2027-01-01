//! What a Mastodon server says of an account's token and of how much a
//! route's statuses may hold, asked with nothing posted (ADR-0002,
//! ADR-0004).

use herald_chat::Untaken;
use herald_kinds::Probe;
use herald_ports::Answering as _;
use lunarlight_chat::{StatusLimits, Target};
use lunarlight_http::{Http, Request};

use crate::mastodon::{LIMIT, Mastodon, PLATFORM};
use crate::options::RouteOptions;
use crate::target::placed;

/// What the server's own `limits` say of `route`'s `limit` and
/// `link_length`.
fn measured(route: &RouteOptions, limits: StatusLimits) -> Vec<Probe> {
    let mut probes = Vec::new();
    let limit = route.limit.unwrap_or(LIMIT);
    let most = limits.characters();
    if limit > most {
        probes.push(Probe::Route {
            key: Some("limit"),
            why: format!("the server takes at most {most} characters in a status, fewer than the {limit} herald writes; set limit = {most}"),
        });
    } else if limit < most {
        probes.push(Probe::Said(format!("the server takes {most} characters in a status, more than the {limit} herald writes; set limit = {most} to use them")));
    }
    let link = route.link_length();
    let reserved = limits.url_length();
    if reserved > link {
        probes.push(Probe::Route {
            key: Some("link_length"),
            why: format!("the server counts a link as {reserved} characters, more than the {link} herald counts; set link_length = {reserved}"),
        });
    } else if reserved < link {
        probes.push(Probe::Said(format!("the server counts a link as {reserved} characters, fewer than the {link} herald counts; set link_length = {reserved}")));
    }
    probes
}

/// The account `mastodon` posts as, and the requests that ask who it is and
/// what its server allows of a status.
fn asking(mastodon: &Mastodon) -> Result<(Target, [Request; 2]), Untaken> {
    let target = placed(mastodon)?;
    let asked = [target.whoami()?, target.status_limits()?];
    Ok((target, asked))
}

/// What the server `mastodon` reaches says, asked through `http`, of its
/// token and of the route's limits.
pub(crate) async fn probe<H: Http + ?Sized>(mastodon: &Mastodon, http: &H) -> Vec<Probe> {
    let (target, [whoami, limits]) = match asking(mastodon) {
        Ok(asked) => asked,
        Err(untaken) => return vec![Probe::Credential(untaken.to_string())],
    };
    let taken = Probe::credential(PLATFORM, &http.answer(whoami).await);
    if taken != Probe::Taken {
        return vec![taken];
    }
    let answer = http.answer(limits).await;
    let read = answer
        .ok()
        .and_then(|answer| target.read_status_limits(&answer).ok());
    let mut probes = vec![taken];
    match read {
        Some(limits) => probes.extend(measured(&mastodon.route, limits)),
        None => probes.push(Probe::Said("the server does not say how many characters a status holds at /api/v2/instance, so limit and link_length are not checked against it".to_owned())),
    }
    probes
}
