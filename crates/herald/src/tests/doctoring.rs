use herald_compose::Hosting;
use serde_json::{Value, json};

use super::setup_queue::DEFAULTS;
use super::world::forge::Holds;
use super::world::*;
use crate::*;

/// The doctor report `run` printed, as herald's own section with each
/// note, mistake and value still to fill its checks say beside it.
pub(super) fn reported(run: &Run) -> Value {
    let report: Value = serde_json::from_str(run.out.trim_end()).unwrap_or(Value::Null);
    assert_eq!(report["version"], 1, "{}{}", run.out, run.err);
    assert_eq!(report["name"], "herald doctor", "{report}");
    let said = |id: &str| -> Value {
        report["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|check| check["id"] == id)
            .map(|check| check["what"].clone())
            .collect()
    };
    let mut view = report["extension"].clone();
    view["notes"] = said("note");
    view["mistakes"] = said("mistake");
    view["unfilled"] = said("unfilled");
    view
}

#[test]
fn doctor_prints_its_findings_as_json_with_the_first_layer_of_each_gap() {
    let world = World::default();
    let deno_kv = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"deno-kv\""));
    let run = herald(&deno_kv, &world, &["doctor", "--format", "json"]);
    assert_eq!(run.code, STOPPED, "{}", run.err);
    let report = reported(&run);
    assert_eq!(report["layer"], "actions");
    assert_eq!(report["online"], false);
    assert_eq!(
        report["gaps"],
        json!([{
            "feature": "keeping records in deno-kv",
            "key": "store.kind",
            "why": "this herald keeps records in sqlite, postgres, d1, durable-object, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers, actions-cache or repo-variables; set [store] kind to one of them",
            "first_layer": "serverless",
        }])
    );
    assert_eq!(report["mistakes"], json!([]));
    assert!(
        report["notes"]
            .as_array()
            .is_some_and(|notes| !notes.is_empty())
    );
    let unstored = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"nowhere\""));
    let unread = herald(
        &unstored,
        &world,
        &["doctor", "--format", "json", "--layer", "worker"],
    );
    assert_eq!(unread.code, MISTAKEN);
    let report = reported(&unread);
    assert_eq!(report["layer"], "worker");
    assert_eq!(report["gaps"], json!([]));
    assert!(
        report["mistakes"]
            .as_array()
            .is_some_and(|mistakes| mistakes.len() == 1),
        "{report}"
    );
    assert!(
        report["notes"][0]
            .as_str()
            .is_some_and(|note| note
                .starts_with("[files] allowed may name directories inside the config's own")),
        "{report}"
    );
    let text = herald(&unstored, &world, &["doctor"]);
    assert_eq!((text.code, text.out.as_str()), (MISTAKEN, ""));
    assert_ne!(text.err, "");
}

#[test]
fn json_keeps_every_mask_on_standard_error() {
    let mut actions = setup(CONFIG);
    actions
        .vars
        .insert("GITHUB_ACTIONS".to_owned(), "true".to_owned());
    let run = herald(&actions, &World::default(), &["doctor", "--format", "json"]);
    assert_eq!(run.code, DONE, "{}", run.err);
    assert!(run.err.contains("::add-mask::"), "{}", run.err);
    assert_eq!(reported(&run)["gaps"], json!([]));
    let text = herald(&actions, &World::default(), &["doctor"]);
    assert!(text.out.contains("::add-mask::"), "{}", text.out);
}

#[test]
fn the_committed_schema_is_the_one_the_report_generates() {
    assert_eq!(
        doctor_schema(),
        include_str!("../../../../herald-doctor.schema.json"),
        "regenerate it: cargo run -p herald --example doctor-schema > herald-doctor.schema.json"
    );
}

#[test]
fn each_layer_is_its_own_and_the_hosts_settings_are_read_here() {
    let world = World::default();
    let named: Vec<String> = <cli::Layer as clap::ValueEnum>::value_variants()
        .iter()
        .filter_map(clap::ValueEnum::to_possible_value)
        .map(|value| value.get_name().to_owned())
        .collect();
    let hosts: Vec<&str> = Hosting::ALL.iter().map(|hosting| hosting.name()).collect();
    assert_eq!(named, hosts);
    let every = Hosting::layers();
    assert!(every.windows(2).all(|pair| pair[0].tier <= pair[1].tier));
    let mut fastly = setup(CONFIG);
    let rounds = "rounds of polling and housekeeping, which HERALD_ROUND_SECRET asks for, is served only where its setting is made";
    let run = herald(&fastly, &world, &["doctor", "--layer", "fastly"]);
    assert!(run.out.contains(rounds), "{}", run.out);
    let online = herald(
        &fastly,
        &world,
        &["doctor", "--layer", "fastly", "--online"],
    );
    assert_eq!(online.code, STOPPED, "{}", online.out);
    fastly
        .vars
        .insert("HERALD_ROUND_SECRET".to_owned(), "round-secret".to_owned());
    let set = herald(&fastly, &world, &["doctor", "--layer", "fastly"]);
    assert!(!set.out.contains(rounds), "{}", set.out);
    let azure = herald(&setup(CONFIG), &world, &["doctor", "--layer", "azure"]);
    assert!(
        azure
            .out
            .contains("On the azure layer, the poll and housekeep timer triggers in deploy/azure asks for rounds"),
        "{}",
        azure.out
    );
    for (layer, shipped) in [
        (
            Hosting::Lambda,
            [
                include_str!("../../../../deploy/lambda/template.yaml"),
                "rate(5 minutes)",
                "rate(5 minutes)",
            ],
        ),
        (
            Hosting::Azure,
            [
                concat!(
                    include_str!("../../../../deploy/azure/poll/function.json"),
                    include_str!("../../../../deploy/azure/housekeep/function.json")
                ),
                "\"0 */5 * * * *\"",
                "\"0 17 * * * *\"",
            ],
        ),
    ] {
        let [files, poll, housekeep] = shipped;
        assert!(
            files.contains(poll) && files.contains(housekeep),
            "{layer:?}"
        );
        let every = if poll == housekeep {
            herald_compose::POLLED
        } else {
            herald_compose::HOUSEKEPT
        };
        let asked = matches!(
            layer.rounds(),
            herald_flows::Rounds::Platform(cadence)
                if (&cadence.poll, &cadence.housekeep)
                    == (
                        &herald_flows::Period::Every(herald_compose::POLLED),
                        &herald_flows::Period::Every(every)
                    )
        );
        assert!(asked, "{layer:?}");
    }
    let lambda = herald(&setup(CONFIG), &world, &["doctor", "--layer", "lambda"]);
    assert!(
        lambda
            .out
            .contains("a poll every 5m and housekeeping every 5m, as shipped"),
        "{}",
        lambda.out
    );
}

const ARN: &str = "arn:aws:secretsmanager:eu-west-1:111122223333:secret:herald";

#[test]
fn online_doctor_reads_the_secrets_the_secret_herald_secrets_arn_names_holds() {
    let world = World::default();
    {
        let mut state = world.state.lock().unwrap();
        state.discord = vec![
            ("/users/@me".to_owned(), 200, "{}".to_owned()),
            (
                "/channels/1566200000000000100".to_owned(),
                200,
                "{}".to_owned(),
            ),
        ];
        state.managed = Some((
            200,
            json!({ "ARN": ARN, "SecretString": json!({ "HERALD_DISCORD_TOKEN": "bot-token" }).to_string() }),
        ));
    }
    let mut stored = setup(CONFIG);
    stored.vars.remove("HERALD_DISCORD_TOKEN");
    for (name, value) in [
        ("HERALD_SECRETS_ARN", ARN),
        ("AWS_REGION", "eu-west-1"),
        ("AWS_ACCESS_KEY_ID", "AKID"),
        ("AWS_SECRET_ACCESS_KEY", "secret-key"),
    ] {
        stored.vars.insert(name.to_owned(), value.to_owned());
    }
    let offline = herald(&stored, &world, &["doctor"]);
    assert!(
        offline.out.contains("HERALD_DISCORD_TOKEN"),
        "{}",
        offline.out
    );
    assert_eq!(world.state.lock().unwrap().asked_for, Vec::new());
    let run = herald(&stored, &world, &["doctor", "--online"]);
    assert_eq!(run.code, DONE, "{}", run.out);
    assert!(
        run.out
            .contains("The destination \"discord\" takes its credential."),
        "{}",
        run.out
    );
    assert!(!run.out.contains("bot-token"), "{}", run.out);
    assert_eq!(
        world.state.lock().unwrap().asked_for,
        [(
            "secretsmanager.GetSecretValue".to_owned(),
            json!({ "SecretId": ARN })
        )]
    );
    world.state.lock().unwrap().managed = Some((400, json!({ "__type": "AccessDeniedException" })));
    let refused = herald(&stored, &world, &["doctor", "--online"]);
    assert_eq!(refused.code, STOPPED, "{}", refused.out);
    assert!(
        refused.out.contains(&format!(
            "reading the secrets Secrets Manager holds, which HERALD_SECRETS_ARN asks for, cannot be served: the secret {ARN} could not be read: Secrets Manager answered 400, AccessDeniedException."
        )),
        "{}",
        refused.out
    );
}

#[test]
fn online_doctor_asks_each_destination_and_reads_every_secret() {
    let world = World::default();
    world.state.lock().unwrap().discord = vec![
        ("/users/@me".to_owned(), 200, "{}".to_owned()),
        (
            "/channels/1566200000000000100".to_owned(),
            200,
            "{}".to_owned(),
        ),
    ];
    let run = herald(
        &setup(CONFIG),
        &world,
        &["doctor", "--online", "--format", "json"],
    );
    assert_eq!(run.code, DONE, "{}", run.out);
    let report = reported(&run);
    assert_eq!(report["online"], true);
    assert!(
        report["notes"].as_array().is_some_and(
            |notes| notes.contains(&json!("The destination \"discord\" takes its credential."))
        ),
        "{report}"
    );
    world.state.lock().unwrap().discord = vec![("/users/@me".to_owned(), 401, "{}".to_owned())];
    let refused = herald(&setup(CONFIG), &world, &["doctor", "--online"]);
    assert_eq!(refused.code, STOPPED, "{}", refused.out);
    assert!(
        refused.out.contains("posting through the destination \"discord\", which destinations.discord asks for, cannot be served: Discord refuses its credential, answering 401."),
        "{}",
        refused.out
    );
    let mut unset = setup(CONFIG);
    unset.vars.remove("HERALD_DISCORD_TOKEN");
    let unread = herald(&unset, &world, &["doctor", "--online"]);
    assert_eq!(unread.code, STOPPED, "{}", unread.out);
    assert!(
        unread.out.contains(
            "reading the secret HERALD_DISCORD_TOKEN, which destinations.discord.token asks for, cannot be served"
        ),
        "{}",
        unread.out
    );
    assert!(
        unread.out.contains("No destination is asked, as "),
        "{}",
        unread.out
    );
    assert!(
        !unread.out.contains("No session is opened"),
        "{}",
        unread.out
    );
    let unreachable = setup(&CONFIG.replace(
        "kind = \"discord\"\n",
        "kind = \"discord\"\napi = \"https://unreachable.example/api/v10\"\n",
    ));
    let unconnected = herald(&unreachable, &world, &["doctor", "--online"]);
    assert!(
        unconnected.out.contains(
            "No destination is asked, as https://unreachable.example/api/v10 cannot be reached."
        ),
        "{}",
        unconnected.out
    );
}

#[test]
fn online_doctor_names_a_repository_its_source_waits_for_as_not_found() {
    let waiting = setup(&CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\nmissing = \"wait\"\n",
    ));
    let world = World::default();
    let answered = |path: &str| (path.to_owned(), 200, "{}".to_owned());
    world.state.lock().unwrap().discord = vec![
        answered("/users/@me"),
        answered("/channels/1566200000000000100"),
    ];
    world
        .state
        .lock()
        .unwrap()
        .forge
        .insert(REPOSITORY.to_owned(), (404, "{}".to_owned()));
    let run = herald(
        &waiting,
        &world,
        &["doctor", "--online", "--format", "json"],
    );
    assert_eq!(run.code, DONE, "{}", run.out);
    let report = reported(&run);
    assert!(
        report["notes"].as_array().is_some_and(|notes| notes.contains(&json!(
            "The source cli: GitHub's repository was not found; each poll reads it again until it is found, as missing = \"wait\" says."
        ))),
        "{report}"
    );
}

#[test]
fn online_doctor_counts_the_workflow_it_runs_from_as_herald_s_own_writer() {
    let mut signed = setup(&format!("{CONFIG}\n{DEFAULTS}"));
    signed.vars.insert(
        "HERALD_GITHUB_MERGE_TOKEN".to_owned(),
        "merge-token".to_owned(),
    );
    let world = World::default();
    {
        let mut state = world.state.lock().unwrap();
        for (path, body) in [
            (
                "/repos/cli/cli/actions/permissions/workflow",
                r#"{"default_workflow_permissions":"read"}"#,
            ),
            (
                "/repos/cli/cli/git/trees/main:.github/workflows",
                r#"{"sha":"b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1","truncated":false,"tree":[{"path":"herald.yml","type":"blob","mode":"100644","sha":"1111111111111111111111111111111111111111","size":80}]}"#,
            ),
            (
                "/orgs/cli/installations?per_page=100",
                r#"{"installations":[]}"#,
            ),
        ] {
            state.forge.insert(path.to_owned(), (200, body.to_owned()));
        }
        state.raw.insert(
            "/repos/cli/cli/contents/.github/workflows/herald.yml?ref=main".to_owned(),
            "on: push\njobs:\n  merge:\n    permissions:\n      contents: write\n    runs-on: x\n"
                .to_owned(),
        );
    }
    let noted = |run: &Run, said: &str| {
        reported(run)["notes"].as_array().is_some_and(|notes| {
            notes
                .iter()
                .any(|note| note.as_str().is_some_and(|note| note.contains(said)))
        })
    };
    let written = "the workflow .github/workflows/herald.yml may write the repository's contents";
    let online = ["doctor", "--online", "--format", "json"];
    let elsewhere = herald(&signed, &world, &online);
    assert!(noted(&elsewhere, written), "{}", elsewhere.out);
    signed.vars.insert(
        "GITHUB_API_URL".to_owned(),
        "https://api.github.com".to_owned(),
    );
    signed.vars.insert(
        "GITHUB_WORKFLOW_REF".to_owned(),
        "cli/cli/.github/workflows/herald.yml@refs/heads/main".to_owned(),
    );
    let running = herald(&signed, &world, &online);
    assert!(!noted(&running, written), "{}", running.out);
    assert!(
        noted(
            &running,
            "no workflow's token and no App but herald's own may write the repository's contents"
        ),
        "{}",
        running.out
    );
}

#[test]
fn online_doctor_asks_each_destination_where_a_source_s_token_cannot_be_read() {
    let tokened = setup(&CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\ntoken = { secret = \"HERALD_CLI_TOKEN\" }\n",
    ));
    let world = World::default();
    let answered = |path: &str| (path.to_owned(), 200, "{}".to_owned());
    world.state.lock().unwrap().discord = vec![
        answered("/users/@me"),
        answered("/channels/1566200000000000100"),
    ];
    let run = herald(
        &tokened,
        &world,
        &["doctor", "--online", "--format", "json"],
    );
    let report = reported(&run);
    let notes = report["notes"].as_array().cloned().unwrap_or_default();
    assert!(
        notes.iter().any(|note| note
            .as_str()
            .is_some_and(|note| note.starts_with("No source is asked, as "))),
        "{report}"
    );
    assert!(
        notes.contains(&json!("The destination \"discord\" takes its credential.")),
        "{report}"
    );
}

#[test]
fn online_doctor_opens_each_session_and_names_an_app_token_slack_refuses() {
    let world = World::default();
    world.state.lock().unwrap().discord = vec![
        ("/users/@me".to_owned(), 200, "{}".to_owned()),
        (
            "/channels/1566200000000000100".to_owned(),
            200,
            "{}".to_owned(),
        ),
        (
            "/apps.connections.open".to_owned(),
            200,
            r#"{"ok": false, "error": "missing_scope", "needed": "connections:write"}"#.to_owned(),
        ),
    ];
    let socketed = format!(
        "{CONFIG}[destinations.slack]\nkind = \"slack\"\ntoken = {{ secret = \"HERALD_DISCORD_TOKEN\" }}\n[destinations.slack.interactions]\nvia = \"socket\"\napp = {{ secret = \"HERALD_DISCORD_TOKEN\" }}\n"
    );
    let run = herald(&setup(&socketed), &world, &["doctor", "--online"]);
    assert!(
        run.out.contains("carrying commands over the session of the destination \"slack\", which destinations.slack.interactions asks for, cannot be served: Slack's Socket Mode could not be opened: Slack opened no Socket Mode connection: missing_scope."),
        "{}",
        run.out
    );
    assert!(!run.out.contains("discord-token"), "{}", run.out);
    assert!(
        world
            .state
            .lock()
            .unwrap()
            .seen
            .contains(&"POST https://slack.com/api/apps.connections.open".to_owned())
    );
    let unset = socketed.replace(
        "app = { secret = \"HERALD_DISCORD_TOKEN\" }",
        "app = { secret = \"HERALD_UNSET_APP\" }",
    );
    let unopened = herald(&setup(&unset), &World::default(), &["doctor", "--online"]);
    assert!(
        unopened.out.contains("No session is opened, as "),
        "{}",
        unopened.out
    );
    let offline = herald(&setup(&socketed), &World::default(), &["doctor"]);
    assert!(
        !offline.out.contains("Socket Mode could not be opened"),
        "{}",
        offline.out
    );
}

#[test]
fn an_actor_on_fastly_is_noted_until_its_egress_is_said_to_be_guarded() {
    let mut fastly = setup(&format!(
        "{CONFIG}[destinations.fedi]\nkind = \"activitypub\"\ndomain = \"herald.example\"\nkey = {{ secret = \"HERALD_ACTIVITYPUB_KEY\" }}\n"
    ));
    let guard = "herald's own ActivityPub actor, which destinations.fedi asks for, is served only where its setting is made";
    let unguarded = herald(&fastly, &World::default(), &["doctor", "--layer", "fastly"]);
    assert!(unguarded.out.contains(guard), "{}", unguarded.out);
    fastly
        .vars
        .insert("HERALD_EGRESS_GUARDED".to_owned(), "yes".to_owned());
    let unsaid = herald(&fastly, &World::default(), &["doctor", "--layer", "fastly"]);
    assert!(unsaid.out.contains(guard), "{}", unsaid.out);
    fastly
        .vars
        .insert("HERALD_EGRESS_GUARDED".to_owned(), "true".to_owned());
    let guarded = herald(&fastly, &World::default(), &["doctor", "--layer", "fastly"]);
    assert!(!guarded.out.contains(guard), "{}", guarded.out);
}

#[test]
fn an_azure_server_warns_of_what_the_azure_layer_cannot_serve() {
    let mut azure = setup(&CONFIG.replace(
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }\n",
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }\n[destinations.discord.interactions]\napplication = \"1566184281406177000\"\nvia = \"gateway\"\n",
    ));
    azure
        .vars
        .insert("FUNCTIONS_CUSTOMHANDLER_PORT".to_owned(), "0".to_owned());
    let warned = "warning: a session carrying commands, which destinations.discord.interactions.via asks for, cannot be served: a session is held open only on the worker or server layer";
    let served = herald_until(
        &azure,
        &World::default(),
        &["server"],
        std::future::ready(()),
    );
    assert!(served.out.contains(warned), "{}{}", served.out, served.err);
    azure.vars.remove("FUNCTIONS_CUSTOMHANDLER_PORT");
    azure
        .vars
        .insert("HERALD_LISTEN".to_owned(), "127.0.0.1:0".to_owned());
    let held = herald_until(
        &azure,
        &World::default(),
        &["server"],
        std::future::ready(()),
    );
    assert!(!held.out.contains(warned), "{}", held.out);
}

#[test]
fn post_sends_one_test_message_per_route_and_keeps_no_record() {
    let world = World::default();
    let asked = [
        ("/users/@me".to_owned(), 200, "{}".to_owned()),
        (
            "/channels/1566200000000000100".to_owned(),
            200,
            "{}".to_owned(),
        ),
    ];
    let mut answers = asked.to_vec();
    answers.push((
        "/channels/1566200000000000100/messages".to_owned(),
        200,
        r#"{"id":"1"}"#.to_owned(),
    ));
    world.state.lock().unwrap().discord = answers;
    let run = herald(&setup(CONFIG), &world, &["doctor", "--online", "--post"]);
    assert_eq!(run.code, DONE, "{}", run.out);
    assert!(
        run.out
            .contains("A test message was posted on the route releases (post) as message 1, its destination answering no link."),
        "{}",
        run.out
    );
    let state = world.state.lock().unwrap();
    let files = state.branch.0.files();
    assert!(files.is_empty(), "{files:?}");
    drop(state);
    let mut refused = asked.to_vec();
    refused.push((
        "/channels/1566200000000000100/messages".to_owned(),
        403,
        r#"{"message":"Missing Permissions"}"#.to_owned(),
    ));
    world.state.lock().unwrap().discord = refused;
    let stopped = herald(&setup(CONFIG), &world, &["doctor", "--online", "--post"]);
    assert_eq!(stopped.code, STOPPED, "{}", stopped.out);
    assert!(
        stopped
            .out
            .contains("posting a test message on the route releases, which routes[0] asks for, cannot be served: releases: stopped: "),
        "{}",
        stopped.out
    );
    let unasked = herald(&setup(CONFIG), &world, &["doctor", "--post"]);
    assert_eq!(unasked.code, 2, "{}", unasked.err);
}

#[test]
fn a_test_message_that_did_not_land_is_named_at_its_own_route() {
    let world = World::default();
    let answered = |path: &str, status: u16, body: &str| (path.to_owned(), status, body.to_owned());
    world.state.lock().unwrap().discord = vec![
        answered("/users/@me", 200, "{}"),
        answered("/channels/1566200000000000100", 200, "{}"),
        answered("/users/@me", 200, "{}"),
        answered("/channels/1566200000000000101", 200, "{}"),
        answered(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        ),
        answered("/channels/1566200000000000101/messages", 403, "{}"),
    ];
    let again = setup(&CONFIG.replace(
        "[templates.release]",
        "[[routes]]\nid = \"again\"\nsources = [\"cli\"]\ndestination = \"discord\"\nchannel = \"1566200000000000101\"\ntemplate = \"release\"\n[templates.release]",
    ));
    let run = herald(&again, &world, &["doctor", "--online", "--post"]);
    assert_eq!(run.code, STOPPED, "{}", run.out);
    assert!(
        run.out.contains(
            "posting a test message on the route again, which routes[1] asks for, cannot be served"
        ),
        "{}",
        run.out
    );
    assert!(
        run.out
            .contains("A test message was posted on the route releases (post) as message 1, its destination answering no link."),
        "{}",
        run.out
    );
}

#[test]
fn online_doctor_says_where_the_store_does_not_keep_an_app_s_tokens() {
    let config = CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\napp = \"herald\"\n",
    ) + "[github_apps.herald]\nclient_id = \"Iv23liABCDEF\"\nprivate_key = { secret = \"HERALD_APP_KEY\" }\nstore_token = true\n";
    let mut kept = setup(&config);
    kept.vars
        .insert("HERALD_APP_KEY".to_owned(), super::activitypub::pkcs8());
    let world = World::default();
    {
        let mut state = world.state.lock().unwrap();
        state.branch.0.state().holds = Holds::Branch;
        state.forge.insert(
            "/repos/cli/cli/installation".to_owned(),
            (200, r#"{"id":42}"#.to_owned()),
        );
        state.forge.insert(
            "/app/installations/42/access_tokens".to_owned(),
            (
                201,
                r#"{"token":"ghs_minted","expires_at":"2099-01-01T00:00:00Z"}"#.to_owned(),
            ),
        );
    }
    let gap = "keeping the GitHub App herald's installation tokens, which github_apps.herald.store_token asks for, cannot be served";
    world.state.lock().unwrap().failing = Some(lunarlight_http::Method::Put);
    let refused = herald(&kept, &world, &["doctor", "--online"]);
    assert_eq!(refused.code, STOPPED, "{}", refused.out);
    assert!(
        refused
            .out
            .contains(&format!("{gap}: the git-branch store refused it: ")),
        "{}",
        refused.out
    );
    assert!(!refused.out.contains("ghs_minted"), "{}", refused.out);
    world.state.lock().unwrap().failing = None;
    let healthy = herald(&kept, &world, &["doctor", "--online"]);
    assert!(!healthy.out.contains(gap), "{}", healthy.out);
    assert!(
        world
            .state
            .lock()
            .unwrap()
            .branch
            .0
            .files()
            .keys()
            .any(|file| file.starts_with("_tokens/"))
    );
    kept.vars.remove("HERALD_STORE_KEY");
    let unopened = herald(&kept, &world, &["doctor", "--online"]);
    assert!(
        unopened.out.contains("No installation token is kept, as "),
        "{}",
        unopened.out
    );
    let mut unkept = setup(&config.replace("store_token = true", "store_token = false"));
    unkept.vars = kept.vars.clone();
    let memory = herald(&unkept, &world, &["doctor", "--online"]);
    assert!(
        !memory.out.contains("No installation token is kept"),
        "{}",
        memory.out
    );
}

#[test]
fn doctor_names_each_signed_peer_and_the_keys_it_handed_over_to() {
    use super::peers::handed::{held, kept, signed};
    use super::peers::{NEWER, OLDER};
    let mut setup = setup(&format!("{CONFIG}{}", signed()));
    let world = World::default();
    world.state.lock().unwrap().branch.0.state().holds = Holds::Branch;
    let offline = herald(&setup, &world, &["doctor"]);
    assert!(
        offline
            .out
            .contains("peers.org: rotation = \"signed\" takes a key set the peer proves"),
        "{}",
        offline.out
    );
    let quiet = herald(&setup, &world, &["doctor", "--online"]);
    assert!(!quiet.out.contains("handed over to z6Mk"), "{}", quiet.out);
    kept(&setup, &world, held(OLDER, &[NEWER, OLDER]));
    let drifted = herald(&setup, &world, &["doctor", "--online"]);
    assert!(
        drifted.out.contains("peers.org: the peer handed over to z6Mk")
            && drifted.out.contains("under sequence 4, which herald.toml does not pin; herald peer add https://herald.peer.example --name org --update pins them."),
        "{}",
        drifted.out
    );
    world.state.lock().unwrap().failing = Some(lunarlight_http::Method::Get);
    let unread = herald(&setup, &world, &["doctor", "--online"]);
    assert!(
        unread.out.contains(
            "reading the key set the peer org handed over to, which peers.org.rotation asks for, cannot be served"
        ),
        "{}",
        unread.out
    );
    world.state.lock().unwrap().failing = None;
    setup.vars.remove("HERALD_STORE_KEY");
    let unopened = herald(&setup, &world, &["doctor", "--online"]);
    assert!(
        unopened.out.contains("No peer's key set is read, as "),
        "{}",
        unopened.out
    );
}

#[test]
fn online_doctor_names_the_permission_a_channel_withholds_from_the_bot_s_role() {
    let world = World::default();
    let guild = "1566200000000000900";
    let channel = json!({
        "id": "1566200000000000100",
        "type": 5,
        "guild_id": guild,
        "permission_overwrites": [
            { "id": guild, "type": 0, "allow": "0", "deny": (1u64 << 11).to_string() },
            { "id": "1566200000000000902", "type": 0, "allow": (1u64 << 11).to_string(), "deny": "0" },
        ],
    });
    let server = json!({
        "id": guild,
        "owner_id": "1",
        "roles": [
            { "id": guild, "name": "@everyone", "permissions": (1u64 << 10).to_string(), "position": 0, "mentionable": false, "managed": false },
            { "id": "1566200000000000901", "name": "Herald", "permissions": (1u64 << 11).to_string(), "position": 0, "mentionable": false, "managed": false },
            { "id": "1566200000000000902", "name": "Satellites", "permissions": "0", "position": 0, "mentionable": false, "managed": false },
        ],
    });
    discord(
        &world,
        &[
            ("/users/@me", 200, r#"{"id":"1566200000000000999"}"#),
            ("/channels/1566200000000000100", 200, &channel.to_string()),
            (&format!("/guilds/{guild}"), 200, &server.to_string()),
            (
                &format!("/guilds/{guild}/members/1566200000000000999"),
                200,
                r#"{"roles":["1566200000000000901"]}"#,
            ),
            (
                &format!("/guilds/{guild}/onboarding"),
                200,
                r#"{"guild_id":"1566200000000000900","enabled":false,"default_channel_ids":[],"prompts":[]}"#,
            ),
        ],
    );
    let run = herald(&setup(CONFIG), &world, &["doctor", "--online"]);
    assert_eq!(run.code, STOPPED, "{}", run.out);
    assert!(
        run.out.contains("announcing on the route releases, which routes[0].channel asks for, cannot be served: the bot lacks Send Messages in the channel, so herald cannot post each announcement; give the bot's role Send Messages there"),
        "{}",
        run.out
    );
}

#[test]
fn doctor_names_a_region_no_request_can_be_signed_for_as_a_mistake() {
    let world = World::default();
    let unsigned = setup(&CONFIG.replace(
        "kind = \"git-branch\"",
        "kind = \"dynamodb\"\nregion = \"eu west\"",
    ));
    let run = herald(&unsigned, &world, &["doctor", "--format", "json"]);
    assert_eq!(run.code, MISTAKEN, "{}", run.err);
    let report = reported(&run);
    assert!(
        report["mistakes"].as_array().is_some_and(|mistakes| {
            mistakes.iter().any(|mistake| {
                let told = mistake.to_string();
                told.contains("store.region") && told.contains("it is no AWS region")
            })
        }),
        "{report}"
    );
}
