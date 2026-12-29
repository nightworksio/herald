//! What Slack says of a bot token and of the scopes each route needs, asked
//! with nothing posted (ADR-0002).

use herald_core::itself::USER_AGENT;
use herald_core::{Delivery, status};
use herald_kinds::Probe;
use herald_ports::{Answered as _, Answering as _, Credential};
use lunarlight_http::{Http, Method, Request};
use lunarlight_secret::{Secret, SecretText};

use crate::read::quoted;
use crate::slack::{SLACK, Slack};
use crate::target::placed;
use crate::web_api::{BOTS_INFO, CHAT_POST_MESSAGE, CONVERSATIONS_HISTORY, PINS_ADD, PINS_LIST};

/// What Slack answers an empty post to a live incoming webhook: its
/// payload is refused, and nothing reaches the channel.
const LIVE: u16 = status::BAD_REQUEST;
/// What Slack answers a post to an incoming webhook that no longer posts:
/// its token is refused, it was removed, or its channel was archived.
const DEAD: [u16; 3] = [status::FORBIDDEN, status::NOT_FOUND, status::GONE];
/// The content type of what an incoming webhook is asked with.
const JSON: &str = "application/json; charset=utf-8";
/// What an incoming webhook is asked with: a payload that says nothing.
const EMPTY: &str = "{}";

/// The scopes a route delivering as `delivery` needs, each a choice of
/// scopes any one of which serves.
fn needed(delivery: &Delivery) -> Vec<&'static [&'static str]> {
    let each = |scopes: &'static [&'static str]| scopes.chunks(1);
    let mut needed: Vec<&[&str]> = each(CHAT_POST_MESSAGE.scopes)
        .chain(each(BOTS_INFO.scopes))
        .collect();
    needed.push(CONVERSATIONS_HISTORY.scopes);
    if delivery.pin.is_some() {
        needed.extend(each(PINS_ADD.scopes).chain(each(PINS_LIST.scopes)));
    }
    needed
}

/// What a bot token granted `granted` lacks of what `delivery` needs.
fn lacking(granted: &[String], delivery: &Delivery) -> Vec<String> {
    needed(delivery)
        .into_iter()
        .filter(|choice| {
            !choice
                .iter()
                .any(|scope| granted.iter().any(|granted| granted == scope))
        })
        .map(|choice| choice.join(" or "))
        .collect()
}

/// What Slack answers an empty post to the incoming webhook `url`, which
/// it refuses before anything reaches the channel.
async fn webhook<H: Http + ?Sized>(http: &H, url: &Secret<String>) -> Probe {
    let empty = Request::new(Method::Post, SecretText::secret(url.clone()))
        .identified(USER_AGENT)
        .header("Content-Type", SecretText::plain(JSON))
        .body(EMPTY);
    match http.answer(empty).await {
        Ok(answer) if answer.status == LIVE => Probe::Taken,
        Ok(answer) if DEAD.contains(&answer.status) => Probe::Credential(format!(
            "Slack refuses its webhook, answering {}: {}",
            answer.status,
            quoted(&String::from_utf8_lossy(answer.whole()))
        )),
        other => Probe::credential(SLACK, &other),
    }
}

/// What Slack says of `slack`'s bot token and of the scopes `delivery`
/// needs, asked through `http`.
pub(crate) async fn probe<H: Http + ?Sized>(
    slack: &Slack,
    http: &H,
    delivery: &Delivery,
) -> Vec<Probe> {
    let token = match &slack.credential {
        Credential::Bot(token) => token,
        Credential::Webhook(url) => return vec![webhook(http, url).await],
    };
    let asked = placed(slack, token).and_then(|target| Ok((target.whoami()?, target)));
    let (request, target) = match asked {
        Ok(asked) => asked,
        Err(untaken) => return vec![Probe::Credential(untaken.to_string())],
    };
    let answer = match http.answer(request).await {
        Ok(answer) if answer.succeeded() => answer,
        other => return vec![Probe::credential(SLACK, &other)],
    };
    let account = match target.read_whoami(&answer) {
        Ok(account) => account,
        Err(error) => {
            let error = error.code().unwrap_or("an unnamed error");
            return vec![Probe::Credential(format!(
                "Slack refuses its credential: {error}"
            ))];
        }
    };
    if account.enterprise_install() == Some(true) && slack.team.is_none() {
        return vec![Probe::Credential("the token is installed across an Enterprise Grid organization, so each call names a workspace; set team to the workspace's id".to_owned())];
    }
    let mut probes = vec![Probe::Taken];
    let lacks = lacking(account.scopes().unwrap_or_default(), delivery);
    if !lacks.is_empty() {
        probes.push(Probe::Route {
            key: None,
            why: format!("the bot token lacks the scopes {}; add them to the app's bot token scopes and install it again", lacks.join(", ")),
        });
    }
    probes
}
