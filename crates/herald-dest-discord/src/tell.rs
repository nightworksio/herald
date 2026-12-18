//! A press's step told in one line by the bot: in the post's thread, the
//! thread started from the post where it has none, or as a reply to the
//! post in its channel (ADR-0108).

use herald_core::{ActLine, Declined, Facts, Sent, status};
use herald_kinds::Telling;
use herald_ports::{Answering as _, Unread};
use lunarlight_http::{Http, Method, Request, Response};
use serde_json::{Map, Value, json};

use crate::acts::Act;
use crate::discord::Discord;
use crate::read::refusal;
use crate::request::{channel, endpoint, json, open_thread, recorded};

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

/// What Discord's `response` to the bot's `act` says of a line.
fn read(discord: &Discord, act: Act, response: &Response) -> Sent {
    refusal(response, discord.waits, Some(act)).unwrap_or_else(|| Sent::Landed(Facts::default()))
}

/// The requests telling `telling`'s line, each sent once the one before it
/// answered: the line, and where its line is `thread` and Discord knows no
/// thread of the post, the thread started and the line again.
///
/// # Errors
///
/// When a request got no response at all.
pub(crate) async fn told<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    telling: &Telling<'_>,
) -> Result<Sent, Unread> {
    let planned = recorded(telling.post).and_then(|post| {
        let channel = channel(discord)?;
        Ok(match telling.line {
            ActLine::Reply => (posted(discord, channel, &body(telling, true))?, None),
            ActLine::Thread | ActLine::Channel | ActLine::None => (
                posted(discord, post, &body(telling, false))?,
                Some(open_thread(discord, channel, post, telling.name)?),
            ),
        })
    });
    let (line, start) = match planned {
        Ok(planned) => planned,
        Err(declined) => return Ok(Sent::Refused(declined.to_string())),
    };
    let act = match telling.line {
        ActLine::Reply => Act::Reply,
        ActLine::Thread | ActLine::Channel | ActLine::None => Act::TellInThread,
    };
    let first = http.answer(line.clone()).await?;
    let (Some(start), status::NOT_FOUND) = (start, first.status) else {
        return Ok(read(discord, act, &first));
    };
    let start = read(discord, Act::OpenThreadToTell, &http.answer(start).await?);
    Ok(
        match (read(discord, act, &http.answer(line).await?), start) {
            (Sent::Landed(facts), _) => Sent::Landed(facts),
            (unsent, Sent::Landed(_)) => unsent,
            (_, unstarted) => unstarted,
        },
    )
}
