//! A Review press on a GitLab source approving with each person's stored
//! Approve token: the token handed over on a one-time page bound to the
//! press, or through the operator; a Confirm press approving with it once
//! the merge request is read; a token GitLab names someone else for
//! deleted; and an ended one refused (ADR-0110).

use herald_core::{ApproveToken, ApproveTokenKey, PressAnswer};
use herald_flows::{Answered, Inbound, Serving, Webhooks};
use herald_records::MemoryKeyring;
use herald_testing::FakeVerifier;
use lunarlight_crypto::Sealing;

use super::*;
use crate::harness::{answer, keys_in};

mod failing;

const MERGE_REQUEST: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1";
const APPROVE: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1/approve";
const SERVER: &str = "https://herald.example";
const TOKEN_SELF: &str = "https://gitlab.com/api/v4/personal_access_tokens/self";
const USER_42: &str = "https://gitlab.com/api/v4/users/42";
const USER: &str = "https://gitlab.com/api/v4/user";
const KEY: &str = "HERALD_APPROVE_KEY";

/// The config text of a GitLab source approving with stored tokens as
/// `approve_token` says, herald's public address given where `served`.
fn tokened_text(approve_token: &str, served: bool) -> String {
    let mut text = config_text("ada")
        .replace(
            "kind = \"github\"\nrepository = \"o/open\"",
            "kind = \"gitlab\"\nrepository = \"g/open\"",
        )
        .replace("\"github.com\" = \"ada\"", "\"gitlab.com\" = \"ada\"")
        .replace(
            "sign_in = { client_id = \"Iv23liClient\" }\n",
            &format!(
                "sign_in = {{ client_id = \"Iv23liClient\" }}\napprove = \"as-person\"\napprove_token = {approve_token}\n"
            ),
        );
    if served {
        text.push_str("[server]\nurl = \"");
        text.push_str(SERVER);
        text.push_str("\"\n");
    }
    text
}

pub(super) fn loaded(text: &str) -> Config {
    load(
        "herald.toml",
        text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// A GitLab source approving with stored tokens as `approve_token` says,
/// herald's public address given where `served`.
fn tokened(approve_token: &str, served: bool) -> Config {
    loaded(&tokened_text(approve_token, served))
}

fn paged_text() -> String {
    tokened_text(&format!("{{ key = {{ secret = \"{KEY}\" }} }}"), true)
}

fn paged() -> Config {
    loaded(&paged_text())
}

/// A source taking tokens it reads no user of before the call.
fn unbound() -> Config {
    tokened(
        &format!("{{ key = {{ secret = \"{KEY}\" }}, whose = false }}"),
        true,
    )
}

/// GitLab's answer naming `username`, of the id `id`, as the token's user.
fn user_is(id: u64, username: &str) -> (&'static str, u16, String) {
    (
        USER,
        200,
        json!({ "id": id, "username": username }).to_string(),
    )
}

pub(super) fn opened_at(sha: &str) -> (&'static str, u16, String) {
    (
        MERGE_REQUEST,
        200,
        json!({ "state": "opened", "sha": sha, "author": { "username": "author" } }).to_string(),
    )
}

fn keyed() -> FakeSecrets {
    secrets()
        .with(KEY, "approve-key")
        .with("BAD", "unsealing")
        .with("HERALD_BOT", "bot-value")
}

pub(super) fn review_offer() -> Offer {
    let offered = offer(Confirm::SignIn);
    Offer {
        verb: Verb::Review,
        target: Target {
            job: None,
            host: "gitlab.com".to_owned(),
            repository: "g/open".to_owned(),
            ..offered.target
        },
        ..offered
    }
}

pub(super) fn review(stage: Stage) -> Pressed {
    let mut pressed = pressed(stage);
    pressed.button.verb = Verb::Review;
    pressed
}

fn ada() -> ApproveTokenKey {
    ApproveTokenKey {
        source: "open".to_owned(),
        person: "ada".to_owned(),
    }
}

/// `token` kept for ada as herald seals it, ending at `expires`.
fn keep(store: &Failing, token: &str, held: (Option<Timestamp>, Option<u64>)) {
    keep_under(store, ("approve-key", token), held);
}

/// `token` kept for ada sealed under `key`, ending at `expires`.
fn keep_under(
    store: &Failing,
    (key, token): (&str, &str),
    (expires, owner): (Option<Timestamp>, Option<u64>),
) {
    let bound = ApproveToken::bound(&ada(), owner);
    let sealed = pollster::block_on(herald_ports::sealed_with(
        &FakeMacs,
        &lunarlight_secret::Secret::named(KEY, key),
        Sealing::new("herald approve token", bound.as_bytes()),
        token.as_bytes(),
    ))
    .unwrap();
    let record = ApproveToken::new(ada(), &sealed, NOON, (expires, owner));
    pollster::block_on(store.inner.put_approve_token(&record, None)).unwrap();
}

fn kept_token(store: &Failing) -> Option<ApproveToken> {
    pollster::block_on(store.inner.approve_token(&ada()))
        .unwrap()
        .map(|kept| kept.value)
}

/// `inbound` answered by herald's server under `config` over `store`,
/// reaching `script`, at `at`, taking presses where `takes`.
fn served(
    (config, store): (&Config, &Failing),
    script: &Script,
    inbound: &Inbound<'_>,
    (at, takes): (Timestamp, bool),
) -> Answered {
    served_over(((config, config), store), script, inbound, (at, takes))
}

/// [`served`], the server's connections prepared from `prepared`.
fn served_over(
    ((prepared, config), store): ((&Config, &Config), &Failing),
    script: &Script,
    inbound: &Inbound<'_>,
    (at, takes): (Timestamp, bool),
) -> Answered {
    serving_over(
        ((prepared, config), store),
        script,
        (at, takes),
        |serving| pollster::block_on(answer(serving, inbound)),
    )
}

type Served<'a> =
    Serving<'a, Failing, FakeClock, FakeMacs, FakeVerifier, Script, Script, MemoryKeyring>;

/// What `act` makes of herald's server under `config` over `store`,
/// reaching `script`, at `at`, taking presses where `takes`.
pub(super) fn serving_with<T>(
    (config, store): (&Config, &Failing),
    script: &Script,
    (at, takes): (Timestamp, bool),
    act: impl FnOnce(&Served<'_>) -> T,
) -> T {
    serving_over(((config, config), store), script, (at, takes), act)
}

/// [`serving_with`], the server's connections prepared from `prepared`.
fn serving_over<T>(
    ((prepared, config), store): ((&Config, &Config), &Failing),
    script: &Script,
    (at, takes): (Timestamp, bool),
    act: impl FnOnce(&Served<'_>) -> T,
) -> T {
    let prepared =
        pollster::block_on(prepare(prepared, &keyed(), &FakeMacs, Uses::Serves)).unwrap();
    let connected: Connected<Script> = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(at);
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeMacs,
        budget: Budget::UNBOUNDED,
    };
    let keyring = MemoryKeyring::new(8);
    let keys = keys_in(&keyring);
    let webhooks = Webhooks::default();
    let connect = |_: Base<'_>| Ok::<_, String>(script.clone());
    let held = keyed();
    let reaching = Presses {
        secrets: &held,
        connect: &connect,
    };
    let serving = Serving {
        config,
        connected: &connected,
        ports: &ports,
        verifier: &FakeVerifier,
        public: script,
        keys: &keys,
        webhooks: &webhooks,
        admission: herald_flows::Admission::Once,
        merging: None,
        pressing: takes.then_some(&reaching),
        served: None,
    };
    act(&serving)
}

fn page_request<'a>(
    method: &'a str,
    path: &'a str,
    headers: &'a [(&'a str, &'a str)],
    body: &'a [u8],
) -> Inbound<'a> {
    Inbound {
        method,
        path,
        query: None,
        headers,
        body,
        peer: None,
    }
}

/// Whether `get` is the page's form, served as the page is guarded.
fn guarded(get: &Answered) {
    assert_eq!(get.reply.status, 200);
    assert_eq!(get.reply.kind, herald_core::media::HTML);
    let html = String::from_utf8(get.reply.body.clone()).unwrap();
    assert!(
        html.contains("type=\"password\"") && !html.contains("<script"),
        "{html}"
    );
    headed(get);
}

/// Whether `answered` carries every header the page's replies carry.
fn headed(answered: &Answered) {
    for (name, value) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
    ] {
        assert!(
            answered
                .reply
                .headers
                .contains(&(name.to_owned(), value.to_owned())),
            "{name}"
        );
    }
    assert!(
        answered
            .reply
            .headers
            .iter()
            .any(|(name, value)| name == "content-security-policy"
                && value.contains("frame-ancestors 'none'"))
    );
}

/// The page address the answer `said` gives, without herald's address.
fn page_of(said: &str) -> String {
    let start = said.find(SERVER).unwrap() + SERVER.len();
    let rest = &said[start..];
    let end = rest.find(|character: char| character == ',' || character.is_whitespace());
    rest[..end.unwrap_or(rest.len())].replace('\\', "")
}

fn answered_with(config: &Config, store: &Failing, script: &Script, stage: Stage) -> Answer {
    answered_by(
        (config, store),
        script,
        (&review(stage), NOON),
        (Some(keyed()), &FakeMacs),
    )
}

/// Whether the last press `store`'s activity record keeps was answered
/// `answer`.
pub(super) fn answered_as(store: &Failing, answer: PressAnswer) -> bool {
    let mut days = pollster::block_on(herald_ports::Activity::activity_days(&store.inner)).unwrap();
    let last = days.pop().unwrap().entries.pop().unwrap().did;
    matches!(last, herald_core::Happening::Press { answer: kept, .. } if kept == answer)
}

#[test]
fn a_hand_over_post_spends_its_address_before_its_token_is_read() {
    let config = paged();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let unshaped = served(
        (&config, &store),
        &none,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=two+words"),
        (NOON, true),
    );
    assert_eq!(unshaped.reply.status, 400);
    headed(&unshaped);
    assert!(kept(&store).handing.is_empty());
    let again = served(
        (&config, &store),
        &none,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-approve"),
        (NOON, true),
    );
    assert_eq!(again.reply.status, 404);
    assert!(kept_token(&store).is_none());
    assert_eq!(none.seen().len(), 0);
}

#[test]
fn a_review_press_with_no_token_kept_gives_a_one_time_page_that_stores_one_token_sealed() {
    let config = paged();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    assert!(
        handing
            .said
            .contains("Approve on the projects you choose, User: Read, and give")
            && !handing.said.contains("Personal Access Token"),
        "{}",
        handing.said
    );
    assert_eq!(none.seen().len(), 0);
    assert!(answered_as(&store, PressAnswer::HandingOver));
    let path = page_of(&handing.said);
    assert!(path.starts_with("/hand-over/"), "{path}");
    let capability = path.rsplit('/').next().unwrap().to_owned();
    assert_eq!(capability.len(), 43);
    let waiting = kept(&store);
    assert_eq!(
        waiting.handing.get(ADA),
        Some(&herald_core::digest(&capability))
    );
    assert!(!format!("{waiting:?}").contains(&capability));

    let get = served(
        (&config, &store),
        &none,
        &page_request("GET", &path, &[], b""),
        (NOON, true),
    );
    guarded(&get);
    let html = String::from_utf8(get.reply.body.clone()).unwrap();
    assert!(
        html.contains("Approve on the projects you choose, User: Read, and give"),
        "{html}"
    );
    let elsewhere = served(
        (&config, &store),
        &none,
        &page_request(
            "POST",
            &path,
            &[("origin", "https://attacker.example")],
            b"token=glpat-approve",
        ),
        (NOON, true),
    );
    assert_eq!(elsewhere.reply.status, 403);
    headed(&elsewhere);
    assert!(kept(&store).handing.contains_key(ADA));

    let own = scripted(&[vec![user_is(42, "Ada")]]);
    let stored = served(
        (&config, &store),
        &own,
        &page_request(
            "POST",
            &path,
            &[("origin", SERVER)],
            b"token=+glpat-approve%0A",
        ),
        (NOON, true),
    );
    assert_eq!(stored.reply.status, 200, "{:?}", stored.refused);
    assert_eq!(own.seen(), [format!("GET {USER}")]);
    assert_eq!(kept(&store).handing.len(), 0);
    let record = kept_token(&store).unwrap();
    assert_eq!(record.stored, NOON);
    assert_eq!((record.expires, record.owner), (None, Some(42)));
    let opened = String::from_utf8(record.sealed_bytes().unwrap()).unwrap();
    assert!(
        opened.starts_with("sealed|approve-key|herald approve token|open|ada|"),
        "{opened}"
    );
    assert!(opened.ends_with("|glpat-approve"), "{opened}");

    let again = served(
        (&config, &store),
        &none,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-other"),
        (NOON, true),
    );
    assert_eq!(again.reply.status, 404);
    assert!(
        String::from_utf8(kept_token(&store).unwrap().sealed_bytes().unwrap())
            .unwrap()
            .ends_with("|glpat-approve")
    );
}

#[test]
fn a_hand_over_page_answers_nothing_for_another_capability_an_ended_offer_or_another_method() {
    let config = paged();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let (offer_part, _) = path.rsplit_once('/').unwrap();
    let wrong = format!("{offer_part}/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
    for (method, asked, at, takes, status) in [
        ("GET", wrong.as_str(), NOON, true, 404),
        ("GET", "/hand-over/nothing", NOON, true, 404),
        ("GET", &format!("{offer_part}/"), NOON, true, 404),
        ("GET", &format!("{path}/more"), NOON, true, 404),
        (
            "GET",
            path.as_str(),
            NOON.checked_add(SignedDuration::from_hours(25)).unwrap(),
            true,
            404,
        ),
        ("PUT", path.as_str(), NOON, true, 405),
        ("POST", path.as_str(), NOON, false, 404),
    ] {
        let answered = served(
            (&config, &store),
            &none,
            &page_request(method, asked, &[], b"token=glpat-approve"),
            (at, takes),
        );
        assert_eq!(answered.reply.status, status, "{method} {asked}");
        assert_eq!(
            crate::harness::allowed(&answered),
            (status == 405).then_some("GET, POST"),
            "{method} {asked}"
        );
        if status == 404 && answered != herald_flows::unrouted() {
            headed(&answered);
        }
    }
    assert!(kept_token(&store).is_none());
    assert!(kept(&store).handing.contains_key(ADA));
}

#[test]
fn a_review_press_with_a_token_kept_asks_to_confirm_and_the_confirm_press_approves_with_it() {
    let config = paged();
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, None));
    let none = scripted(&[]);
    let confirming = answered_with(&config, &store, &none, Stage::Pressed);
    assert!(
        confirming.said.contains("approve it in your name"),
        "{}",
        confirming.said
    );
    assert!(confirming.button.is_some());
    assert_eq!(none.seen().len(), 0);
    assert!(answered_as(&store, PressAnswer::Confirming));
    let script = scripted(&[vec![
        opened_at("h1"),
        user_is(42, "ada"),
        (
            APPROVE,
            201,
            json!({ "approved_by": [ { "user": { "username": "Ada" } } ] }).to_string(),
        ),
    ]]);
    let done = answered_with(&config, &store, &script, Stage::Confirmed);
    assert_eq!(done.said, "g\\/open#1 is approved in your name.");
    assert_eq!(kept(&store).pressed, Some(NOON));
    assert!(answered_as(&store, PressAnswer::Done));
    assert_eq!(
        script.seen(),
        [
            format!("GET {MERGE_REQUEST}"),
            format!("GET {USER}"),
            format!("POST {APPROVE}")
        ]
    );
    let carried = |at: usize, value: &str| {
        script.asked()[at]
            .iter()
            .any(|(name, sent)| name.eq_ignore_ascii_case("authorization") && sent.ends_with(value))
    };
    assert!(carried(0, "read-value"));
    assert!(carried(1, "glpat-approve") && carried(2, "glpat-approve"));
    let body: serde_json::Value = serde_json::from_slice(&script.bodies()[2]).unwrap();
    assert_eq!(body, json!({ "sha": "h1" }));
    assert!(kept_token(&store).is_some());
    let again = answered_with(&config, &store, &none, Stage::Confirmed);
    assert!(again.said.contains("pressed already"), "{}", again.said);
}

#[test]
fn a_token_gitlab_names_someone_else_for_is_deleted_and_its_author_or_a_moved_head_approves_nothing()
 {
    let config = unbound();
    let opened = |author: &str, sha: &str| {
        (
            MERGE_REQUEST,
            200,
            json!({ "state": "opened", "sha": sha, "author": { "username": author } }).to_string(),
        )
    };
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, None));
    let script = scripted(&[vec![
        opened("author", "h1"),
        (
            APPROVE,
            201,
            json!({ "approved_by": [ { "user": { "username": "mallory" } } ] }).to_string(),
        ),
    ]]);
    let unowned = answered_with(&config, &store, &script, Stage::Confirmed);
    assert!(
        unowned.said.contains("mallory") && unowned.said.contains("deleted"),
        "{}",
        unowned.said
    );
    assert!(kept_token(&store).is_none());
    assert!(answered_as(&store, PressAnswer::Unowned));

    let mut undeletable = held(&review_offer());
    keep(&undeletable, "glpat-approve", (None, None));
    undeletable.fault = Fault::WritesApproveTokens;
    let script = scripted(&[vec![
        opened("author", "h1"),
        (
            APPROVE,
            201,
            json!({ "approved_by": [ { "user": { "username": "mallory" } } ] }).to_string(),
        ),
    ]]);
    let kept_on = answered_with(&config, &undeletable, &script, Stage::Confirmed);
    assert!(kept_on.said.contains("mallory"), "{}", kept_on.said);
    assert!(kept_on.trouble.is_some());
    assert!(kept_token(&undeletable).is_some());
    let refused = scripted(&[vec![
        opened("author", "h1"),
        (
            APPROVE,
            401,
            json!({ "message": "401 Unauthorized" }).to_string(),
        ),
    ]]);
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, None));
    let unauthorized = answered_with(&config, &store, &refused, Stage::Confirmed);
    assert!(unauthorized.said.contains("401"), "{}", unauthorized.said);

    for (read, said) in [
        (
            vec![opened("ada", "h1")],
            "approves no pull request in its author",
        ),
        (vec![opened("author", "h2")], "head moved to h2"),
        (
            vec![(
                MERGE_REQUEST,
                200,
                json!({ "state": "opened", "sha": "h1" }).to_string(),
            )],
            "names no author",
        ),
        (
            vec![(
                MERGE_REQUEST,
                200,
                json!({ "state": "merged", "sha": "h1" }).to_string(),
            )],
            "no longer open",
        ),
    ] {
        let store = held(&review_offer());
        keep(&store, "glpat-approve", (None, None));
        let script = scripted(&[read]);
        let refused = answered_with(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert!(!script.seen().iter().any(|line| line.ends_with("/approve")));
        assert_eq!(kept(&store).pressed, None);
        assert!(kept_token(&store).is_some());
    }
}

#[test]
fn a_hand_over_through_the_operator_names_the_command_and_a_page_needs_herald_s_address() {
    let operator = tokened(
        &format!("{{ key = {{ secret = \"{KEY}\" }}, hand_over = \"operator\", expiry = true }}"),
        false,
    );
    let store = held(&review_offer());
    let none = scripted(&[]);
    let told = answered_with(&operator, &store, &none, Stage::Pressed);
    assert!(
        told.said
            .contains("herald approve-token store --source open --person ada")
            && told.said.contains("Personal Access Token: Read"),
        "{}",
        told.said
    );
    assert_eq!(kept(&store).handing.len(), 0);
    let unaddressed = tokened(&format!("{{ key = {{ secret = \"{KEY}\" }} }}"), false);
    let refused = answered_with(&unaddressed, &store, &none, Stage::Pressed);
    assert!(
        refused.said.contains("no page to hand your token over"),
        "{}",
        refused.said
    );
}

#[test]
fn an_ended_token_is_deleted_and_refused_and_one_ending_soon_is_named_after_the_approval() {
    let config = tokened(
        &format!("{{ key = {{ secret = \"{KEY}\" }}, expiry = true, warn = \"7d\" }}"),
        true,
    );
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (Some(NOON), Some(42)));
    let none = scripted(&[]);
    let ended = answered_with(&config, &store, &none, Stage::Confirmed);
    assert!(ended.said.contains("has ended"), "{}", ended.said);
    assert!(kept_token(&store).is_none());
    assert_eq!(none.seen().len(), 0);
    let mut undeletable = held(&review_offer());
    keep(&undeletable, "glpat-approve", (Some(NOON), Some(42)));
    undeletable.fault = Fault::WritesApproveTokens;
    let unended = answered_with(&config, &undeletable, &none, Stage::Confirmed);
    assert!(unended.trouble.is_some());
    assert!(kept_token(&undeletable).is_some());

    let soon = NOON.checked_add(SignedDuration::from_hours(48)).unwrap();
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (Some(soon), Some(42)));
    let script = scripted(&[vec![
        (
            MERGE_REQUEST,
            200,
            json!({ "state": "opened", "sha": "h1", "author": { "username": "author" } })
                .to_string(),
        ),
        (
            TOKEN_SELF,
            200,
            json!({ "active": true, "expires_at": "2026-12-31", "user_id": 42 }).to_string(),
        ),
        user_is(42, "ada"),
        (
            APPROVE,
            201,
            json!({ "approved_by": [ { "user": { "username": "ada" } } ] }).to_string(),
        ),
    ]]);
    let warned = answered_with(&config, &store, &script, Stage::Confirmed);
    assert!(
        warned.said.contains("approved in your name") && warned.said.contains(&soon.to_string()),
        "{}",
        warned.said
    );
}

#[test]
fn a_confirm_press_on_a_host_taking_no_presses_or_over_an_unreadable_store_approves_nothing() {
    let config = paged();
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, None));
    let none = scripted(&[]);
    let pressless = answered(
        (&config, &store),
        &none,
        (&review(Stage::Confirmed), NOON),
        false,
    );
    assert!(
        pressless.said.contains("Nothing was done"),
        "{}",
        pressless.said
    );
    assert_eq!(none.seen().len(), 0);
    let mut unreadable = held(&review_offer());
    unreadable.fault = Fault::ReadsApproveTokens;
    let unavailable = answered_with(&config, &unreadable, &none, Stage::Pressed);
    assert!(unavailable.trouble.is_some());
    assert_eq!(PressAnswer::HandingOver.name(), "handing-over");
    assert_eq!(PressAnswer::Unowned.name(), "unowned");
}

/// A source reading a token's end, and its user from the token's own
/// record alone.
fn expiring() -> Config {
    tokened(
        &format!("{{ key = {{ secret = \"{KEY}\" }}, expiry = true, whose = false }}"),
        true,
    )
}

fn token_self(user: u64) -> Answers {
    vec![
        (
            TOKEN_SELF,
            200,
            json!({ "active": true, "expires_at": "2027-06-30", "user_id": user }).to_string(),
        ),
        if user == 42 {
            (
                USER_42,
                200,
                json!({ "id": 42, "username": "ada" }).to_string(),
            )
        } else {
            (
                "https://gitlab.com/api/v4/users/7",
                200,
                json!({ "id": 7, "username": "mallory" }).to_string(),
            )
        },
    ]
}

#[test]
fn where_the_source_reads_a_token_s_end_a_token_of_another_user_is_never_stored() {
    let config = expiring();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let page = served(
        (&config, &store),
        &none,
        &page_request("GET", &path, &[], b""),
        (NOON, true),
    );
    let html = String::from_utf8(page.reply.body).unwrap();
    assert!(
        html.contains("the token of ada for the source open")
            && html.contains("Personal Access Token: Read")
            && !html.contains("User: Read"),
        "{html}"
    );
    let others = scripted(&[token_self(7)]);
    let refused = served(
        (&config, &store),
        &others,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-mallory"),
        (NOON, true),
    );
    assert_eq!(refused.reply.status, 422);
    let said = String::from_utf8(refused.reply.body).unwrap();
    assert!(said.contains("mallory&#39;s, not ada&#39;s"), "{said}");
    assert!(!said.contains("glpat-mallory"), "{said}");
    assert!(kept_token(&store).is_none());
    assert!(!others.seen().iter().any(|line| line.ends_with("/approve")));

    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let own = scripted(&[token_self(42)]);
    let stored = served(
        (&config, &store),
        &own,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-ada"),
        (NOON, true),
    );
    assert_eq!(stored.reply.status, 200, "{:?}", stored.refused);
    let record = kept_token(&store).unwrap();
    assert_eq!(record.owner, Some(42));
    assert_eq!(
        record.expires,
        Some("2027-06-30T00:00:00Z".parse::<Timestamp>().unwrap())
    );
    let opened = String::from_utf8(record.sealed_bytes().unwrap()).unwrap();
    assert!(opened.contains("|open|ada|42|glpat-ada"), "{opened}");
}

#[test]
fn where_the_source_reads_a_token_s_end_a_token_gitlab_no_longer_holds_to_its_person_approves_nothing()
 {
    let config = expiring();
    let opened = (
        MERGE_REQUEST,
        200,
        json!({ "state": "opened", "sha": "h1", "author": { "username": "author" } }).to_string(),
    );
    for (told, deleted, said) in [
        (token_self(7), true, "mallory"),
        (
            vec![(
                TOKEN_SELF,
                200,
                json!({ "active": false, "user_id": 42 }).to_string(),
            )],
            true,
            "no longer works",
        ),
        (
            vec![(TOKEN_SELF, 200, json!({ "active": true }).to_string())],
            true,
            "names no user",
        ),
        (vec![(TOKEN_SELF, 503, "{}".to_owned())], false, "503"),
    ] {
        let store = held(&review_offer());
        keep(&store, "glpat-approve", (None, Some(42)));
        let mut answers = vec![opened.clone()];
        answers.extend(told);
        let script = scripted(&[answers]);
        let refused = answered_with(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert!(!script.seen().iter().any(|line| line.ends_with("/approve")));
        assert_eq!(kept_token(&store).is_none(), deleted, "{said}");
        assert_eq!(kept(&store).pressed, None);
    }
}

#[test]
fn doctor_reads_each_stored_token_s_end_and_owner_where_its_source_reads_them() {
    let config = expiring();
    let doctored = |store: &Failing, script: &Script, takes: bool| {
        serving_with((&config, store), script, (NOON, takes), |serving| {
            pollster::block_on(herald_flows::approve_tokens_doctored(serving))
        })
    };
    let none = scripted(&[]);
    let empty = held(&review_offer());
    let found = doctored(&empty, &none, true);
    assert!(found.notes.is_empty() && found.mistakes.is_empty());

    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, Some(42)));
    let soon = scripted(&[vec![(
        TOKEN_SELF,
        200,
        json!({ "active": true, "expires_at": "2026-11-10", "user_id": 42 }).to_string(),
    )]]);
    let found = doctored(&store, &soon, true);
    assert_eq!(
        found.notes,
        ["ada's Approve token for open: it ends at 2026-11-10T00:00:00Z".to_owned()]
    );
    assert_eq!(doctored(&store, &none, false).notes.len(), 0);
    for (answer, said) in [
        (
            json!({ "active": false }).to_string(),
            "ada's Approve token for open: GitLab says it no longer works; they hand over a new one",
        ),
        (
            json!({ "active": true, "expires_at": "2026-01-01" }).to_string(),
            "ada's Approve token for open: it ended at 2026-01-01T00:00:00Z; they hand over a new one",
        ),
    ] {
        let script = scripted(&[vec![(TOKEN_SELF, 200, answer)]]);
        assert_eq!(doctored(&store, &script, true).mistakes, [said.to_owned()]);
    }
    let far = scripted(&[vec![(
        TOKEN_SELF,
        200,
        json!({ "active": true, "expires_at": "2027-12-01" }).to_string(),
    )]]);
    let found = doctored(&store, &far, true);
    assert!(found.notes.is_empty() && found.mistakes.is_empty());
    let unreachable = scripted(&[vec![(TOKEN_SELF, 503, "{}".to_owned())]]);
    assert_eq!(doctored(&store, &unreachable, true).mistakes.len(), 1);
    let mut unreadable = held(&review_offer());
    unreadable.fault = Fault::ReadsApproveTokens;
    assert_eq!(doctored(&unreadable, &none, true).mistakes.len(), 1);
    let unopened = held(&review_offer());
    keep_under(
        &unopened,
        ("another-key", "glpat-approve"),
        (None, Some(42)),
    );
    let found = doctored(&unopened, &none, true);
    assert_eq!(found.mistakes.len(), 1);
    assert!(found.mistakes[0].contains("does not open"));
    assert_eq!(none.seen().len(), 0);
    let paged_store = held(&review_offer());
    keep(&paged_store, "glpat-approve", (None, None));
    let found = serving_with((&paged(), &paged_store), &none, (NOON, true), |serving| {
        pollster::block_on(herald_flows::approve_tokens_doctored(serving))
    });
    assert!(found.notes.is_empty() && found.mistakes.is_empty());
}

#[test]
fn the_operator_stores_a_person_s_token_held_to_them_and_deletes_it() {
    let config = expiring();
    let store = held(&review_offer());
    let name = SourceName::new("open");
    let token = lunarlight_secret::Secret::named("the token", "glpat-ada");
    let by_operator = |script: &Script, token: Option<&_>, person: &str| {
        serving_with((&config, &store), script, (NOON, true), |serving| {
            pollster::block_on(herald_flows::approve_token_by_operator(
                serving,
                (&name, person),
                token,
            ))
        })
    };
    let others = scripted(&[token_self(7)]);
    let refused = by_operator(&others, Some(&token), "ada").unwrap_err();
    assert!(refused.contains("mallory's, not ada's"), "{refused}");
    assert!(kept_token(&store).is_none());
    let ended = scripted(&[vec![(
        TOKEN_SELF,
        200,
        json!({ "active": true, "expires_at": "2026-01-01", "user_id": 42 }).to_string(),
    )]]);
    let refused = by_operator(&ended, Some(&token), "ada").unwrap_err();
    assert!(refused.contains("ended at 2026-01-01"), "{refused}");
    assert!(kept_token(&store).is_none());
    let own = scripted(&[token_self(42)]);
    assert_eq!(
        by_operator(&own, Some(&token), "ada"),
        Ok(herald_flows::Handed::Stored(Some(
            "2027-06-30T00:00:00Z".parse::<Timestamp>().unwrap()
        )))
    );
    assert_eq!(kept_token(&store).unwrap().owner, Some(42));
    let none = scripted(&[]);
    assert_eq!(
        by_operator(&none, None, "ada"),
        Ok(herald_flows::Handed::Deleted)
    );
    assert!(kept_token(&store).is_none());
    assert_eq!(
        by_operator(&none, None, "bo"),
        Err("[people] names nobody by that name".to_owned())
    );
    let unpressed = serving_with((&config, &store), &none, (NOON, false), |serving| {
        pollster::block_on(herald_flows::approve_token_by_operator(
            serving,
            (&name, "ada"),
            Some(&token),
        ))
    });
    assert!(unpressed.is_err());
    let unbound = unbound();
    for (fault, said) in [
        (
            Fault::ApproveTokensConflict,
            "another hand-over stored a token first",
        ),
        (Fault::WritesApproveTokens, "the token could not be stored"),
    ] {
        let mut failing = held(&review_offer());
        failing.fault = fault;
        let refused = serving_with((&unbound, &failing), &none, (NOON, true), |serving| {
            pollster::block_on(herald_flows::approve_token_by_operator(
                serving,
                (&name, "ada"),
                Some(&token),
            ))
        })
        .unwrap_err();
        assert!(refused.contains(said), "{refused}");
    }
}
