//! Discord: a test message by `herald doctor --online --post`, and an
//! announcement threaded, pinned, edited and withdrawn, each read back
//! through the bot's own API.

use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::wait::{SETTLE, eventually};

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
        &format!("kind = \"discord\"\ntoken = {{ secret = \"{TOKEN}\" }}\n"),
        route,
        &format!("channel = \"{channel}\"\n{extra}"),
    )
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
    fn the_config_names_the_route_and_channel() {
        let config = config("live-x", "123", "pin = true\n");
        assert!(config.contains("id = \"live-x\""));
        assert!(config.contains("channel = \"123\""));
        assert!(config.contains("title = \"{{ event.title }}\""));
        assert!(config.ends_with("template = \"live\"\nchannel = \"123\"\npin = true\n"));
    }
}
