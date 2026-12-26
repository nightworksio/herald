//! A post to Microsoft Teams stopped between its messages is taken up where
//! it stopped, whatever number of messages the run that began it planned.

use herald_core::{Identity, Key, RouteId, Signal, Step};
use herald_flows::Outcome;
use herald_ports::{Ledger as _, Written};
use serde_json::json;

use crate::harness::*;
use crate::revise::{landed, signalled};
use crate::teams_mentions::{announced_of, content, teams};

const SIGNED_IN: (&str, u16, &str) = ("", 200, r#"{"access_token":"t","expires_in":3600}"#);

fn body() -> String {
    let filler = |letter: &str| letter.repeat(9_000);
    format!("{}\n\n{}\n\n{}", filler("a"), filler("b"), filler("c"))
}

/// The text of each card `script` was sent after its sign-in, by the letter
/// it is made of.
fn posted(script: &Script) -> Vec<(String, String)> {
    script
        .seen()
        .into_iter()
        .zip(script.bodies())
        .skip(1)
        .map(|(line, body)| {
            let texts = content(&body)["body"].clone();
            let letter = ["a", "b", "c"]
                .into_iter()
                .find(|letter| {
                    texts
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|block| block["text"] == json!(letter.repeat(9_000)))
                })
                .unwrap_or("none");
            let line = line.rsplit_once("/activities").unwrap().1.to_owned();
            (line, letter.to_owned())
        })
        .collect()
}

fn sent(calls: &[(&str, &str)]) -> Vec<(String, String)> {
    calls
        .iter()
        .map(|(line, letter)| ((*line).to_owned(), (*letter).to_owned()))
        .collect()
}

/// Leaves `step` out of the steps the entry of `route`'s post wants, as a run
/// that cut it into fewer messages recorded them.
pub(crate) fn unplan(store: &Failing, route: &str, step: &Step) {
    let key = Key::derive(&RouteId::new(route), &Identity::new("github.com/1/v1"));
    let kept = pollster::block_on(store.inner.entry(&key))
        .unwrap()
        .unwrap();
    let mut planned = kept.value.wanted.clone().unwrap();
    planned.retain(|planned| planned != step);
    let entry = kept.value.wanting(&planned);
    let written = pollster::block_on(store.inner.put_entry(&entry, Some(kept.version))).unwrap();
    assert!(matches!(written, Written::Written(_)));
}

fn answered(id: &str) -> (&'static str, u16, String) {
    ("", 201, format!(r#"{{"id":"{id}"}}"#))
}

fn scripted(answers: &[(&'static str, u16, String)]) -> Script {
    let answers: Vec<_> = std::iter::once(SIGNED_IN)
        .chain(
            answers
                .iter()
                .map(|(line, status, body)| (*line, *status, body.as_str())),
        )
        .collect();
    Script::answering(&answers)
}

#[test]
fn a_post_begun_as_fewer_messages_posts_each_it_did_not_and_none_again() {
    let (config, store) = (teams("").unwrap(), healthy());
    let release = signalled(Signal::Release, &body(), false);
    let stopping = scripted(&[answered("1"), ("/activities", 403, String::new())]);
    assert!(matches!(
        announced_of(&config, &store, &stopping, &release),
        Outcome::Stopped { landed, remaining, .. }
            if landed == [Step::Post] && remaining == [Step::Chunk(1), Step::Chunk(2)]
    ));
    unplan(&store, "carded", &Step::Chunk(2));
    let resuming = scripted(&[answered("2"), answered("3")]);
    assert_eq!(
        announced_of(&config, &store, &resuming, &release),
        Outcome::Sent {
            steps: vec![Step::Chunk(1), Step::Chunk(2)]
        }
    );
    assert_eq!(posted(&resuming), sent(&[("", "b"), ("", "c")]));
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}

#[test]
fn an_edit_begun_as_fewer_messages_shows_every_part_of_the_revision_once() {
    let (config, store) = (teams("").unwrap(), healthy());
    let tag = signalled(Signal::Tag, "", false);
    let release = signalled(Signal::Release, &body(), false);
    announced_of(&config, &store, &scripted(&[answered("1")]), &tag);
    let stopping = scripted(&[("/activities/1", 403, String::new())]);
    assert!(matches!(
        announced_of(&config, &store, &stopping, &release),
        Outcome::Stopped { remaining, .. }
            if matches!(remaining[..], [Step::Edit { part: 0, .. }, Step::Chunk(1), Step::Chunk(2)])
    ));
    unplan(&store, "carded", &Step::Chunk(2));
    let resuming = scripted(&[answered("1"), answered("2"), answered("3")]);
    assert_eq!(
        landed(&announced_of(&config, &store, &resuming, &release)),
        ["edit 0", "Chunk(1)", "Chunk(2)"]
    );
    assert_eq!(
        posted(&resuming),
        sent(&[("/1", "a"), ("", "b"), ("", "c")])
    );
    unplan(&store, "carded", &Step::Chunk(2));
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}
