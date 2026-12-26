//! How many messages an announcement is posted in, where each is posted and
//! read, and what a post is refused for before anything is sent.

use herald_core::{
    Announcement, Delivery, Entry, Facts, Measure, Room, Sent, Step, Symbols, Title, chunk,
};
use herald_dest_teams::{Bot, Cloud, MARKUP, RouteOptions, Teams, bot_profile, profile};
use herald_kinds::{Fault, Reached};
use herald_testing::sample::in_two;
use herald_testing::{Fixture, Replay, sample};
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::bot::{Kept, checked, landed, now, options, password, posted, reached};

fn conversing(conversation: &str, threads: bool) -> Teams {
    Teams::bot(Bot::new(
        "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9",
        password(),
        Cloud::Public.hosts(),
        &RouteOptions {
            conversation: Some(conversation.to_owned()),
            threads: Some(threads),
            ..RouteOptions::default()
        },
    ))
}

fn webhook() -> Teams {
    Teams::new(Secret::named(
        "HERALD_TEAMS_WEBHOOK",
        "https://hook.example/x?sig=1",
    ))
}

/// The lines of what `teams` sends for `step`, its sign-in left out, and
/// what is recorded of it.
fn sent(teams: &Teams, step: &Step, announcement: &Announcement) -> (Vec<String>, Sent) {
    let kept = Kept::default();
    let entry = posted(announcement);
    let sent = pollster::block_on(teams.send(&kept, (step, announcement, &entry), now())).unwrap();
    let lines = kept.0.into_inner().unwrap();
    (
        lines
            .into_iter()
            .filter(|line| !line.ends_with("/token"))
            .collect(),
        sent,
    )
}

/// Answers each request with its status and body, and keeps each body sent.
struct Scripted {
    answer: (u16, &'static str),
    bodies: std::sync::Mutex<Vec<Value>>,
}

impl Http for Scripted {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let (status, body) = if request.sealed {
            (200, r#"{"access_token":"t","expires_in":3600}"#)
        } else {
            let body = serde_json::from_slice(&request.body).unwrap_or_default();
            self.bodies.lock().unwrap().push(body);
            self.answer
        };
        std::future::ready(Ok(Response::new(
            status,
            Headers::new(),
            body.as_bytes().to_vec(),
        )))
    }
}

fn answered(
    answer: (u16, &'static str),
    step: &Step,
    announcement: &Announcement,
) -> (Sent, Value) {
    let http = Scripted {
        answer,
        bodies: std::sync::Mutex::default(),
    };
    let teams = conversing("19:abc@thread.tacv2", false);
    let entry = posted(announcement);
    let sent = pollster::block_on(teams.send(&http, (step, announcement, &entry), now())).unwrap();
    let bodies = http.bodies.into_inner().unwrap();
    (sent, bodies.into_iter().next().unwrap_or_default())
}

#[test]
fn every_message_holds_the_part_herald_s_own_cut_gives_it() {
    let bodies = [
        "word ".repeat(9_000),
        "- [x] an *item*, `code` and a [link](https://example.org/a_b)\n".repeat(500),
        "é😀 ".repeat(4_000),
    ];
    let limits = bot_profile(false).limits;
    for markdown in bodies {
        let announcement = Announcement {
            markdown,
            ..sample::announcement()
        };
        let own = chunk(
            &announcement.markdown,
            MARKUP,
            Room {
                measure: Measure::Bytes,
                first: limits.text,
                rest: limits.followup,
            },
        );
        let teams = Reached::new(conversing("19:abc@thread.tacv2", false));
        assert_eq!(
            teams.parts(&announcement, &Delivery::default()),
            u32::try_from(own.len()).unwrap()
        );
        let last = u32::try_from(own.len() - 1).unwrap();
        for index in [1, last] {
            let (_, body) = answered((201, "{}"), &Step::Chunk(index), &announcement);
            assert_eq!(
                body["attachments"][0]["content"]["body"][0]["text"],
                own[usize::try_from(index).unwrap()].body(),
                "{index}"
            );
        }
    }
}

#[test]
fn each_list_a_bot_mentions_after_the_parts_is_a_message_of_its_own_and_a_webhook_mentions_none() {
    let announcement = Announcement {
        mentioned_after: vec![Vec::new(), Vec::new()],
        ..in_two(profile().limits.text)
    };
    assert_eq!(
        Reached::new(webhook()).parts(&announcement, &Delivery::default()),
        2
    );
    let announcement = Announcement {
        mentioned_after: vec![Vec::new()],
        ..in_two(bot_profile(false).limits.text)
    };
    assert_eq!(reached(None).parts(&announcement, &Delivery::default()), 3);
}

#[test]
fn a_list_mentioned_after_the_parts_follows_the_post_and_is_edited_in_place() {
    let base = "https://smba.trafficmanager.net/teams/v3/conversations/19%3Aabc%40thread.tacv2";
    let announcement = Announcement {
        mentioned_after: vec![Vec::new()],
        ..sample::announcement()
    };
    let edit = Step::Edit {
        revision: "r".to_owned(),
        part: 1,
    };
    for (threads, step, line) in [
        (
            true,
            Step::Chunk(1),
            format!("POST {base}/replyChains/1700000000001"),
        ),
        (false, Step::Chunk(1), format!("POST {base}/activities")),
        (true, edit, format!("PUT {base}/activities/1700000000002")),
    ] {
        assert_eq!(
            sent(
                &conversing("19:abc@thread.tacv2", threads),
                &step,
                &announcement
            ),
            (vec![line], landed("9")),
            "{threads} {step:?}"
        );
    }
}

#[test]
fn a_conversation_that_is_a_thread_takes_every_part_in_it() {
    let teams = conversing("19:abc@thread.tacv2;messageid=17", true);
    let base = "POST https://smba.trafficmanager.net/teams/v3/conversations/19%3Aabc%40thread.tacv2%3Bmessageid%3D17";
    for (index, mentioned) in [(1, Vec::new()), (2, vec![Vec::new()])] {
        let announcement = Announcement {
            mentioned_after: mentioned,
            ..in_two(bot_profile(false).limits.text)
        };
        assert_eq!(
            sent(&teams, &Step::Chunk(index), &announcement),
            (vec![format!("{base}/activities")], landed("9"))
        );
    }
}

#[test]
fn a_conversation_that_names_nothing_sends_nothing() {
    let first = Entry::new(sample::announcement().key);
    for (conversation, said) in [
        (
            ".",
            "the route's conversation is empty or a dot segment, which names nothing in a URL path, so this step is not taken",
        ),
        (
            "a b",
            "Microsoft Teams: the channel, the room or the topic is not one the vendor names",
        ),
    ] {
        let replay = Replay::of(Fixture::default());
        let teams = conversing(conversation, false);
        let announcement = sample::announcement();
        assert_eq!(
            pollster::block_on(teams.send(&replay, (&Step::Post, &announcement, &first), now()))
                .unwrap(),
            Sent::Refused(said.to_owned()),
        );
        assert_eq!(
            Reached::new(teams).parts(&announcement, &Delivery::default()),
            1
        );
        replay.finish().unwrap();
    }
}

#[test]
fn a_message_already_gone_is_deleted_and_one_kept_is_not() {
    let announcement = sample::announcement();
    for status in [200, 404, 410] {
        assert_eq!(
            answered((status, ""), &Step::Delete(1), &announcement).0,
            Sent::Landed(Facts::default()),
            "{status}"
        );
    }
    assert_eq!(
        answered(
            (403, r#"{"error":{"code":"Forbidden"}}"#),
            &Step::Delete(1),
            &announcement
        )
        .0,
        Sent::Refused("Microsoft Teams refused it with 403: Forbidden; check what herald's credential is allowed to do there".to_owned())
    );
    let edit = Step::Edit {
        revision: "r".to_owned(),
        part: 0,
    };
    assert!(matches!(
        answered((404, ""), &edit, &announcement).0,
        Sent::Refused(_)
    ));
}

#[test]
fn a_post_of_a_blank_title_is_titled_by_its_project() {
    let announcement = Announcement {
        title: Title::new(" "),
        ..sample::announcement()
    };
    let (_, body) = answered((201, "{}"), &Step::Post, &announcement);
    assert_eq!(
        body["attachments"][0]["content"]["body"][0]["text"],
        "php\\-mutation\\-gate"
    );
}

#[test]
fn a_destination_s_symbols_are_written_and_checked_when_its_table_is_read() {
    let spelled = json!({ "symbols": { "done": "✅" } });
    assert_eq!(checked(&spelled), []);
    let teams = webhook();
    assert_eq!(teams.profile().symbols, Symbols::DEFAULT);
    assert_eq!(teams.profile(), profile());
    let symbols = options(&spelled).symbols.unwrap();
    assert_eq!(teams.spelling(symbols).profile().symbols.done, '✅');
    assert_eq!(reached(Some(true)).profile(), bot_profile(true));
    assert_eq!(
        checked(&json!({ "symbols": { "done": "x" } })),
        [Fault::at(
            "symbols",
            "done or todo holds a character that could be read as markup or a word in a Microsoft Teams post; give a symbol, such as \"☑\", or \"-\", \"*\", \"+\" or \"_\""
        )]
    );
}
