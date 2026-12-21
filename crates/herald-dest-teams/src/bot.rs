//! A Bot Framework bot: it signs in with its app registration's client
//! secret for a token held in memory alone, then posts, replies, edits and
//! deletes through its service URL (ADR-0093), each request written and
//! each answer read by `lunarlight_chat`.

use std::fmt;
use std::future::ready;
use std::sync::Arc;

use herald_chat::{Cuts, acted, kept, limits, refusal, sent};
use herald_core::itself::USER_AGENT;
use herald_core::{
    ActLine, Announcement, Declined, Entry, Phrase, Profile, Sent, Step, Waits, Wording, unreserved,
};
use herald_kinds::{Probe, Telling};
use herald_oauth::microsoft::{App, LIFETIME, SIGN_IN};
use herald_oauth::{Held, Service};
use herald_ports::{Answered as _, Answering as _, Unread};
use jiff::Timestamp;
use lunarlight_chat::{Act, Posted, Target, Thread, Vendor};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_url::Url;
use serde_json::Value;

use crate::card::{self, Offers, answer, fitted, mentioning};
use crate::cloud::Hosts;
use crate::options::RouteOptions;
use crate::request::JSON;
use crate::teams::{TEAMS, bot_profile};

/// The most bytes a bot's message holds, counted as UTF-16: 80 KB, read
/// as thousands of bytes, the size Microsoft says guarantees delivery
/// within its approximate 100 KB
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/format-your-bot-messages>,
/// "Message size limits").
pub const BOT_MESSAGE: usize = 80_000;

/// The bot's sign-in: Microsoft's, its token named as the bot's.
pub(crate) const SERVICE: Service = Service {
    name: SIGN_IN,
    token: "TEAMS_BOT_TOKEN",
    longest: LIFETIME,
};

/// What doctor says of a route whose parts reply in their post's thread.
pub(crate) const PREVIEW: &str = "its overflow parts reply in the post's thread through replyChains, which Microsoft marks as a preview (https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads); leave threads unset to post each part on its own";

/// Where a conversation takes each message, under its URL.
const ACTIVITIES: &str = "/activities";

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
    cuts: Cuts,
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
        .map(|url| url.origin().to_string())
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
            cuts: Cuts::default(),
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

    /// Its conversation held to `profile`, each later message a reply in the
    /// first's thread where it replies in threads; one whose conversation is
    /// itself a thread posts every message into it. It writes a stand-in for
    /// the token, which [`Bot::exchanged`] replaces.
    fn target(&self, profile: &Profile) -> Result<Target, String> {
        Declined::segment(&self.conversation, "route's conversation")
            .map_err(|declined| declined.to_string())?;
        let target = Target::teams_bot(
            &self.service,
            Secret::stand_in(SERVICE.token),
            &self.conversation,
        )
        .map_err(|error| refusal(&error))?
        .identified(USER_AGENT)
        .limits(limits(profile).message(BOT_MESSAGE));
        Ok(if self.threads {
            target.clone().threaded().unwrap_or(target)
        } else {
            target
        })
    }

    /// `announcement` cut into the messages it posts, held to `profile`,
    /// with none for the members mentioned after its parts.
    pub(crate) fn thread(
        &self,
        announcement: &Announcement,
        profile: &Profile,
    ) -> Result<Arc<Thread>, String> {
        self.cut(&self.target(profile)?, announcement, profile)
    }

    fn cut(
        &self,
        target: &Target,
        announcement: &Announcement,
        profile: &Profile,
    ) -> Result<Arc<Thread>, String> {
        card::thread(&self.cuts, target, announcement, profile, self.offers())
    }

    /// The request posting `card` as `method` to `path` under its
    /// conversation.
    fn carded(&self, method: Method, path: &str, card: &Value) -> Result<Request, String> {
        let url = self
            .conversation_url(path)
            .map_err(|declined| declined.to_string())?;
        let body = fitted(card.to_string(), BOT_MESSAGE)?;
        Ok(Request::new(method, SecretText::plain(url))
            .identified(USER_AGENT)
            .header("Content-Type", SecretText::plain(JSON))
            .body(body))
    }

    /// The card of message `index` of `announcement`, where it is none of
    /// `thread`'s: the members of the list mentioned after its parts there.
    fn after(&self, announcement: &Announcement, thread: &Thread, index: usize) -> Option<Value> {
        let after = index.checked_sub(thread.len())?;
        let users = announcement
            .mentioned_after
            .get(after)
            .map_or(&[][..], Vec::as_slice);
        Some(mentioning(users, self.wording.mentioned()))
    }

    /// The request posting message `index` of `announcement`, in the thread
    /// of its post `root` where it replies in threads.
    fn posting(
        &self,
        (announcement, index): (&Announcement, u32),
        root: Option<Posted>,
        profile: &Profile,
    ) -> Result<Request, String> {
        let target = self.target(profile)?;
        let thread = self.cut(&target, announcement, profile)?;
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        let Some(card) = self.after(announcement, &thread, index) else {
            return target
                .request(&thread, index, root.as_slice())
                .map_err(|error| refusal(&error));
        };
        let root = root.filter(|_| target.is_threaded());
        let path = match root.as_ref().and_then(Posted::id) {
            Some(root) => format!("/replyChains/{}", unreserved(root)),
            None => ACTIVITIES.to_owned(),
        };
        self.carded(Method::Post, &path, &card)
    }

    /// The request editing `message`, message `index` of `announcement`.
    fn editing(
        &self,
        (announcement, index): (&Announcement, u32),
        message: &Posted,
        profile: &Profile,
    ) -> Result<Request, String> {
        let target = self.target(profile)?;
        let thread = self.cut(&target, announcement, profile)?;
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        match self.after(announcement, &thread, index) {
            None => target
                .edit(&thread, index, message)
                .map_err(|error| refusal(&error)),
            Some(card) => {
                let id = unreserved(message.id().unwrap_or_default());
                self.carded(Method::Put, &format!("{ACTIVITIES}/{id}"), &card)
            }
        }
    }

    /// The request for `step` of `announcement`, held to `profile`, its
    /// token not yet sent; why the bot cannot take it otherwise.
    pub(crate) fn request(
        &self,
        (step, announcement, entry): (&Step, &Announcement, &Entry),
        profile: &Profile,
    ) -> Result<Request, String> {
        match step {
            Step::Post => self.posting((announcement, 0), None, profile),
            Step::Chunk(index) => {
                let root = if self.threads {
                    Some(recorded(
                        entry.message(&Step::Post),
                        "the announcement's message",
                        "announcement's message id",
                    )?)
                } else {
                    None
                };
                self.posting((announcement, *index), root, profile)
            }
            Step::Edit { part, .. } => {
                let message = recorded(entry.part(*part), "the message", "message's id")?;
                self.editing((announcement, *part), &message, profile)
            }
            Step::Delete(part) => {
                let message = recorded(entry.part(*part), "the message", "message's id")?;
                self.target(profile)?
                    .delete(&message)
                    .map_err(|error| refusal(&error))
            }
            Step::Crosspost => Err(cannot("crosspost").to_string()),
            Step::OpenThread | Step::Rename(_) => {
                Err(cannot("open a thread; its replies are the thread").to_string())
            }
            Step::Pin | Step::Unpin => Err(cannot("pin").to_string()),
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
                Err(cannot("deliver to an inbox").to_string())
            }
        }
    }

    /// The request posting the line `telling` tells: a reply in its post's
    /// thread through `replyChains`, or a message of its own in the
    /// channel, as its line says; none where it says neither (ADR-0108).
    pub(crate) fn told(&self, telling: &Telling<'_>) -> Option<Result<Request, String>> {
        let path = match telling.line {
            ActLine::Thread => Declined::segment(telling.post, "post's id")
                .map(|post| format!("/replyChains/{post}")),
            ActLine::Channel => Ok(ACTIVITIES.to_owned()),
            ActLine::Reply | ActLine::None => return None,
        };
        Some(self.target(&bot_profile(self.threads)).and_then(|_| {
            let path = path.map_err(|declined| declined.to_string())?;
            self.carded(Method::Post, &path, &answer(telling.text.body()))
        }))
    }

    /// Sends `step` of `announcement`, held to `profile`, at `now`, signing
    /// in first where it holds no token, and reads Teams' answer.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (step, announcement, entry): (&Step, &Announcement, &Entry),
        profile: &Profile,
        (now, waits): (Timestamp, Waits),
    ) -> Result<Sent, Unread> {
        let request = self.request((step, announcement, entry), profile);
        Ok(match self.exchanged(http, request, (now, waits)).await? {
            Ok(answer) => self.read(step, &answer, waits),
            Err(unsent) => unsent,
        })
    }

    /// Sends `request`, which posts a message, at `now`, signing in first
    /// where it holds no token, and reads Teams' answer; the refusal where
    /// there is no request.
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
        Ok(match self.exchanged(http, request, (now, waits)).await? {
            Ok(answer) => self.read(&Step::Post, &answer, waits),
            Err(unsent) => unsent,
        })
    }

    /// What Teams answers `request`, sent at `now` with the bot's token in
    /// place of any other; what is recorded of it where it is not sent: the
    /// refusal where there is no request, and what the sign-in says where it
    /// gives no token.
    async fn exchanged(
        &self,
        http: &dyn DynHttp,
        request: Result<Request, String>,
        (now, waits): (Timestamp, Waits),
    ) -> Result<Result<Response, Sent>, Unread> {
        let request = match request {
            Ok(request) => request,
            Err(refusal) => return Ok(Err(Sent::Refused(refusal))),
        };
        let token = match self.token(http, now, waits).await? {
            Ok(token) => token,
            Err(unsigned) => return Ok(Err(unsigned)),
        };
        let request = request.replacing(
            "Authorization",
            SecretText::plain("Bearer ").and_secret(token),
        );
        Ok(Ok(http.send_boxed(request).await?))
    }

    /// What `answer` to `step` says: a wait where Teams asks for one, 412
    /// among them, as Microsoft says to retry it; the message it made where
    /// it took the request, and none for a deletion, which a message already
    /// gone takes too; why it refused it otherwise
    /// (<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/rate-limit>).
    fn read(&self, step: &Step, answer: &Response, waits: Waits) -> Sent {
        let target = match self.target(&bot_profile(self.threads)) {
            Ok(target) => target,
            Err(refusal) => return Sent::Refused(refusal),
        };
        match step {
            Step::Delete(_) => acted(step, target.read_act(Act::Delete, answer), waits),
            _ => sent(target.read(answer), waits),
        }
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

/// The message `id` an earlier step recorded; declined as `missing` where
/// it recorded none, and as `what` where the id names nothing.
fn recorded(id: Option<&str>, missing: &'static str, what: &'static str) -> Result<Posted, String> {
    let id = id.ok_or_else(|| Declined::Missing(missing).to_string())?;
    kept(Vendor::Teams, id, what)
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
