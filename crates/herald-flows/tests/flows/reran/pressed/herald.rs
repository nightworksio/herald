//! A Review press on a GitLab source approving as herald's bot: refused
//! with the fix where no bot token is given, confirmed first, and approved
//! once only where the presser and the bot hold their roles (ADR-0111).

use herald_core::PressAnswer;

use super::stored::{answered_as, loaded, opened_at, review, review_offer, serving_with};
use super::*;

const APPROVE: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1/approve";
const ACCOUNT: &str = "https://gitlab.com/api/v4/users?username=ada";
const PRESSER_ROLE: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/members/all/7";
const BOT: &str = "https://gitlab.com/api/v4/user";
const BOT_ROLE: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/members/all/42";
const COMMITS: &str =
    "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1/commits?per_page=100";
const APPROVALS: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1/approvals";

/// The config text of a GitLab source approving as herald, with
/// `approve_bot` where given.
fn botted_text(approve_bot: Option<&str>) -> String {
    let bot = approve_bot.map_or_else(String::new, |bot| format!("approve_bot = {bot}\n"));
    config_text("ada")
        .replace(
            "kind = \"github\"\nrepository = \"o/open\"",
            "kind = \"gitlab\"\nrepository = \"g/open\"",
        )
        .replace("\"github.com\" = \"ada\"", "\"gitlab.com\" = \"ada\"")
        .replace(
            "sign_in = { client_id = \"Iv23liClient\" }\n",
            &format!("sign_in = {{ client_id = \"Iv23liClient\" }}\n{bot}"),
        )
}

const BOT_TOKEN: &str = "{ token = { secret = \"HERALD_BOT\" } }";

fn botted(approve_bot: Option<&str>) -> Config {
    loaded(&botted_text(approve_bot))
}

fn bot_config() -> Config {
    botted(Some(BOT_TOKEN))
}

fn json_at(url: &'static str, body: &serde_json::Value) -> (&'static str, u16, String) {
    (url, 200, body.to_string())
}

/// GitLab's answers, in order, up to the approval: the merge request, the
/// presser's account and role, the merge request's commits, the bot's user
/// and role.
fn read_through(presser: u64, bot: u64) -> Vec<(&'static str, u16, String)> {
    let mut answers = presser_through(presser);
    answers.push(commits_by("Grace"));
    answers.extend([
        json_at(BOT, &json!({ "id": 42, "username": "herald_bot" })),
        json_at(BOT_ROLE, &json!({ "access_level": bot })),
    ]);
    answers
}

/// GitLab's answers up to the presser's role: the merge request, the
/// presser's account and role.
fn presser_through(presser: u64) -> Vec<(&'static str, u16, String)> {
    vec![
        opened_at(HEAD),
        json_at(
            ACCOUNT,
            &json!([{ "id": 7, "username": "Ada", "name": "Ada L" }]),
        ),
        json_at(PRESSER_ROLE, &json!({ "access_level": presser })),
    ]
}

/// The merge request's one commit, authored and committed as `name`.
fn commits_by(name: &str) -> (&'static str, u16, String) {
    json_at(
        COMMITS,
        &json!([{ "author_name": "Grace", "committer_name": name }]),
    )
}

/// [`read_through`] a presser and a bot holding their roles, then who
/// approved: `approvers`.
fn approved_already(approvers: &[&str]) -> Vec<(&'static str, u16, String)> {
    let mut answers = read_through(50, 30);
    let named: Vec<serde_json::Value> = approvers
        .iter()
        .map(|username| json!({ "user": { "username": username } }))
        .collect();
    answers.push(json_at(APPROVALS, &json!({ "approved_by": named })));
    answers
}

fn approved_by(username: &str) -> (&'static str, u16, String) {
    json_at(
        APPROVE,
        &json!({ "approved_by": [ { "user": { "username": username } } ] }),
    )
}

fn botting() -> FakeSecrets {
    secrets().with("HERALD_BOT", "bot-value")
}

fn pressed_as(config: &Config, store: &Failing, script: &Script, stage: Stage) -> Answer {
    answered_by(
        (config, store),
        script,
        (&review(stage), NOON),
        (Some(botting()), &FakeMacs),
    )
}

fn approved(script: &Script) -> bool {
    script.seen().iter().any(|line| line.ends_with("/approve"))
}

#[test]
fn a_review_press_is_confirmed_first_then_approved_once_as_herald_s_bot() {
    let config = bot_config();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let asked = pressed_as(&config, &store, &none, Stage::Pressed);
    assert_eq!(asked.trouble, None);
    assert!(answered_as(&store, PressAnswer::Confirming));
    assert_eq!(none.seen(), Vec::<String>::new());
    assert_eq!(kept(&store).pressed, None);
    let mut answers = approved_already(&["grace"]);
    answers.push(approved_by("herald_bot"));
    let script = scripted(&[answers]);
    let done = pressed_as(&config, &store, &script, Stage::Confirmed);
    assert!(approved(&script), "{:?}", script.seen());
    assert_eq!(kept(&store).pressed, Some(NOON));
    assert_eq!(done.trouble, None);
    assert!(answered_as(&store, PressAnswer::Done));
    let again = scripted(&[]);
    let in_hand = pressed_as(&config, &store, &again, Stage::Confirmed);
    assert!(!approved(&again));
    assert!(in_hand.said.contains("already"), "{}", in_hand.said);
}

#[test]
fn a_source_approving_as_herald_with_no_bot_token_refuses_review_naming_the_fix() {
    let config = botted(None);
    for stage in [Stage::Pressed, Stage::Confirmed] {
        let store = held(&review_offer());
        let none = scripted(&[]);
        let refused = pressed_as(&config, &store, &none, stage);
        assert!(
            refused.said.contains("has given it no approve"),
            "{}",
            refused.said
        );
        assert!(
            refused.said.contains("to open the merge request"),
            "{}",
            refused.said
        );
        assert_eq!(none.seen(), Vec::<String>::new());
        assert_eq!(kept(&store).pressed, None);
    }
}

#[test]
fn a_presser_or_bot_short_of_its_role_or_unknown_to_gitlab_approves_nothing() {
    let config = bot_config();
    let unknown = vec![opened_at(HEAD), json_at(ACCOUNT, &json!([]))];
    let unread_role = vec![
        opened_at(HEAD),
        json_at(ACCOUNT, &json!([{ "id": 7, "username": "ada" }])),
        (PRESSER_ROLE, 500, "{}".to_owned()),
    ];
    let unread_bot = vec![
        opened_at(HEAD),
        json_at(ACCOUNT, &json!([{ "id": 7, "username": "ada" }])),
        json_at(PRESSER_ROLE, &json!({ "access_level": 40 })),
        commits_by("Grace"),
        (BOT, 401, "{}".to_owned()),
    ];
    let unread_account = vec![opened_at(HEAD), (ACCOUNT, 500, "{}".to_owned())];
    let mut unread_approvals = read_through(40, 30);
    unread_approvals.push((APPROVALS, 503, "{}".to_owned()));
    let mut unnamed = approved_already(&[]);
    unnamed.push(approved_by("someone"));
    let mut refused_call = approved_already(&[]);
    refused_call.push((APPROVE, 401, "{}".to_owned()));
    let authored = vec![(
        "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1",
        200,
        json!({ "iid": 7, "title": "t", "web_url": "https://gitlab.com/o/r/-/merge_requests/7",
                "created_at": "2026-11-01T10:00:00Z", "state": "opened", "sha": HEAD, "author": { "username": "ada" } }).to_string(),
    )];
    for (answers, said, approves) in [
        (read_through(30, 30), "which you do not hold", false),
        (
            read_through(40, 20),
            "holds less than the Developer role",
            false,
        ),
        (
            approved_already(&["ADA"]),
            "already in your own name",
            false,
        ),
        (
            approved_already(&["grace", "herald_bot"]),
            "for an earlier press",
            false,
        ),
        (unread_approvals, "503", false),
        (unknown, "names no account ada", false),
        (unread_role, "500", false),
        (unread_bot, "401", false),
        (unread_account, "500", false),
        (authored, "you opened this one", false),
        (unnamed, "did not name herald", true),
        (refused_call, "401", true),
    ] {
        let store = held(&review_offer());
        let script = scripted(&[answers]);
        let refused = pressed_as(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert_eq!(approved(&script), approves, "{said}: {:?}", script.seen());
        assert_eq!(kept(&store).pressed.is_some(), approves, "{said}");
    }
}

#[test]
fn a_confirm_press_with_no_bot_secret_no_connection_or_a_lost_write_approves_nothing() {
    let config = bot_config();
    let store = held(&review_offer());
    let script = scripted(&[approved_already(&[])]);
    let unreadable = answered_by(
        (&config, &store),
        &script,
        (&review(Stage::Confirmed), NOON),
        (Some(secrets()), &FakeMacs),
    );
    assert!(unreadable.trouble.is_some());
    assert!(!approved(&script));
    let pressless = answered(
        (&config, &store),
        &scripted(&[]),
        (&review(Stage::Confirmed), NOON),
        false,
    );
    assert!(
        pressless.said.contains("takes no press"),
        "{}",
        pressless.said
    );
    let elsewhere = loaded(
        &botted_text(Some(BOT_TOKEN))
            .replace("[sources.open]", "[sources.other]")
            .replace("sources = [\"open\"]", "sources = [\"other\"]"),
    );
    let unreached = answered_over(
        ((&elsewhere, &config), &store),
        &scripted(&[]),
        (&review(Stage::Confirmed), NOON),
        (Some(botting()), &FakeMacs),
    );
    assert!(
        unreached.said.contains("no forge source"),
        "{}",
        unreached.said
    );
    let mut unwritable = held(&review_offer());
    unwritable.fault = Fault::WritesActions;
    let script = scripted(&[approved_already(&[])]);
    let lost = pressed_as(&config, &unwritable, &script, Stage::Confirmed);
    assert!(!approved(&script));
    assert!(lost.said.contains("already"), "{}", lost.said);
    assert!(answered_as(&unwritable, PressAnswer::InHand));
}

#[test]
fn doctor_names_the_user_gitlab_names_for_the_bot_s_token_or_why_it_does_not_work() {
    let doctored = |config: &Config, script: &Script, takes: bool| {
        let store = held(&review_offer());
        serving_with((config, &store), script, (NOON, takes), |serving| {
            pollster::block_on(herald_flows::approve_bot_doctored(serving))
        })
    };
    let named = scripted(&[vec![json_at(
        BOT,
        &json!({ "id": 42, "username": "herald_bot" }),
    )]]);
    let found = doctored(&bot_config(), &named, true);
    assert_eq!(
        found.notes,
        [
            "herald's bot on the source open: GitLab names its token's user herald_bot; its role on each project is read right before each approval"
        ]
    );
    assert_eq!(found.mistakes.len(), 0);
    let refused = scripted(&[vec![(BOT, 401, "{}".to_owned())]]);
    let found = doctored(&bot_config(), &refused, true);
    assert_eq!(found.mistakes.len(), 1);
    assert!(found.mistakes[0].contains("401"));
    let unset = botted(Some("{ token = { secret = \"HERALD_UNSET\" } }"));
    let found = doctored(&unset, &scripted(&[]), true);
    assert!(found.mistakes[0].contains("its token could not be read"));
    for (config, takes) in [(bot_config(), false), (botted(None), true)] {
        let none = scripted(&[]);
        let found = doctored(&config, &none, takes);
        assert!(found.notes.is_empty() && found.mistakes.is_empty());
        assert_eq!(none.seen(), Vec::<String>::new());
    }
}

#[test]
fn a_presser_who_added_a_commit_or_a_merge_request_of_unknown_author_or_commits_approves_nothing() {
    let config = bot_config();
    let mut committed = presser_through(50);
    committed.push(commits_by("ada l"));
    let mut uncounted = presser_through(50);
    let many: Vec<serde_json::Value> = (0..herald_kinds::MOST_COMMITS)
        .map(|_| json!({ "author_name": "Grace", "committer_name": "Grace" }))
        .collect();
    uncounted.push(json_at(COMMITS, &json!(many)));
    let mut unread = presser_through(50);
    unread.push((COMMITS, 500, "{}".to_owned()));
    let authorless = vec![(
        "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1",
        200,
        json!({ "iid": 7, "title": "t", "web_url": "https://gitlab.com/o/r/-/merge_requests/7",
                "created_at": "2026-11-01T10:00:00Z", "state": "opened", "sha": HEAD })
        .to_string(),
    )];
    for (answers, said) in [
        (committed, "you added a commit"),
        (uncounted, "more commits than herald reads"),
        (unread, "500"),
        (authorless, "names no author"),
    ] {
        let store = held(&review_offer());
        let script = scripted(&[answers]);
        let refused = pressed_as(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert!(!approved(&script), "{said}");
        assert_eq!(kept(&store).pressed, None, "{said}");
    }
    let unrefusing = botted(Some(
        "{ token = { secret = \"HERALD_BOT\" }, committers = false }",
    ));
    let mut answers = presser_through(50);
    answers.extend([
        json_at(BOT, &json!({ "id": 42, "username": "herald_bot" })),
        json_at(BOT_ROLE, &json!({ "access_level": 30 })),
        json_at(APPROVALS, &json!({ "approved_by": [] })),
        approved_by("herald_bot"),
    ]);
    let store = held(&review_offer());
    let script = scripted(&[answers]);
    pressed_as(&unrefusing, &store, &script, Stage::Confirmed);
    assert!(approved(&script), "{:?}", script.seen());
    assert!(!script.seen().iter().any(|line| line.contains("/commits")));
}
