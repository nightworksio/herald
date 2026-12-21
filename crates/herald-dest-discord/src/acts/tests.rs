use herald_core::{Facts, Identity, Key, RouteId};
use herald_ports::Credential;
use lunarlight_chat::Target;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;
use crate::RouteOptions;

fn discord(credential: Credential, forum: bool) -> Discord {
    Discord::new(
        credential,
        RouteOptions {
            channel: Some("1566184281406177531".to_owned()),
            forum,
            ..RouteOptions::default()
        },
        None,
    )
}

fn bot(forum: bool) -> Discord {
    discord(
        Credential::Bot(Secret::named("HERALD_DISCORD_TOKEN", "test-token")),
        forum,
    )
}

fn entry(threaded: bool) -> Entry {
    let entry = Entry::new(Key::derive(&RouteId::new("r"), &Identity::new("i")));
    let facts = Facts {
        message: Some("1566200000000000001".to_owned()),
        thread: threaded.then(|| "1566200000000000001".to_owned()),
        permalink: None,
    };
    entry.landed(Step::Post, facts)
}

#[test]
fn each_step_the_bot_takes_is_the_act_its_channel_or_thread_binds() {
    let edit = |part| Step::Edit {
        revision: "r".to_owned(),
        part,
    };
    let rename = Step::Rename("r".to_owned());
    let cases = [
        (Step::Post, false, false, Some(Act::Post)),
        (Step::Post, true, true, Some(Act::OpenPost)),
        (Step::Crosspost, false, false, Some(Act::Crosspost)),
        (Step::OpenThread, false, false, Some(Act::OpenThread)),
        (Step::Chunk(1), false, true, Some(Act::Overflow)),
        (Step::Chunk(1), false, false, Some(Act::OverflowInChannel)),
        (Step::Pin, false, false, Some(Act::Pin)),
        (Step::Unpin, false, false, Some(Act::Pin)),
        (Step::Pin, true, true, Some(Act::PinPost)),
        (Step::Unpin, true, true, Some(Act::PinPost)),
        (edit(0), false, true, Some(Act::Revise)),
        (edit(0), true, true, Some(Act::ReviseInThread)),
        (edit(1), false, true, Some(Act::ReviseInThread)),
        (edit(1), false, false, Some(Act::Revise)),
        (Step::Delete(1), false, true, Some(Act::ReviseInThread)),
        (Step::Delete(1), false, false, Some(Act::Revise)),
        (rename, false, true, Some(Act::ReviseInThread)),
        (Step::Deliveries, false, false, None),
        (Step::Deletes, false, false, None),
    ];
    for (step, forum, threaded, act) in cases {
        assert_eq!(
            Act::of(&bot(forum), &step, &entry(threaded)),
            act,
            "{step:?} forum {forum} threaded {threaded}"
        );
    }
    let webhook = discord(
        Credential::Webhook(Secret::named(
            "HERALD_DISCORD_WEBHOOK",
            "https://discord.com/api/webhooks/1/hook",
        )),
        false,
    );
    assert_eq!(Act::of(&webhook, &Step::Post, &entry(false)), None);
    assert_eq!(Act::chore(Chore::Archive), Act::Archive);
    assert_eq!(Act::chore(Chore::Lock), Act::Lock);
}

#[test]
fn a_missing_permission_is_named_with_what_herald_cannot_do_without_it() {
    assert_eq!(
        Act::Post.missing(),
        "herald cannot post each announcement without Send Messages in the channel; herald doctor --online names each permission the route lacks"
    );
    assert_eq!(
        Act::Reply.missing(),
        "herald cannot reply to an announcement with an action's line without Send Messages and Read Message History in the channel; herald doctor --online names each permission the route lacks"
    );
    assert_eq!(
        Act::Archive.missing(),
        "Discord's documentation names no permission herald needs to archive the threads it opened, so herald names none"
    );
    assert_eq!(
        listed(&[VIEW_CHANNEL, SEND_MESSAGES, PIN_MESSAGES]),
        "View Channel, Send Messages and Pin Messages"
    );
    assert_eq!(listed(&[]), "");
}

#[test]
fn every_act_s_refusal_names_what_herald_cannot_do_and_each_permission_it_needs() {
    let every = [
        Act::See,
        Act::Post,
        Act::OpenPost,
        Act::Crosspost,
        Act::OpenThread,
        Act::Overflow,
        Act::OverflowInChannel,
        Act::Pin,
        Act::PinPost,
        Act::Lock,
        Act::Archive,
        Act::Revise,
        Act::ReviseInThread,
        Act::FindPin,
        Act::ReadBack,
        Act::Reply,
        Act::TellInThread,
        Act::OpenThreadToTell,
    ];
    for act in every {
        let missing = act.missing();
        assert!(missing.contains(act.doing()), "{act:?}: {missing}");
        assert_eq!(
            missing.starts_with("herald cannot"),
            !act.needs().is_empty(),
            "{act:?}: {missing}"
        );
        for permission in act.needs() {
            assert!(missing.contains(permission.name), "{act:?}: {missing}");
        }
    }
}

#[test]
fn only_discord_s_missing_permissions_code_is_a_lacked_permission() {
    let target = Target::discord(Secret::stand_in("HERALD_DISCORD_TOKEN"), "1").unwrap();
    let refused = |body: &Value| {
        let response = Response::new(403, Headers::new(), body.to_string().into_bytes());
        target.read(&response).unwrap_err()
    };
    assert!(lacked(&refused(
        &json!({ "code": 50013, "message": "Missing Permissions" })
    )));
    assert!(!lacked(&refused(
        &json!({ "code": 50001, "message": "Missing Access" })
    )));
    assert!(!lacked(&refused(
        &json!({ "message": "Missing Permissions" })
    )));
}
