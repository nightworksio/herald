//! The Adaptive Cards herald posts, in the message activity both a
//! Workflows webhook and the Bot Framework take.

use herald_core::{Announcement, AnswerButton, Wording, mention_label, safe_url};
use serde_json::{Map, Value, json};

use crate::interact::{EXECUTE, SUBSCRIBE};
use crate::options::guid;
use crate::teams::{MARKUP, TEAMS};

/// The content type of an Adaptive Card attachment, and of an invoke's
/// answer holding one.
pub(crate) const CARD: &str = "application/vnd.microsoft.card.adaptive";
/// The schema an Adaptive Card names.
const SCHEMA: &str = "http://adaptivecards.io/schemas/adaptive-card.json";
/// The lowest Adaptive Card version holding every element and property a
/// card of herald's uses: `TextBlock` with `size`, `weight` and `wrap`,
/// and `Action.OpenUrl` (<https://github.com/microsoft/AdaptiveCards/blob/main/schemas/1.1.0/adaptive-card.json>
/// marks none of them newer than 1.0).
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

/// How a message's size is counted against what it may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Measured {
    /// In bytes, as a Workflows webhook counts it.
    Bytes(usize),
    /// In bytes of its UTF-16 encoding, as the Bot Framework counts it.
    Utf16(usize),
}

impl Measured {
    /// `body`, where it fits; why not otherwise.
    pub(crate) fn fitted(self, body: String) -> Result<String, String> {
        let (size, most, unit) = match self {
            Self::Bytes(most) => (body.len(), most, "bytes"),
            Self::Utf16(most) => (
                body.encode_utf16().count().saturating_mul(2),
                most,
                "bytes as UTF-16",
            ),
        };
        if size > most {
            return Err(format!(
                "the card is {size} {unit}, more than the {most} {TEAMS} takes in a message"
            ));
        }
        Ok(body)
    }
}

fn text(text: &str) -> Value {
    json!({ "type": "TextBlock", "text": text, "wrap": true })
}

/// The mentions of `users` as card text and its entities, where any is a
/// Microsoft Entra object id: the first labelled `named`, the `[people]`
/// name of the person the event names, where it is given and a mention
/// may hold it, and each other labelled `label` and numbered (ADR-0115).
fn mentioning(
    users: &[String],
    (label, named): (&str, Option<&str>),
) -> Option<(Value, Vec<Value>)> {
    let mut numbers = 1..;
    let (written, entities): (Vec<String>, Vec<Value>) = users
        .iter()
        .filter(|user| guid(user))
        .enumerate()
        .map(|(at, user)| {
            let name = named
                .filter(|named| at == 0 && mention_label(named))
                .map_or_else(
                    || format!("{label} {}", numbers.next().unwrap_or_default()),
                    ToOwned::to_owned,
                );
            let text = format!("<at>{name}</at>");
            let entity = json!({
                "type": "mention",
                "text": text,
                "mentioned": { "id": user, "name": name },
            });
            (text, entity)
        })
        .unzip();
    (!written.is_empty()).then(|| (text(&written.join(" ")), entities))
}

/// The message holding one Adaptive Card of `body`, `actions` and the
/// mention `entities`.
fn card(body: &[Value], actions: Vec<Value>, entities: Vec<Value>) -> Value {
    json!({
        "type": "message",
        "attachments": [{
            "contentType": CARD,
            "contentUrl": null,
            "content": content(body, actions, entities),
        }],
    })
}

/// The card answering a press with `said` and `button`, which Teams shows
/// the presser alone in place of the post's card (ADR-0107).
pub(crate) fn pressed(said: &str, button: &AnswerButton) -> Value {
    let action = json!({ "type": EXECUTE, "title": button.label, "verb": button.id });
    content(&[text(said)], vec![action], Vec::new())
}

/// An Adaptive Card holding `body`, `actions` and the mentions `entities`.
fn content(body: &[Value], actions: Vec<Value>, entities: Vec<Value>) -> Value {
    let executes = actions
        .iter()
        .any(|action| action.get("type").and_then(Value::as_str) == Some(EXECUTE));
    let mut content = Map::new();
    content.insert("$schema".to_owned(), json!(SCHEMA));
    content.insert("type".to_owned(), json!("AdaptiveCard"));
    content.insert(
        "version".to_owned(),
        json!(if executes { EXECUTING } else { VERSION }),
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

/// The card of the announcement itself: its title, its first part, a
/// button to each of its kind's links, or else its link shown, the members
/// it mentions, and the subscribe button where `offers` holds one.
pub(crate) fn announced(announcement: &Announcement, offers: Offers<'_>) -> Value {
    let wording = Wording::default();
    let mut body = vec![json!({
        "type": "TextBlock",
        "text": announcement.title.shown(MARKUP).body(),
        "size": "Large",
        "weight": "Bolder",
        "wrap": true,
    })];
    body.extend(
        announcement
            .parts
            .first()
            .filter(|part| !part.body().is_empty())
            .map(|part| text(part.body())),
    );
    let mut actions: Vec<Value> = announcement
        .buttons
        .iter()
        .map(|button| {
            json!({ "type": "Action.OpenUrl", "title": button.label(&wording), "url": button.url })
        })
        .collect();
    if actions.is_empty() {
        body.extend(announcement.link.as_deref().map(|link| {
            let shown = safe_url(link);
            text(&format!("[{shown}]({shown})"))
        }));
    }
    let mut entities = Vec::new();
    if let Some((mentions, mentioned)) = offers.mentioned.and_then(|label| {
        mentioning(
            &announcement.mentioned,
            (label, announcement.named.as_deref()),
        )
    }) {
        body.push(mentions);
        entities = mentioned;
    }
    actions.extend(offers.button.map(|label| {
        json!({
            "type": EXECUTE,
            "title": label,
            "verb": SUBSCRIBE,
            "data": { "project": announcement.project },
        })
    }));
    actions.extend(acting(announcement, offers.acting));
    card(&body, actions, entities)
}

/// A button for each offer `announcement` carries, labelled as `wording`
/// words its verb, each naming its offer as its verb, where `wording` is
/// given (ADR-0098).
fn acting<'a>(
    announcement: &'a Announcement,
    wording: Option<&'a Wording>,
) -> impl Iterator<Item = Value> + 'a {
    wording
        .zip(announcement.acts.as_ref())
        .into_iter()
        .flat_map(|(wording, acts)| {
            acts.offered.iter().map(move |offered| {
                json!({
                    "type": EXECUTE,
                    "title": wording.label(offered),
                    "verb": offered.button(),
                })
            })
        })
}

/// The card of the overflow message `index`: one of the announcement's
/// parts, or else the members mentioned after them.
pub(crate) fn chunk(announcement: &Announcement, index: u32, offers: Offers<'_>) -> Value {
    let after = usize::try_from(index)
        .ok()
        .and_then(|index| announcement.mentioned_in(index));
    if let Some(users) = after {
        let (body, entities) = offers
            .mentioned
            .and_then(|label| mentioning(users, (label, None)))
            .unwrap_or_else(|| (text(""), Vec::new()));
        return card(&[body], Vec::new(), entities);
    }
    let part = announcement
        .part(index)
        .map(herald_core::Text::body)
        .unwrap_or_default();
    card(&[text(part)], Vec::new(), Vec::new())
}

/// The card of one part of herald's answer to a command.
pub(crate) fn answer(part: &str) -> Value {
    card(&[text(part)], Vec::new(), Vec::new())
}

/// The card of part `part`: the announcement's for part 0, else the
/// overflow message's.
pub(crate) fn of_part(announcement: &Announcement, part: u32, offers: Offers<'_>) -> Value {
    match part {
        0 => announced(announcement, offers),
        index => chunk(announcement, index, offers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_measured_as_its_way_counts_it() {
        let ascii = "a".repeat(10);
        assert_eq!(Measured::Bytes(10).fitted(ascii.clone()), Ok(ascii.clone()));
        assert_eq!(Measured::Utf16(20).fitted(ascii.clone()), Ok(ascii.clone()));
        assert_eq!(
            Measured::Utf16(19).fitted(ascii.clone()),
            Err(format!(
                "the card is 20 bytes as UTF-16, more than the 19 {TEAMS} takes in a message"
            ))
        );
        assert_eq!(
            Measured::Bytes(9).fitted(ascii),
            Err(format!(
                "the card is 10 bytes, more than the 9 {TEAMS} takes in a message"
            ))
        );
        let wide = "é😀".to_owned();
        assert_eq!(Measured::Bytes(6).fitted(wide.clone()), Ok(wide.clone()));
        assert_eq!(Measured::Utf16(6).fitted(wide.clone()), Ok(wide.clone()));
        assert!(Measured::Utf16(5).fitted(wide).is_err());
    }

    #[test]
    fn a_bot_s_card_carries_a_button_that_acts_for_each_offer_and_a_webhook_s_none() {
        let offered = herald_core::Offered {
            verb: herald_core::Verb::Review,
            id: herald_core::OfferId::drawn([2; herald_core::OFFER_BYTES]),
            snoozes: None,
        };
        let announcement = Announcement {
            acts: Some(herald_core::Acts {
                target: herald_core::Target {
                    host: "github.com".to_owned(),
                    repository: "acme/widget".to_owned(),
                    number: 7,
                    head: None,
                    page: "https://github.com/acme/widget/pull/7/files".to_owned(),
                    source: None,
                    rule: None,
                    job: None,
                },
                offered: vec![offered.clone()],
                lasts: herald_core::OFFER_LASTS,
                confirm: herald_core::Confirm::SignIn,
            }),
            ..herald_testing::sample::announcement()
        };
        let wording = Wording::default();
        let posted = announced(
            &announcement,
            Offers {
                acting: Some(&wording),
                ..Offers::NONE
            },
        );
        let content = &posted["attachments"][0]["content"];
        assert_eq!(content["version"], EXECUTING);
        let actions = content["actions"].as_array().unwrap();
        assert_eq!(
            actions.last().unwrap(),
            &json!({ "type": EXECUTE, "title": "Review", "verb": offered.button() })
        );
        let hooked = announced(&announcement, Offers::NONE).to_string();
        assert!(!hooked.contains(EXECUTE), "{hooked}");
    }
}
