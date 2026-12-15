//! A Bot Framework bot: it signs in with its app registration's client
//! secret for a token held in memory alone, then posts, replies, edits and
//! deletes through its service URL (ADR-0093).

use std::fmt;
use std::future::ready;
use std::sync::Arc;

use herald_core::itself::USER_AGENT;
use herald_core::{
    ActLine, Announcement, Declined, Entry, Facts, Phrase, Sent, Step, Waits, Wording, status,
};
use herald_kinds::{Probe, Telling};
use herald_oauth::microsoft::{App, LIFETIME, SIGN_IN};
use herald_oauth::{Held, Service};
use herald_ports::{Answered as _, Answering as _, Asking as _, Unread};
use jiff::Timestamp;
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;
use url::Url;

use crate::card::{Measured, Offers, announced, answer, chunk, of_part};
use crate::cloud::Hosts;
use crate::options::RouteOptions;
use crate::request::JSON;
use crate::teams::{TEAMS, said};

/// The most bytes a bot's message holds, counted as UTF-16: 80 KB, read
/// as thousands of bytes, the size Microsoft says guarantees delivery
/// within its approximate 100 KB
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/format-your-bot-messages>,
/// "Message size limits").
pub const BOT_MESSAGE: usize = 80_000;

/// The bot's sign-in: Microsoft's, its token named as the bot's.
pub(crate) const SERVICE: Service = Service {
    name: SIGN_IN,
    token: "the Microsoft Teams bot's token",
    longest: LIFETIME,
};

/// What doctor says of a route whose parts reply in their post's thread.
pub(crate) const PREVIEW: &str = "its overflow parts reply in the post's thread through replyChains, which Microsoft marks as a preview (https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads); leave threads unset to post each part on its own";

const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: TEAMS,
        what,
    }
}

/// One bot, posting to one conversation. Its debug form names its app and
/// its secret alone.
#[derive(Clone)]
pub struct Bot {
    app_id: String,
    password: Secret<String>,
    login: String,
    tenant: String,
    scope: String,
    service: String,
    conversation: String,
    threads: bool,
    button: bool,
    wording: Wording,
    bases: Vec<String>,
    held: Arc<Held>,
}

impl PartialEq for Bot {
    fn eq(&self, other: &Self) -> bool {
        self.app_id == other.app_id
            && self.password == other.password
            && (&self.login, &self.tenant, &self.scope, &self.service)
                == (&other.login, &other.tenant, &other.scope, &other.service)
            && (&self.conversation, self.threads, self.button)
                == (&other.conversation, other.threads, other.button)
            && self.wording == other.wording
            && Arc::ptr_eq(&self.held, &other.held)
    }
}

impl Eq for Bot {}

impl fmt::Debug for Bot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bot")
            .field("app_id", &self.app_id)
            .field("password", &self.password)
            .finish_non_exhaustive()
    }
}

/// The origin of `url`, where it has one.
fn origin(url: &str) -> Option<String> {
    Url::parse(url)
        .ok()
        .map(|url| url.origin().ascii_serialization())
        .filter(|origin| origin != "null")
}

impl Bot {
    /// The bot `app_id`, its client secret `password`, signing in and
    /// posting through `hosts`, to the conversation `route` names.
    #[must_use]
    pub fn new(
        app_id: &str,
        password: Secret<String>,
        hosts: Hosts<'_>,
        route: &RouteOptions,
    ) -> Self {
        let login = hosts.login.trim_end_matches('/').to_owned();
        let service = hosts.service.trim_end_matches('/').to_owned();
        let bases = [&login, &service]
            .into_iter()
            .filter_map(|base| origin(base))
            .collect();
        Self {
            app_id: app_id.to_owned(),
            password,
            login,
            tenant: hosts.tenant.to_owned(),
            scope: hosts.scope.trim_end_matches('/').to_owned(),
            service,
            conversation: route.conversation.clone().unwrap_or_default(),
            threads: route.threads.unwrap_or_default(),
            button: route
                .subscribe
                .as_ref()
                .is_some_and(|subscribe| subscribe.button),
            wording: Wording::default(),
            bases,
            held: Arc::default(),
        }
    }

    /// The bot, labelling its mentions and its subscribe button as
    /// `wording` words them.
    #[must_use]
    pub fn worded(self, wording: Wording) -> Self {
        Self { wording, ..self }
    }

    /// What its cards carry beyond an announcement.
    fn offers(&self) -> Offers<'_> {
        Offers {
            mentioned: Some(self.wording.mentioned()),
            button: self
                .button
                .then(|| self.wording.text(Phrase::SubscribeButton)),
            acting: Some(&self.wording),
        }
    }

    /// The origins it reaches: its sign-in service's and its service URL's.
    #[must_use]
    pub fn bases(&self) -> &[String] {
        &self.bases
    }

    /// Whether its overflow parts reply in their post's thread.
    #[must_use]
    pub const fn threads(&self) -> bool {
        self.threads
    }

    /// The sign-in that asks for its token: the client credentials grant
    /// for its scope's `.default`, its body sealed.
    fn signing_in(&self) -> Result<Request, Declined> {
        App {
            login: &self.login,
            tenant: &self.tenant,
            client_id: &self.app_id,
            secret: &self.password,
            resource: &self.scope,
        }
        .signing_in("bot's tenant")
    }

    /// The token its answers to commands carry at `now`: the one it holds,
    /// or a new one; why it has none otherwise.
    pub(crate) async fn answering(
        &self,
        http: &dyn DynHttp,
        now: Timestamp,
        waits: Waits,
    ) -> Result<Secret<String>, String> {
        match self.token(http, now, waits).await {
            Ok(token) => token.map_err(|sent| SERVICE.unsigned(sent)),
            Err(error) => Err(error.to_string()),
        }
    }

    /// The token it sends at `now`: the one it holds, or a new one, held
    /// until shortly before it ends.
    async fn token(
        &self,
        http: &dyn DynHttp,
        now: Timestamp,
        waits: Waits,
    ) -> Result<Result<Secret<String>, Sent>, Unread> {
        SERVICE
            .token(&self.held, (http, now, waits), || {
                ready(self.signing_in().map_err(|declined| declined.to_string()))
            })
            .await
    }

    /// The URL of `path` under its conversation.
    fn conversation_url(&self, path: &str) -> Result<String, Declined> {
        let conversation = Declined::segment(&self.conversation, "route's conversation")?;
        Ok(format!(
            "{}/v3/conversations/{conversation}{path}",
            self.service
        ))
    }

    /// The URL of the message `id`, as an earlier step recorded it.
    fn activity(&self, id: Option<&str>) -> Result<String, Declined> {
        let id = id.ok_or(Declined::Missing("the message"))?;
        let id = Declined::segment(id, "message's id")?;
        self.conversation_url(&format!("/activities/{id}"))
    }

    fn sent(method: Method, url: String, card: Option<&Value>) -> Result<Request, String> {
        let request = herald_ports::request(method, SecretText::plain(url)).identified(USER_AGENT);
        match card {
            Some(card) => {
                let body = Measured::Utf16(BOT_MESSAGE).fitted(card.to_string())?;
                Ok(request
                    .header("Content-Type", SecretText::plain(JSON))
                    .body(body))
            }
            None => Ok(request),
        }
    }

    /// The request for `step` of `announcement`, its token not yet sent;
    /// why the bot cannot take it otherwise.
    pub(crate) fn request(
        &self,
        step: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Request, String> {
        let (method, url, card) = match step {
            Step::Post => (
                Method::Post,
                self.conversation_url("/activities"),
                Some(announced(announcement, self.offers())),
            ),
            Step::Chunk(index) if self.threads => {
                let root = entry
                    .message(&Step::Post)
                    .ok_or(Declined::Missing("the announcement's message"))
                    .and_then(|root| Declined::segment(root, "announcement's message id"));
                (
                    Method::Post,
                    root.and_then(|root| self.conversation_url(&format!("/replyChains/{root}"))),
                    Some(chunk(announcement, *index, self.offers())),
                )
            }
            Step::Chunk(index) => (
                Method::Post,
                self.conversation_url("/activities"),
                Some(chunk(announcement, *index, self.offers())),
            ),
            Step::Edit { part, .. } => (
                Method::Put,
                self.activity(entry.part(*part)),
                Some(of_part(announcement, *part, self.offers())),
            ),
            Step::Delete(part) => (Method::Delete, self.activity(entry.part(*part)), None),
            Step::Crosspost => return Err(cannot("crosspost").to_string()),
            Step::OpenThread | Step::Rename(_) => {
                return Err(cannot("open a thread; its replies are the thread").to_string());
            }
            Step::Pin | Step::Unpin => return Err(cannot("pin").to_string()),
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
                return Err(cannot("deliver to an inbox").to_string());
            }
        };
        let url = url.map_err(|declined| declined.to_string())?;
        Self::sent(method, url, card.as_ref())
    }

    /// The request posting the line `telling` tells: a reply in its post's
    /// thread through `replyChains`, or a message of its own in the
    /// channel, as its line says; none where it says neither (ADR-0108).
    pub(crate) fn told(&self, telling: &Telling<'_>) -> Option<Result<Request, String>> {
        let url = match telling.line {
            ActLine::Thread => Declined::segment(telling.post, "post's id")
                .and_then(|post| self.conversation_url(&format!("/replyChains/{post}"))),
            ActLine::Channel => self.conversation_url("/activities"),
            ActLine::Reply | ActLine::None => return None,
        };
        Some(
            url.map_err(|declined| declined.to_string())
                .and_then(|url| Self::sent(Method::Post, url, Some(&answer(&telling.text.body)))),
        )
    }

    /// Sends `step` of `announcement` at `now`, signing in first where it
    /// holds no token, and reads Teams' answer.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (step, announcement, entry): (&Step, &Announcement, &Entry),
        now: Timestamp,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        self.posted(http, self.request(step, announcement, entry), (now, waits))
            .await
    }

    /// Sends `request` at `now`, signing in first where it holds no token,
    /// and reads Teams' answer; the refusal where there is no request.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub(crate) async fn posted(
        &self,
        http: &dyn DynHttp,
        request: Result<Request, String>,
        (now, waits): (Timestamp, Waits),
    ) -> Result<Sent, Unread> {
        let request = match request {
            Ok(request) => request,
            Err(refusal) => return Ok(Sent::Refused(refusal)),
        };
        let token = match self.token(http, now, waits).await? {
            Ok(token) => token,
            Err(unsigned) => return Ok(unsigned),
        };
        Ok(read(&http.send_boxed(request.bearing(token)).await?, waits))
    }

    /// What its sign-in says of its app id and client secret, with
    /// nothing posted, and what doctor names of a route replying in
    /// threads.
    pub(crate) async fn probe(&self, http: &dyn DynHttp) -> Vec<Probe> {
        let request = match self.signing_in() {
            Ok(request) => request,
            Err(declined) => return vec![Probe::Credential(declined.to_string())],
        };
        let taken = match http.answer(request).await {
            Ok(answer) => SERVICE
                .probed(answer)
                .map_or_else(Probe::Credential, |()| Probe::Taken),
            Err(error) => Probe::credential(SIGN_IN, &Err(error)),
        };
        let mut probes = vec![taken];
        if self.threads {
            probes.push(Probe::Said(PREVIEW.to_owned()));
        }
        probes
    }
}

/// What an answer to the bot says: a wait where Teams asks for one, 412
/// among them, as Microsoft says to retry it; the message it made where it
/// took the request; why it refused it otherwise
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/rate-limit>).
fn read(response: &Response, waits: Waits) -> Sent {
    if response.status == status::PRECONDITION_FAILED {
        return Sent::RetryAfter(response.waited().unwrap_or(waits.outage));
    }
    if let Some(failed) = response.failure(waits, None, TEAMS, || said(response)) {
        return failed;
    }
    let message = serde_json::from_slice::<Value>(response.whole())
        .ok()
        .as_ref()
        .and_then(|body| body.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(ToOwned::to_owned);
    Sent::Landed(Facts {
        message,
        ..Facts::default()
    })
}

/// Whether `answer` is the Bot Framework's own error envelope, an
/// `ErrorResponse` whose `error` names its code
/// (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-api-reference?view=azure-bot-service-4.0>,
/// "Errors").
pub(crate) fn declines(answer: &Response) -> bool {
    serde_json::from_slice::<Value>(answer.whole())
        .ok()
        .as_ref()
        .and_then(|body| body.get("error"))
        .and_then(|error| error.get("code"))
        .is_some_and(Value::is_string)
}

#[cfg(test)]
mod tests;
