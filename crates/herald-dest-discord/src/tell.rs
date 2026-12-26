//! A press's step told in one line by the bot: in the post's thread, the
//! thread started from the post where it has none, or as a reply to the
//! post in its channel (ADR-0108).

use herald_chat::Untaken;
use herald_core::{ActLine, Declined, Facts, Sent, status};
use herald_kinds::Telling;
use herald_ports::{Answering as _, Unread};
use lunarlight_chat::Target;
use lunarlight_http::{Http, Method, Request, Response};
use lunarlight_secret::Secret;
use serde_json::{Map, Value, json};

use crate::acts::Act;
use crate::asked::failed;
use crate::discord::Discord;
use crate::post::threadable;
use crate::request::{channel, endpoint, json, recorded};
use crate::target::placed;

/// The body of a message holding `telling`'s line and mentioning no one,
/// a reply to the post where `reply` says.
fn body(telling: &Telling<'_>, reply: bool) -> Value {
    let mut body = Map::new();
    body.insert("content".to_owned(), json!(telling.text.body()));
    body.insert("allowed_mentions".to_owned(), json!({ "parse": [] }));
    body.extend(reply.then(|| {
        (
            "message_reference".to_owned(),
            json!({ "message_id": telling.post }),
        )
    }));
    Value::Object(body)
}

/// The request posting `body` to the channel or thread `channel`.
fn posted(discord: &Discord, channel: &str, body: &Value) -> Result<Request, Declined> {
    Ok(json(
        Method::Post,
        endpoint(&discord.api, &["channels", channel, "messages"])?,
        discord.credential.bot(),
        body.to_string(),
    ))
}

/// How a line is told: the target that reads each answer, the request
/// posting the line, and the one starting the post's thread for it where
/// the line goes there.
struct Told {
    target: Target,
    line: Request,
    start: Option<Request>,
}

fn planned(
    discord: &Discord,
    token: &Secret<String>,
    telling: &Telling<'_>,
) -> Result<Told, Untaken> {
    let post = recorded(telling.post)?;
    let channel = channel(discord)?;
    let target = placed(discord, token, channel)?;
    let (line, start) = match telling.line {
        ActLine::Reply => (posted(discord, channel, &body(telling, true))?, None),
        ActLine::Thread | ActLine::Channel | ActLine::None => (
            posted(discord, telling.post, &body(telling, false))?,
            Some(target.open_thread(&post, &threadable(telling.name))?),
        ),
    };
    Ok(Told {
        target,
        line,
        start,
    })
}

/// The requests telling `telling`'s line as the bot whose token is `token`,
/// each sent once the one before it answered: the line, and where its line
/// is `thread` and Discord knows no thread of the post, the thread started
/// and the line again.
///
/// # Errors
///
/// When a request got no response at all.
pub(crate) async fn told<H: Http + ?Sized>(
    discord: &Discord,
    token: &Secret<String>,
    http: &H,
    telling: &Telling<'_>,
) -> Result<Sent, Unread> {
    let told = match planned(discord, token, telling) {
        Ok(told) => told,
        Err(untaken) => return Ok(Sent::Refused(untaken.to_string())),
    };
    let read = |act: Act, response: &Response| match told.target.read(response) {
        Ok(_) => Sent::Landed(Facts::default()),
        Err(error) => failed(&error, Some(act), discord.waits),
    };
    let act = match telling.line {
        ActLine::Reply => Act::Reply,
        ActLine::Thread | ActLine::Channel | ActLine::None => Act::TellInThread,
    };
    let first = http.answer(told.line.clone()).await?;
    let (Some(start), status::NOT_FOUND) = (told.start, first.status) else {
        return Ok(read(act, &first));
    };
    let start = read(Act::OpenThreadToTell, &http.answer(start).await?);
    Ok(match (read(act, &http.answer(told.line).await?), start) {
        (Sent::Landed(facts), _) => Sent::Landed(facts),
        (unsent, Sent::Landed(_)) => unsent,
        (_, unstarted) => unstarted,
    })
}
