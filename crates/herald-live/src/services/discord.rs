//! Discord: a test message by `herald doctor --online --post`, and an
//! announcement threaded, pinned, edited and withdrawn, each read back
//! through the bot's own API; and the interactions an application of a
//! check's own signs as Discord signs those it posts to an endpoint.

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{BINARY, Given, Herald, Place};
use crate::http::{Answer, Api, Body};
use crate::records::hex;
use crate::wait::{SETTLE, eventually};

mod pressed;

/// The bot's token, as herald.toml names it.
pub(crate) const TOKEN: &str = "HERALD_DISCORD_TOKEN";
/// The channel the checks post in, by id.
pub(crate) const CHANNEL: &str = "HERALD_LIVE_DISCORD_CHANNEL";

const API: &str = "https://discord.com/api/v10";
/// What Discord asks a bot to call itself.
const BOT_AGENT: &str = "DiscordBot (https://github.com/nightworksio/herald, live)";
/// Discord's epoch, in milliseconds since the Unix epoch.
const EPOCH: u64 = 1_420_070_400_000;
/// How many paragraphs the notes hold: more than one message takes, so the
/// rest go to the thread.
const PARAGRAPHS: usize = 40;
/// Where an endpoint takes a destination's interactions, before its name.
pub(crate) const INTERACTIONS: &str = "/interactions/";
/// The type of a PING, and of the PONG that answers it.
const PING: u64 = 1;
/// The media type an endpoint answers a PING in.
const JSON: &str = "application/json";
/// How many times over [`endpoint_checked`] makes Discord's check of an
/// endpoint, so that a later round meets a host that has answered before.
const ENDPOINT_ROUNDS: u64 = 3;
/// The type of an interaction pressing a message component.
const MESSAGE_COMPONENT: u64 = 3;
/// The type of a button among message components.
const BUTTON: u64 = 2;
/// The version every interaction carries.
const VERSION: u64 = 1;
/// The type of an endpoint's answer saying it works on an interaction and
/// answers it after.
const DEFERRED: u64 = 5;
/// The flag of a message the asker alone sees.
const EPHEMERAL: u64 = 64;
/// What a made-up interaction's token starts with: no webhook of Discord's
/// answers to it, so each follow-up herald sends with it is refused.
const UNANSWERABLE: &str = "herald-live-unanswerable-";
/// Why no application of the check's own could be made.
const UNKEYED: &str = "no Ed25519 key could be made";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "discord::doctor_posts_a_test_message",
        needs: &[TOKEN, CHANNEL],
        run: doctor_posts,
    },
    Check {
        name: "discord::an_announcement_is_threaded_pinned_edited_and_withdrawn",
        needs: &[TOKEN, CHANNEL],
        run: announcement,
    },
    Check {
        name: "discord::a_bot_edits_its_message_in_an_archived_thread",
        needs: &[TOKEN, CHANNEL],
        run: archived_edit,
    },
    Check {
        name: "discord::an_endpoint_check_and_a_signed_press_are_answered_as_discord_expects",
        needs: &[BINARY],
        run: pressed::answered,
    },
];

/// Discord's API, as the bot.
pub(crate) struct Bot {
    api: Api,
    pub(crate) channel: String,
}

impl Bot {
    pub(crate) fn of(env: &Env) -> Result<(Self, Secret), Failure> {
        let token = env.secret(TOKEN)?;
        let api = Api::new(API)?
            .header("authorization", &format!("Bot {}", token.expose()))?
            .header("user-agent", BOT_AGENT)?;
        Ok((
            Self {
                api,
                channel: env.var(CHANNEL)?.to_owned(),
            },
            token,
        ))
    }

    /// The channel's messages posted since `stamp` was made, oldest first.
    pub(crate) fn since(&self, stamp: &Stamp) -> Result<Vec<Value>, Failure> {
        let after = snowflake(stamp.millis()).to_string();
        let listed = self
            .api
            .get(
                &format!("/channels/{}/messages", self.channel),
                &[("after", &after), ("limit", "100")],
            )?
            .ok()?
            .json()?;
        let mut messages = listed.as_array().cloned().unwrap_or_default();
        messages.reverse();
        Ok(messages)
    }

    /// The first message since `stamp` that `matches`, once it is posted.
    pub(crate) fn posted(
        &self,
        stamp: &Stamp,
        what: &str,
        matches: impl Fn(&Value) -> bool,
    ) -> Result<Value, Failure> {
        eventually(SETTLE, what, || {
            Ok(self
                .since(stamp)?
                .into_iter()
                .find(|message| matches(message)))
        })
    }

    /// The messages since `stamp` whose embed is titled `title`.
    fn titled(&self, stamp: &Stamp, title: &str) -> Result<Vec<Value>, Failure> {
        Ok(self
            .since(stamp)?
            .into_iter()
            .filter(|message| embed(message, "title") == title)
            .collect())
    }

    /// That `announce`, run twice, posts the release titled `title` once:
    /// the post read back after the first run, `kept` checked between the
    /// runs, one post after the second; each post titled so deleted after,
    /// whatever was found.
    pub(crate) fn once(
        &self,
        (stamp, title): (&Stamp, &str),
        announce: impl Fn() -> Result<String, Failure>,
        kept: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let checked = (|| {
            announce()?;
            self.posted(stamp, "the release's post", |message| {
                embed(message, "title") == title
            })?;
            kept()?;
            let again = announce()?;
            let posts = self.titled(stamp, title)?.len();
            ensure(posts == 1, || {
                format!(
                    "the release was posted {posts} times after a second run, which said:\n{again}"
                )
            })
        })();
        cleaned(checked, || {
            for post in self.titled(stamp, title)? {
                self.delete(&self.channel, &id(&post)?)?;
            }
            Ok(())
        })
    }

    /// The message `id` of `channel`, or `None` where Discord answers 404.
    pub(crate) fn message(&self, channel: &str, id: &str) -> Result<Option<Value>, Failure> {
        let answer = self
            .api
            .get(&format!("/channels/{channel}/messages/{id}"), &[])?;
        if answer.status == 404 {
            return Ok(None);
        }
        answer.ok()?.json().map(Some)
    }

    /// The messages of the thread `thread`, oldest first.
    fn thread(&self, thread: &str) -> Result<Vec<Value>, Failure> {
        let listed = self
            .api
            .get(&format!("/channels/{thread}/messages"), &[("limit", "100")])?
            .ok()?
            .json()?;
        let mut messages = listed.as_array().cloned().unwrap_or_default();
        messages.reverse();
        Ok(messages)
    }

    /// The bot's own message `id` deleted; one already gone is no failure.
    pub(crate) fn delete(&self, channel: &str, id: &str) -> Result<(), Failure> {
        let answer = self
            .api
            .delete(&format!("/channels/{channel}/messages/{id}"))?;
        if answer.status == 404 {
            return Ok(());
        }
        answer.ok().map(|_| ())
    }

    /// `method` on `path` with the JSON `body`, Discord's answer read as
    /// JSON where it succeeds.
    fn send(&self, method: &str, path: &str, body: &Value) -> Result<Value, Failure> {
        self.api
            .send(method, path, &[], Body::Json(body))?
            .ok()?
            .json()
    }

    /// The thread `thread` deleted, which needs Manage Threads.
    fn delete_thread(&self, thread: &str) -> Result<(), Failure> {
        let answer = self.api.delete(&format!("/channels/{thread}"))?;
        if answer.status == 404 {
            return Ok(());
        }
        answer.ok().map(|_| ())
    }
}

/// The smallest snowflake of a message posted at `millis`.
pub(crate) fn snowflake(millis: u64) -> u64 {
    millis.saturating_sub(EPOCH) << 22
}

/// An application of the check's own, standing for Discord: its id, and
/// the Ed25519 key it signs each interaction with as Discord signs those it
/// posts to an endpoint.
pub(crate) struct Application {
    id: String,
    pair: Ed25519KeyPair,
}

/// Where a press is made: the server, the channel and its type, the post
/// its button is on, and the member pressing it, each by id.
pub(crate) struct Pressing<'a> {
    pub(crate) guild: &'a str,
    pub(crate) channel: (&'a str, u64),
    pub(crate) message: &'a str,
    pub(crate) user: &'a str,
}

impl Application {
    /// The application `id`, with a new key of its own.
    pub(crate) fn new(id: String) -> Result<Self, Failure> {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| Failure::new(UNKEYED))?;
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| Failure::new(UNKEYED))?;
        Ok(Self { id, pair })
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// Its public key, in hex, as a destination's `interactions.key` takes
    /// it.
    pub(crate) fn key(&self) -> String {
        hex(self.pair.public_key().as_ref())
    }

    /// The interaction `id` Discord posts for a press of the button
    /// `custom` at `at`, its token one no webhook answers.
    pub(crate) fn press(&self, at: &Pressing<'_>, custom: &str, id: &str) -> Value {
        let (channel, kind) = at.channel;
        json!({
            "id": id,
            "application_id": self.id,
            "type": MESSAGE_COMPONENT,
            "data": { "custom_id": custom, "component_type": BUTTON },
            "guild_id": at.guild,
            "channel_id": channel,
            "channel": { "id": channel, "type": kind },
            "member": { "user": { "id": at.user }, "roles": [] },
            "token": format!("{UNANSWERABLE}{id}"),
            "version": VERSION,
            "message": { "id": at.message, "channel_id": channel },
        })
    }

    /// The PING `id` Discord posts to an Interactions Endpoint URL it is
    /// given.
    pub(crate) fn ping(&self, id: &str) -> Value {
        json!({
            "id": id,
            "application_id": self.id,
            "type": PING,
            "token": format!("{UNANSWERABLE}{id}"),
            "version": VERSION,
        })
    }

    /// `interaction` posted to `path` under `base`, signed as Discord signs
    /// one: `X-Signature-Ed25519`, in hex, over `X-Signature-Timestamp`, in
    /// Unix seconds, and the body as it is sent.
    pub(crate) fn post(
        &self,
        base: &str,
        path: &str,
        interaction: &Value,
    ) -> Result<Answer, Failure> {
        self.sent(base, path, interaction, interaction)
    }

    /// `interaction` posted as [`Application::post`] posts it, its signature
    /// made over another body, as Discord sends one when it checks that an
    /// endpoint refuses a signature that is not its own.
    pub(crate) fn forge(
        &self,
        base: &str,
        path: &str,
        interaction: &Value,
    ) -> Result<Answer, Failure> {
        self.sent(base, path, interaction, &json!({ "forged": interaction }))
    }

    fn sent(
        &self,
        base: &str,
        path: &str,
        interaction: &Value,
        signed: &Value,
    ) -> Result<Answer, Failure> {
        let timestamp = jiff::Timestamp::now().as_second().to_string();
        Api::new(base)?
            .header("x-signature-ed25519", &self.signature(&timestamp, signed))?
            .header("x-signature-timestamp", &timestamp)?
            .send("POST", path, &[], Body::Json(interaction))
    }

    /// Its signature, in hex, of `timestamp` and `interaction` as
    /// [`Body::Json`] sends it.
    fn signature(&self, timestamp: &str, interaction: &Value) -> String {
        hex(self
            .pair
            .sign(format!("{timestamp}{interaction}").as_bytes())
            .as_ref())
    }
}

/// That the endpoint at `path` under `base` passes the check Discord makes
/// of an Interactions Endpoint URL `application` is given, [`ENDPOINT_ROUNDS`]
/// times over, the PINGs' ids `first` and those after it: a PING signed over
/// another body refused `401`, then one `application` signs answered `200`
/// with a PONG in JSON.
pub(crate) fn endpoint_checked(
    application: &Application,
    base: &str,
    path: &str,
    first: u64,
) -> Result<(), Failure> {
    let answered = json!({ "type": PING });
    for id in first..first + ENDPOINT_ROUNDS {
        let ping = application.ping(&id.to_string());
        let forged = application.forge(base, path, &ping)?;
        ensure(forged.status == 401, || {
            format!(
                "{path} answered a PING signed over another body with {} {}, not 401",
                forged.status,
                forged.text()
            )
        })?;
        let answer = application.post(base, path, &ping)?;
        let kind = answer
            .kind
            .as_deref()
            .and_then(|kind| kind.split(';').next())
            .map(str::trim);
        ensure(
            answer.status == 200
                && kind == Some(JSON)
                && answer.json().ok().as_ref() == Some(&answered),
            || {
                format!(
                    "{path} answered a signed PING with {} {} {}, not 200 {JSON} {answered}",
                    answer.status,
                    kind.unwrap_or("untyped"),
                    answer.text()
                )
            },
        )?;
    }
    Ok(())
}

/// What an endpoint answers a press with at once: it works on the press
/// and answers it after, the answer seen by the presser alone.
pub(crate) fn deferred() -> Value {
    json!({ "type": DEFERRED, "data": { "flags": EPHEMERAL } })
}

fn id(message: &Value) -> Result<String, Failure> {
    message
        .pointer("/id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Failure::new("Discord answered a message with no id"))
}

fn embed(message: &Value, field: &str) -> String {
    message
        .pointer(&format!("/embeds/0/{field}"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The route key saying the channel is private, as the checks' channel is,
/// so it takes a private repository's events.
pub(crate) const PRIVATE: &str = "private = true\n";

/// A config posting to the channel by the bot on the route `route`, with
/// the route's own keys `extra`, keeping records in SQLite.
pub(crate) fn config(route: &str, channel: &str, extra: &str) -> String {
    config_over(&events::records(), route, channel, extra)
}

/// A config posting to the channel by the bot on the route `route`, with
/// the route's own keys `extra`, below `head`: the store and a source named
/// `live`.
pub(crate) fn config_over(head: &str, route: &str, channel: &str, extra: &str) -> String {
    events::config(
        head,
        &posting(""),
        route,
        &format!("channel = \"{channel}\"\n{extra}"),
    )
}

/// The keys of a destination posting by the bot, with its own keys `extra`.
pub(crate) fn posting(extra: &str) -> String {
    format!("kind = \"discord\"\ntoken = {{ secret = \"{TOKEN}\" }}\n{extra}")
}

fn doctor_posts(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let route = stamp.word();
    let place = Place::new(&config(&route, &bot.channel, ""))?;
    let marker = marker(&stamp);
    let ran = herald
        .run(
            &place,
            &["doctor", "--online", "--post"],
            &[Given::secret(&token), Given::secret(&marker)],
        )?
        .succeeded("doctor --online --post")?;
    let said = format!("A test message was posted on the route {route}");
    ensure(ran.out.contains(&said), || {
        format!("doctor did not say \"{said}\":\n{}", ran.out)
    })?;
    let posted = bot.posted(&stamp, "the test message", |message| {
        embed(message, "title") == "herald test message"
            && embed(message, "description").contains(&route)
    })?;
    let posted = id(&posted)?;
    let named = format!("{said} (post) as message {posted},");
    bot.delete(&bot.channel, &posted)?;
    ensure(ran.out.contains(&named), || {
        format!(
            "doctor did not name the message it posted, \"{named}\":\n{}",
            ran.out
        )
    })
}

fn announcement(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let route = stamp.word();
    let extra = "thread = { name = \"{{ event.title }}\" }\npin = true\nedits = \"release\"\nwithdraw = \"delete\"\n";
    let place = Place::new(&config(&route, &bot.channel, extra))?;
    let marker = marker(&stamp);
    let given = [Given::secret(&token), Given::secret(&marker)];
    let first = notes("First", PARAGRAPHS);
    announce(&herald, &place, (&stamp, Action::Published, &first), &given)?;
    let word = stamp.word();
    let post = bot.posted(&stamp, "the announcement", |message| {
        embed(message, "title") == word
    })?;
    let post_id = id(&post)?;
    let checked = threaded_pinned_edited(&bot, (&herald, &place, &given), &stamp, &post_id);
    let mut thread = checked.as_ref().ok().map(|(thread, _)| thread.clone());
    let withdrawn = checked.and_then(|thread| {
        announce(&herald, &place, (&stamp, Action::Deleted, ""), &given)?;
        ensure(bot.message(&bot.channel, &post_id)?.is_none(), || {
            format!("the post {post_id} is still there after the release was deleted")
        })?;
        for chunk in &thread.1 {
            ensure(bot.message(&thread.0, chunk)?.is_none(), || {
                format!("the thread's message {chunk} is still there after the release was deleted")
            })?;
        }
        Ok(())
    });
    cleaned(withdrawn, || {
        if let Some(post) = bot.message(&bot.channel, &post_id)? {
            thread = thread.or_else(|| {
                post.pointer("/thread/id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            });
            bot.delete(&bot.channel, &post_id)?;
        }
        thread.map_or(Ok(()), |thread| bot.delete_thread(&thread))
    })
}

/// A message of the bot's in a thread the bot archived, edited: Discord
/// takes the edit and the message reads as edited. herald edits a long
/// announcement's further parts in threads it may have archived.
fn archived_edit(env: &Env) -> Result<(), Failure> {
    let (bot, _) = Bot::of(env)?;
    let word = Stamp::new().word();
    let channel = bot.channel.clone();
    let starter = bot.send(
        "POST",
        &format!("/channels/{channel}/messages"),
        &json!({ "content": word }),
    )?;
    let starter = id(&starter)?;
    let mut thread = None;
    let checked = (|| {
        let opened = bot.send(
            "POST",
            &format!("/channels/{channel}/messages/{starter}/threads"),
            &json!({ "name": word }),
        )?;
        let opened = id(&opened)?;
        thread = Some(opened.clone());
        let part = bot.send(
            "POST",
            &format!("/channels/{opened}/messages"),
            &json!({ "content": format!("{word} part") }),
        )?;
        let part = id(&part)?;
        let archived = bot.send(
            "PATCH",
            &format!("/channels/{opened}"),
            &json!({ "archived": true }),
        )?;
        ensure(
            archived
                .pointer("/thread_metadata/archived")
                .and_then(Value::as_bool)
                == Some(true),
            || format!("the thread {opened} did not read as archived: {archived}"),
        )?;
        let edited = format!("{word} part, edited");
        let answer = bot.api.send(
            "PATCH",
            &format!("/channels/{opened}/messages/{part}"),
            &[],
            Body::Json(&json!({ "content": edited })),
        )?;
        ensure((200..300).contains(&answer.status), || {
            format!(
                "Discord refused the edit of the bot's message {part} in its archived thread {opened}: {} {}",
                answer.status,
                answer.text()
            )
        })?;
        let read = bot
            .message(&opened, &part)?
            .ok_or_else(|| Failure::new(format!("the message {part} is gone after its edit")))?;
        ensure(
            read.pointer("/content").and_then(Value::as_str) == Some(edited.as_str()),
            || format!("Discord took the edit of {part} but the message reads {read}"),
        )
    })();
    cleaned(checked, || {
        bot.delete(&channel, &starter)?;
        thread.map_or(Ok(()), |thread| bot.delete_thread(&thread))
    })
}

/// The thread's id and its messages' ids, once the post is shown to hold
/// its notes' first paragraphs, be pinned, carry a thread holding the rest,
/// and take the edited notes.
fn threaded_pinned_edited(
    bot: &Bot,
    (herald, place, given): (&Herald, &Place, &[Given<'_>]),
    stamp: &Stamp,
    post_id: &str,
) -> Result<(String, Vec<String>), Failure> {
    let post = bot
        .message(&bot.channel, post_id)?
        .ok_or_else(|| Failure::new(format!("the post {post_id} is gone")))?;
    ensure(
        embed(&post, "description").starts_with("First 0 word"),
        || {
            format!(
                "the post opens {:?}, not the notes' first paragraph",
                embed(&post, "description")
            )
        },
    )?;
    ensure(embed(&post, "url").starts_with(&stamp.page()), || {
        format!("the post links {:?}, not the release", embed(&post, "url"))
    })?;
    ensure(
        post.pointer("/pinned").and_then(Value::as_bool) == Some(true),
        || format!("the post {post_id} is not pinned"),
    )?;
    let thread = post
        .pointer("/thread/id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Failure::new(format!("the post {post_id} started no thread")))?;
    let held = eventually(SETTLE, "the notes' last paragraph in the thread", || {
        let held = bot.thread(&thread)?;
        let last = format!("First {} word", PARAGRAPHS - 1);
        Ok(held
            .iter()
            .any(|message| {
                message
                    .pointer("/content")
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.contains(&last))
            })
            .then_some(held))
    })?;
    let chunks = held
        .iter()
        .filter(|message| {
            message.pointer("/type").and_then(Value::as_u64) == Some(0)
                && message.pointer("/author/bot").and_then(Value::as_bool) == Some(true)
        })
        .map(id)
        .collect::<Result<Vec<_>, _>>()?;
    let edited = notes("Edited", 3);
    announce(herald, place, (stamp, Action::Edited, &edited), given)?;
    eventually(SETTLE, "the edited notes in the post", || {
        Ok(bot
            .message(&bot.channel, post_id)?
            .filter(|post| embed(post, "description").starts_with("Edited 0 word")))
    })?;
    Ok((thread, chunks))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snowflake_counts_from_discord_s_epoch() {
        assert_eq!(snowflake(EPOCH), 0);
        assert_eq!(snowflake(EPOCH + 1), 1 << 22);
        assert_eq!(snowflake(0), 0);
    }

    #[test]
    fn an_interaction_is_signed_over_its_timestamp_and_body() {
        let application = Application::new("1500000000000000001".to_owned()).unwrap();
        let interaction = json!({ "type": 3 });
        let signature = application.signature("1700000000", &interaction);
        let bytes = |hex: &str| {
            (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(hex.get(at..at + 2).unwrap(), 16).unwrap())
                .collect::<Vec<u8>>()
        };
        let key = bytes(&application.key());
        assert_eq!(key.len(), 32);
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(b"1700000000{\"type\":3}", &bytes(&signature))
            .unwrap();
    }

    #[test]
    fn a_ping_names_its_application_and_is_of_the_ping_type() {
        let application = Application::new("1500000000000000001".to_owned()).unwrap();
        let ping = application.ping("1500000000000000007");
        assert_eq!(ping["type"], PING);
        assert_eq!(ping["id"], "1500000000000000007");
        assert_eq!(ping["application_id"], "1500000000000000001");
    }

    #[test]
    fn a_press_names_its_post_its_presser_and_its_button() {
        let application = Application::new("1500000000000000001".to_owned()).unwrap();
        let at = Pressing {
            guild: "1500000000000000002",
            channel: ("1500000000000000003", 0),
            message: "1500000000000000004",
            user: "1500000000000000005",
        };
        let press = application.press(&at, "herald:review:abc", "1500000000000000006");
        assert_eq!(press["type"], 3);
        assert_eq!(press["application_id"], "1500000000000000001");
        assert_eq!(press["data"]["custom_id"], "herald:review:abc");
        assert_eq!(press["guild_id"], "1500000000000000002");
        assert_eq!(press["channel_id"], "1500000000000000003");
        assert_eq!(press["message"]["id"], "1500000000000000004");
        assert_eq!(press["member"]["user"]["id"], "1500000000000000005");
        assert_eq!(press["id"], "1500000000000000006");
    }

    #[test]
    fn the_config_names_the_route_and_channel() {
        let config = config("live-x", "123", "pin = true\n");
        assert!(config.contains("id = \"live-x\""));
        assert!(config.contains("channel = \"123\""));
        assert!(config.contains("title = \"{{ event.title }}\""));
        assert!(config.ends_with("template = \"live\"\nchannel = \"123\"\npin = true\n"));
    }
}
