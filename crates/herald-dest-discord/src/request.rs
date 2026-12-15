use herald_core::media;
use herald_core::{
    Announcement, Button, Chore, Declined, Delivery, Entry, Phrase, Step, Wording, digest,
    unreserved,
};
use herald_ports::Credential;
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Map, Value, json};

use crate::discord::{DISCORD, Discord};
use crate::interact::subscribe_button;
use crate::interactions::{SNOWFLAKE_DIGITS, Subscribe, snowflake};
use crate::revise;

/// The path of `segments` under Discord's API, each through the one
/// segment encoder: the one place herald writes a Discord path, so no id
/// read from the config, the store or an answer reaches another path
/// (ADR-0067).
///
/// # Errors
///
/// Where a segment is empty, `.` or `..`: the step is declined.
pub(crate) fn path(segments: &[&str]) -> Result<String, Declined> {
    segments
        .iter()
        .try_fold(String::new(), |mut path, segment| {
            path.push('/');
            path.push_str(&Declined::segment(segment, UNNAMED)?);
            Ok(path)
        })
}

/// What a segment of a Discord path is called where it names nothing.
const UNNAMED: &str = "Discord id in the request's path";

/// Why a recorded message is not used: it is not digits alone.
const MALFORMED_MESSAGE: Declined = Declined::Malformed("Discord message id");
/// Why a recorded thread is not used: it is not digits alone.
const MALFORMED_THREAD: Declined = Declined::Malformed("Discord thread id");

/// Whether `id`, recorded from Discord's own answer, can name one segment
/// of a Discord path: digits alone, no longer than a snowflake.
fn numeric(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= *SNOWFLAKE_DIGITS.end()
        && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// The message id `id` recorded, where it is digits alone.
pub(crate) fn recorded(id: &str) -> Result<&str, Declined> {
    numeric(id).then_some(id).ok_or(MALFORMED_MESSAGE)
}

/// The URL of `segments` under the API root `api`.
pub(crate) fn endpoint(api: &str, segments: &[&str]) -> Result<SecretText, Declined> {
    Ok(SecretText::plain(format!("{api}{}", path(segments)?)))
}

/// The flag of a forum post pinned to the top of its forum.
pub(crate) const PINNED: u64 = 2;
/// A row of message components.
pub(crate) const ACTION_ROW: u8 = 1;
/// The most buttons a row holds.
const ROW_BUTTONS: usize = 5;
/// The longest address a link button takes.
const BUTTON_URL: usize = 512;
/// A button component.
pub(crate) const COMPONENT_BUTTON: u8 = 2;
/// The style of a button that opens a link.
const BUTTON_STYLE_LINK: u8 = 5;
/// The style of a button that asks something of herald.
const BUTTON_STYLE_SECONDARY: u8 = 2;
/// The style of a button that acts on the forge: Discord's primary.
pub(crate) const BUTTON_STYLE_PRIMARY: u8 = 1;
/// The longest deduplication key Discord takes, in a message's `nonce`.
const KEY_LENGTH: usize = 25;
pub(crate) const USER_AGENT: &str = concat!(
    "DiscordBot (",
    herald_core::repository!(),
    ", ",
    herald_core::version!(),
    ")"
);

/// Why a webhook cannot take a step.
pub(crate) const fn webhook_cannot(what: &'static str) -> Declined {
    Declined::WebhookCannot {
        platform: DISCORD,
        what,
    }
}

/// Why a bot with no channel cannot take a step.
pub(crate) const NO_CHANNEL: Declined = Declined::NoChannel { platform: DISCORD };
/// Why Discord takes no delivery to an inbox.
const NO_INBOX: Declined = Declined::Cannot {
    platform: DISCORD,
    what: "deliver to an inbox",
};

/// A request to Discord, sent as the bot where `bot` holds its token.
pub(crate) fn bare(method: Method, url: SecretText, bot: Option<&Secret<String>>) -> Request {
    let request =
        herald_ports::request(method, url).header("User-Agent", SecretText::plain(USER_AGENT));
    match bot {
        Some(token) => request.header(
            "Authorization",
            SecretText::plain("Bot ").and_secret(token.clone()),
        ),
        None => request,
    }
}

/// A request to Discord carrying `body` as JSON, sent as the bot where
/// `bot` holds its token.
pub(crate) fn json(
    method: Method,
    url: SecretText,
    bot: Option<&Secret<String>>,
    body: String,
) -> Request {
    bare(method, url, bot)
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(body)
}

pub(crate) fn message(
    discord: &Discord,
    announcement: &Announcement,
    delivery: &Delivery,
    deduplicated: bool,
    subscribe: Option<&Subscribe>,
) -> Value {
    let look = discord.look;
    let roles: Vec<&str> = delivery
        .mentions
        .roles
        .iter()
        .map(herald_core::RoleId::as_str)
        .collect();
    let users: Vec<&str> = announcement
        .mentioned
        .iter()
        .map(String::as_str)
        .filter(|user| snowflake(user))
        .collect();
    let content: Vec<String> = roles
        .iter()
        .map(|role| format!("<@&{role}>"))
        .chain(users.iter().map(|user| format!("<@{user}>")))
        .collect();
    let mut embed = Map::new();
    embed.insert("title".to_owned(), json!(announcement.title.plain()));
    embed.insert(
        "description".to_owned(),
        json!(
            announcement
                .parts
                .first()
                .map(|part| part.body.as_str())
                .unwrap_or_default()
        ),
    );
    embed.insert(
        "color".to_owned(),
        json!(
            if announcement.prerelease {
                look.prerelease
            } else {
                look.release
            }
            .0
        ),
    );
    embed.insert(
        "timestamp".to_owned(),
        json!(announcement.occurred.to_string()),
    );
    embed.extend(
        announcement
            .link
            .iter()
            .map(|link| ("url".to_owned(), json!(announcement.marks.on(link)))),
    );
    let key = announcement.key.to_string();
    let mut body = Map::new();
    body.insert("content".to_owned(), json!(content.join(" ")));
    body.insert("embeds".to_owned(), json!([embed]));
    body.extend(
        buttons(&discord.wording, announcement, subscribe)
            .map(|components| ("components".to_owned(), components)),
    );
    let mut allowed = Map::new();
    allowed.insert("parse".to_owned(), json!([]));
    allowed.insert("roles".to_owned(), json!(roles));
    allowed.extend((!users.is_empty()).then(|| ("users".to_owned(), json!(users))));
    body.insert("allowed_mentions".to_owned(), Value::Object(allowed));
    body.extend(deduplicated.then(|| {
        (
            "nonce".to_owned(),
            json!(key.chars().take(KEY_LENGTH).collect::<String>()),
        )
    }));
    body.extend(deduplicated.then(|| ("enforce_nonce".to_owned(), json!(true))));
    Value::Object(body)
}

fn buttons(
    wording: &Wording,
    announcement: &Announcement,
    subscribe: Option<&Subscribe>,
) -> Option<Value> {
    let subscribing = subscribe
        .filter(|subscribe| subscribe.button)
        .and_then(|_| subscribe_button(&announcement.project))
        .map(|id| json!({ "type": COMPONENT_BUTTON, "style": BUTTON_STYLE_SECONDARY, "label": wording.text(Phrase::SubscribeButton), "custom_id": id }));
    let buttons: Vec<Value> = announcement
        .buttons
        .iter()
        .filter(|button| fits(button))
        .map(|button| json!({ "type": COMPONENT_BUTTON, "style": BUTTON_STYLE_LINK, "label": button.label(wording), "url": button.url }))
        .chain(subscribing)
        .chain(acting(wording, announcement))
        .collect();
    (!buttons.is_empty()).then(|| {
        buttons
            .chunks(ROW_BUTTONS)
            .map(|row| json!({ "type": ACTION_ROW, "components": row }))
            .collect()
    })
}

/// A button for each offer `announcement` carries, labelled as `wording`
/// words its verb, each naming its offer (ADR-0098).
fn acting<'a>(
    wording: &'a Wording,
    announcement: &'a Announcement,
) -> impl Iterator<Item = Value> + 'a {
    announcement
        .acts
        .iter()
        .flat_map(|acts| &acts.offered)
        .map(|offered| json!({ "type": COMPONENT_BUTTON, "style": BUTTON_STYLE_PRIMARY, "label": wording.label(offered), "custom_id": offered.button() }))
}

/// Whether Discord takes a link button to where `button` leads.
fn fits(button: &Button) -> bool {
    button.url.len() <= BUTTON_URL
}

pub(crate) fn thread_name(announcement: &Announcement) -> String {
    announcement
        .thread
        .clone()
        .unwrap_or_else(|| announcement.title.plain().to_owned())
}

/// The overflow chunk `index` of `announcement`. A bot's chunk carries a
/// nonce of its own, so Discord takes it once however often it is sent, of
/// the revision its `entry` brings the post to; a webhook takes none.
pub(crate) fn chunk(announcement: &Announcement, index: u32, entry: Option<&Entry>) -> Value {
    let part = announcement.part(index);
    let mut body = Map::new();
    body.insert(
        "content".to_owned(),
        json!(part.map(|part| part.body.as_str()).unwrap_or_default()),
    );
    body.insert("allowed_mentions".to_owned(), json!({ "parse": [] }));
    if let Some(entry) = entry {
        body.insert(
            "nonce".to_owned(),
            json!(chunk_nonce(announcement, index, entry)),
        );
        body.insert("enforce_nonce".to_owned(), json!(true));
    }
    Value::Object(body)
}

/// The nonce of a bot's overflow chunk `index`: a digest of the
/// announcement's key, the index and the revision `entry` brings the post
/// to where it records one, as long as Discord takes.
fn chunk_nonce(announcement: &Announcement, index: u32, entry: &Entry) -> String {
    let revised = entry
        .revision
        .as_ref()
        .map(|revision| format!("/{}", revision.digest))
        .unwrap_or_default();
    digest(&format!("{}/{index}{revised}", announcement.key))
        .chars()
        .take(KEY_LENGTH)
        .collect()
}

pub(crate) fn posted(entry: &Entry) -> Result<&str, Declined> {
    entry
        .message(&Step::Post)
        .ok_or(Declined::Missing("the announcement's message"))
        .and_then(recorded)
}

/// The thread `entry` records, where it records one; refused where it is
/// not digits alone, rather than posting outside it.
pub(crate) fn thread(entry: &Entry) -> Result<Option<&str>, Declined> {
    [Step::OpenThread, Step::Post]
        .iter()
        .filter_map(|step| entry.facts(step))
        .find_map(|facts| facts.thread.as_deref())
        .filter(|thread| !thread.is_empty())
        .map(|thread| numeric(thread).then_some(thread).ok_or(MALFORMED_THREAD))
        .transpose()
}

pub(crate) fn step(
    discord: &Discord,
    step: &Step,
    announcement: &Announcement,
    delivery: &Delivery,
    entry: &Entry,
) -> Result<Request, Declined> {
    match &discord.credential {
        Credential::Webhook(url) => webhook(discord, url, step, announcement, delivery, entry),
        Credential::Bot(_) => bot(discord, step, announcement, delivery, entry),
    }
}

fn webhook(
    discord: &Discord,
    url: &Secret<String>,
    step: &Step,
    announcement: &Announcement,
    delivery: &Delivery,
    entry: &Entry,
) -> Result<Request, Declined> {
    let forum = discord.route.forum;
    match step {
        Step::Post => {
            let mut body = message(discord, announcement, delivery, false, None);
            if let (true, Value::Object(fields)) = (forum, &mut body) {
                fields.insert("thread_name".to_owned(), json!(thread_name(announcement)));
            }
            Ok(json(
                Method::Post,
                SecretText::secret(url.clone()).and("?wait=true&with_components=true"),
                None,
                body.to_string(),
            ))
        }
        Step::Chunk(index) => {
            let target = match thread(entry)? {
                Some(thread) => SecretText::secret(url.clone())
                    .and(format!("?wait=true&thread_id={}", unreserved(thread))),
                None => SecretText::secret(url.clone()).and("?wait=true"),
            };
            Ok(json(
                Method::Post,
                target,
                None,
                chunk(announcement, *index, None).to_string(),
            ))
        }
        Step::Crosspost => Err(webhook_cannot("crosspost")),
        Step::OpenThread => Err(webhook_cannot("open a thread from a message")),
        Step::Pin => Err(webhook_cannot("pin")),
        Step::Unpin => Err(webhook_cannot("unpin")),
        Step::Edit { part, .. } => {
            revise::webhook_edit(discord, url, *part, announcement, delivery, entry)
        }
        Step::Delete(part) => revise::webhook_delete(url, *part, entry),
        Step::Rename(_) => Err(webhook_cannot("rename a thread")),
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => Err(NO_INBOX),
    }
}

fn bot(
    discord: &Discord,
    step: &Step,
    announcement: &Announcement,
    delivery: &Delivery,
    entry: &Entry,
) -> Result<Request, Declined> {
    let channel = channel(discord)?;
    let api = &discord.api;
    let bot = discord.credential.bot();
    match step {
        Step::Post => bot_post(discord, channel, announcement, delivery),
        Step::Crosspost => {
            let message = posted(entry)?;
            let url = endpoint(
                api,
                &["channels", channel, "messages", message, "crosspost"],
            )?;
            Ok(bare(Method::Post, url, bot))
        }
        Step::OpenThread => {
            let message = posted(entry)?;
            open_thread(discord, channel, message, &thread_name(announcement))
        }
        Step::Chunk(index) => {
            let target = thread(entry)?.unwrap_or(channel);
            let url = endpoint(api, &["channels", target, "messages"])?;
            Ok(json(
                Method::Post,
                url,
                bot,
                chunk(announcement, *index, Some(entry)).to_string(),
            ))
        }
        Step::Pin => pin(discord, channel, posted(entry)?),
        Step::Unpin => {
            posted(entry)?;
            let earlier = announcement
                .replaces
                .as_deref()
                .ok_or(Declined::Missing("the route's earlier pin"))?;
            unpin(discord, channel, earlier)
        }
        Step::Edit { part, .. } => {
            revise::bot_edit(discord, channel, *part, announcement, delivery, entry)
        }
        Step::Delete(part) => revise::bot_delete(discord, channel, *part, entry),
        Step::Rename(_) => revise::bot_rename(discord, announcement, entry),
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => Err(NO_INBOX),
    }
}

/// The bot's post of `announcement` to `channel`: a message, or in a forum a
/// post of its own.
fn bot_post(
    discord: &Discord,
    channel: &str,
    announcement: &Announcement,
    delivery: &Delivery,
) -> Result<Request, Declined> {
    let api = &discord.api;
    let bot = discord.credential.bot();
    let subscribe = discord.route.subscribe.as_ref();
    if discord.route.forum {
        let name = thread_name(announcement);
        let body = json!({
            "name": name,
            "auto_archive_duration": discord.look.archive_after.minutes(),
            "message": message(discord, announcement, delivery, false, subscribe),
        });
        return Ok(json(
            Method::Post,
            endpoint(api, &["channels", channel, "threads"])?,
            bot,
            body.to_string(),
        ));
    }
    let url = endpoint(api, &["channels", channel, "messages"])?;
    let body = message(discord, announcement, delivery, true, subscribe);
    Ok(json(Method::Post, url, bot, body.to_string()))
}

/// The bot's thread opened from the message `message` in `channel`, named
/// `name`.
pub(crate) fn open_thread(
    discord: &Discord,
    channel: &str,
    message: &str,
    name: &str,
) -> Result<Request, Declined> {
    let api = &discord.api;
    let body =
        json!({ "name": name, "auto_archive_duration": discord.look.archive_after.minutes() });
    let url = endpoint(api, &["channels", channel, "messages", message, "threads"])?;
    Ok(json(
        Method::Post,
        url,
        discord.credential.bot(),
        body.to_string(),
    ))
}

/// The bot's pin of the message `message` in `channel`, or of the post
/// `message` in a forum.
fn pin(discord: &Discord, channel: &str, message: &str) -> Result<Request, Declined> {
    let api = &discord.api;
    let bot = discord.credential.bot();
    if discord.route.forum {
        let url = endpoint(api, &["channels", message])?;
        return Ok(json(
            Method::Patch,
            url,
            bot,
            json!({ "flags": PINNED }).to_string(),
        ));
    }
    let url = endpoint(api, &["channels", channel, "messages", "pins", message])?;
    Ok(bare(Method::Put, url, bot))
}

/// The route's channel, which a bot needs.
pub(crate) fn channel(discord: &Discord) -> Result<&str, Declined> {
    discord
        .route
        .channel
        .as_deref()
        .filter(|channel| !channel.is_empty())
        .ok_or(NO_CHANNEL)
}

pub(crate) fn get(discord: &Discord, path: &str) -> Request {
    let url = format!("{}{path}", discord.api);
    bare(
        Method::Get,
        SecretText::plain(url),
        discord.credential.bot(),
    )
}

pub(crate) fn unpin(discord: &Discord, channel: &str, message: &str) -> Result<Request, Declined> {
    let api = &discord.api;
    let bot = discord.credential.bot();
    if discord.route.forum {
        let url = endpoint(api, &["channels", message])?;
        return Ok(json(
            Method::Patch,
            url,
            bot,
            json!({ "flags": 0 }).to_string(),
        ));
    }
    let url = endpoint(api, &["channels", channel, "messages", "pins", message])?;
    Ok(bare(Method::Delete, url, bot))
}

pub(crate) fn chore(
    discord: &Discord,
    housekeeping: Chore,
    thread: &str,
) -> Result<Vec<Request>, Declined> {
    let Some(bot) = discord.credential.bot() else {
        return Err(webhook_cannot("archive or lock a thread"));
    };
    let bodies = match housekeeping {
        Chore::Archive => vec![json!({ "archived": true })],
        Chore::Lock => vec![
            json!({ "archived": false, "locked": true }),
            json!({ "archived": true }),
        ],
    };
    let url = endpoint(&discord.api, &["channels", thread])?;
    Ok(bodies
        .iter()
        .map(|body| json(Method::Patch, url.clone(), Some(bot), body.to_string()))
        .collect())
}
