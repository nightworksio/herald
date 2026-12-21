//! The announcement as `lunarlight_chat` cuts it into Adaptive Cards, and
//! the cards herald writes itself, in the message activity the Bot
//! Framework takes: the members mentioned after an announcement's parts,
//! and herald's answers to commands and presses.

use std::sync::Arc;

use herald_chat::{Cuts, linked, post, refusal, web};
use herald_core::{Announcement, AnswerButton, Profile, Wording, mention_label};
use lunarlight_chat::{
    Button, Error, MOST_BUTTONS, MOST_MENTION_NAME_CHARS, Mention, Post, Style, Target, Thread,
};
use serde_json::{Map, Value, json};

use crate::interact::{EXECUTE, SUBSCRIBE};
use crate::options::guid;
use crate::teams::TEAMS;

/// The content type of an Adaptive Card attachment, and of an invoke's
/// answer holding one.
pub(crate) const CARD: &str = "application/vnd.microsoft.card.adaptive";
/// The schema an Adaptive Card names.
const SCHEMA: &str = "http://adaptivecards.io/schemas/adaptive-card.json";
/// The lowest Adaptive Card version holding every element and property a
/// card of herald's own uses: `TextBlock` with `wrap`
/// (<https://github.com/microsoft/AdaptiveCards/blob/main/schemas/1.1.0/adaptive-card.json>
/// marks neither newer than 1.0).
const VERSION: &str = "1.0";
/// The Adaptive Card version a card holding an `Action.Execute` names:
/// Teams takes the action from cards of 1.5
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/universal-actions-for-adaptive-cards/work-with-universal-actions-for-adaptive-cards>,
/// "Schema for Universal Actions for Adaptive Cards").
const EXECUTING: &str = "1.5";

/// What a bot's cards carry beyond an announcement: the label its mentions
/// show, where it mentions, the subscribe button's label, where its route
/// offers one, and the wording of the buttons that act, where it posts
/// them (ADR-0098).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Offers<'a> {
    pub(crate) mentioned: Option<&'a str>,
    pub(crate) button: Option<&'a str>,
    pub(crate) acting: Option<&'a Wording>,
}

impl Offers<'_> {
    /// What a card carries where it mentions no one and offers nothing.
    pub(crate) const NONE: Offers<'static> = Offers {
        mentioned: None,
        button: None,
        acting: None,
    };
}

/// `body`, where it fits the `most` bytes of UTF-16 the Bot Framework takes
/// in a message; why not otherwise.
pub(crate) fn fitted(body: String, most: usize) -> Result<String, String> {
    let size = body.encode_utf16().count().saturating_mul(2);
    if size > most {
        return Err(format!(
            "the card is {size} bytes as UTF-16, more than the {most} {TEAMS} takes in a message"
        ));
    }
    Ok(body)
}

/// `announcement` cut into the messages `target` sends, held to `profile`:
/// its title, its text, a button to each of its kind's links, or else its
/// link shown, the members it mentions first, the subscribe button and the
/// buttons that act, as `offers` says; the cut `cuts` remembers, where it is
/// this one.
///
/// # Errors
///
/// Why it is not cut, as herald says a refusal.
pub(crate) fn thread(
    cuts: &Cuts,
    target: &Target,
    announcement: &Announcement,
    profile: &Profile,
    offers: Offers<'_>,
) -> Result<Arc<Thread>, String> {
    posted(announcement, offers)
        .and_then(|post| cuts.cut(target, post, profile))
        .map_err(|error| refusal(&error))
}

fn posted(announcement: &Announcement, offers: Offers<'_>) -> Result<Post, Error> {
    let acting = acting(announcement, offers)?;
    let mut post = linked(
        post(announcement)?,
        &announcement.buttons,
        &Wording::default(),
        MOST_BUTTONS.saturating_sub(acting.len()),
    );
    if let Some(link) = &announcement.link
        && announcement.buttons.is_empty()
    {
        post = post.link(&web(link))?;
    }
    if let Some(label) = offers.mentioned {
        post = named(
            &announcement.mentioned,
            (label, announcement.named.as_deref()),
        )
        .into_iter()
        .fold(post, |post, (user, name)| {
            post.mention(Mention::user(user).named(&name))
        });
    }
    Ok(acting.into_iter().fold(post, Post::button))
}

/// The subscribe button, where `offers` holds one, then a button for each
/// offer `announcement` carries, labelled as its verb is worded and naming
/// its offer as its verb, where `offers` words them (ADR-0098).
fn acting(announcement: &Announcement, offers: Offers<'_>) -> Result<Vec<Button>, Error> {
    let subscribe = offers.button.map(|label| {
        Button::action(label, SUBSCRIBE, Style::Secondary)?
            .value(&json!({ "project": announcement.project }).to_string())
    });
    let offered = offers
        .acting
        .zip(announcement.acts.as_ref())
        .into_iter()
        .flat_map(|(wording, acts)| {
            acts.offered.iter().map(|offered| {
                Button::action(&wording.label(offered), &offered.button(), Style::Secondary)
            })
        });
    subscribe.into_iter().chain(offered).collect()
}

/// Each of `users` that is a Microsoft Entra object id and the name its
/// mention shows: the first `named`, the `[people]` name of the person the
/// event names, where it is given and a mention may hold it, and each other
/// `label` and a number (ADR-0115).
fn named<'a>(users: &'a [String], (label, named): (&str, Option<&str>)) -> Vec<(&'a str, String)> {
    let mut numbers = 1..;
    let named = named
        .filter(|named| mention_label(named) && named.chars().count() <= MOST_MENTION_NAME_CHARS);
    users
        .iter()
        .filter(|user| guid(user))
        .enumerate()
        .map(|(at, user)| {
            let name = named.filter(|_| at == 0).map_or_else(
                || format!("{label} {}", numbers.next().unwrap_or_default()),
                ToOwned::to_owned,
            );
            (user.as_str(), name)
        })
        .collect()
}

fn text(text: &str) -> Value {
    json!({ "type": "TextBlock", "text": text, "wrap": true })
}

/// The card mentioning `users`, those of one list mentioned after an
/// announcement's parts, each labelled `label` and numbered; one saying
/// nothing where none of them is a Microsoft Entra object id.
pub(crate) fn mentioning(users: &[String], label: &str) -> Value {
    let (written, entities): (Vec<String>, Vec<Value>) = named(users, (label, None))
        .into_iter()
        .map(|(user, name)| {
            let text = format!("<at>{name}</at>");
            let entity = json!({
                "type": "mention",
                "text": text,
                "mentioned": { "id": user, "name": name },
            });
            (text, entity)
        })
        .unzip();
    card(&[text(&written.join(" "))], entities)
}

/// The message holding one Adaptive Card of `body` and the mention
/// `entities`.
fn card(body: &[Value], entities: Vec<Value>) -> Value {
    json!({
        "type": "message",
        "attachments": [{
            "contentType": CARD,
            "contentUrl": null,
            "content": content(body, Vec::new(), entities),
        }],
    })
}

/// The card answering a press with `said` and `button`, which Teams shows
/// the presser alone in place of the post's card (ADR-0107).
pub(crate) fn pressed(said: &str, button: &AnswerButton) -> Value {
    let action = json!({ "type": EXECUTE, "title": button.label, "verb": button.id });
    content(&[text(said)], vec![action], Vec::new())
}

/// An Adaptive Card holding `body`, `actions`, each an `Action.Execute`, and
/// the mentions `entities`.
fn content(body: &[Value], actions: Vec<Value>, entities: Vec<Value>) -> Value {
    let mut content = Map::new();
    content.insert("$schema".to_owned(), json!(SCHEMA));
    content.insert("type".to_owned(), json!("AdaptiveCard"));
    content.insert(
        "version".to_owned(),
        json!(if actions.is_empty() {
            VERSION
        } else {
            EXECUTING
        }),
    );
    content.insert("body".to_owned(), Value::Array(body.to_vec()));
    if !actions.is_empty() {
        content.insert("actions".to_owned(), Value::Array(actions));
    }
    if !entities.is_empty() {
        content.insert(
            "msteams".to_owned(),
            json!({ "entities": Value::Array(entities) }),
        );
    }
    Value::Object(content)
}

/// The card of one part of herald's answer to a command.
pub(crate) fn answer(part: &str) -> Value {
    card(&[text(part)], Vec::new())
}

#[cfg(test)]
mod tests;
