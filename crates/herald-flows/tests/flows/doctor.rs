use herald_config::load;
use herald_flows::{
    Cadence, Egress, Findings, Gap, Here, Layer, Memory, Rounds, Smtp, Tier, Upgrade, Wake, doctor,
    unserved,
};

use crate::harness::*;

fn layer(stores: &[&'static str]) -> Layer {
    Layer {
        name: "actions",
        tier: Tier::Actions,
        stores: stores.to_vec(),
        runs: Vec::new(),
        endpoint: false,
        sessions: false,
        egress: Egress::Checked,
        rounds: Rounds::Workflow,
        round_secrets: &[],
        keyring: Memory::PerRequest,
        peers: false,
        steps: false,
        wakes: Wake::Rounds,
        smtp: Smtp::Open,
        upgrade: Upgrade::Known,
    }
}

/// The start of the note every run on the git-branch store gets.
const LISTED: &str = "Each kind of record is one directory on the branch";

/// What doctor finds of `config` on `layer` alone, but for the git-branch
/// store's own note.
fn doctored(config: &herald_config::Config, layer: &Layer) -> Findings {
    let mut findings = doctor(config, layer, std::slice::from_ref(layer), &Here::default());
    findings.notes.retain(|note| !note.starts_with(LISTED));
    findings
}

const STORES: [&str; 2] = ["git-branch", "markers"];
const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn sealed(store: &str) -> &'static str {
    if store == "markers" {
        ""
    } else {
        "key = { secret = \"HERALD_STORE_KEY\" }\n"
    }
}

fn on(store: &str, extra: &str) -> herald_config::Config {
    let mut config = config(extra);
    config.store = load(
        "herald.toml",
        &format!(
            "version = 1\n[store]\nkind = \"{store}\"\n{}",
            sealed(store)
        ),
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
    .store;
    config
}

fn keys(gaps: &[Gap]) -> Vec<&str> {
    gaps.iter().map(|gap| gap.key.as_str()).collect()
}

#[test]
fn a_config_on_a_store_that_keeps_records_has_no_gaps_and_notes_a_derived_marker_key() {
    let branch = on("git-branch", "");
    let noted = doctor(&branch, &layer(&STORES), &[], &Here::default()).notes;
    assert!(noted[1].starts_with(LISTED), "{noted:?}");
    let findings = doctored(&branch, &layer(&STORES));
    assert_eq!(findings.gaps, []);
    assert_eq!(findings.notes.len(), 1);
    assert!(findings.notes[0].contains("Rotating that credential forgets every earlier marker"));
    let keyed = on(
        "git-branch",
        "[markers]\nkey = { secret = \"HERALD_MARKER_SECRET\" }\n",
    );
    assert_eq!(
        doctored(&keyed, &layer(&STORES)).notes,
        Vec::<String>::new()
    );
}

#[test]
fn the_actions_cache_and_repository_variables_note_what_they_cannot_hold() {
    const ALL: [&str; 4] = ["git-branch", "markers", "actions-cache", "repo-variables"];
    let cache = doctored(&on("actions-cache", ""), &layer(&ALL));
    assert_eq!(cache.gaps, []);
    assert!(cache.notes[1].starts_with("The Actions cache keeps records apart for each ref"));
    let mut variables = on("git-branch", "");
    variables.store = load(
        "herald.toml",
        "version = 1\n[store]\nkind = \"repo-variables\"\ntoken = { secret = \"T\" }\nkey = { secret = \"K\" }\n",
        &|_| Err(String::new()), &crate::harness::kinds(),
    )
    .unwrap()
    .store;
    let noted = doctored(&variables, &layer(&ALL));
    assert!(noted.notes[1].starts_with("Each record is a repository variable"));
    let filed = doctored(&on("sqlite", ""), &layer(&ALL));
    assert_eq!(
        filed.notes[1],
        "Every record is kept in one SQLite file, so run herald where that file outlives the run: a CI runner's disk is gone when its job ends."
    );
}

#[test]
fn a_store_this_herald_does_not_serve_is_a_gap() {
    let findings = doctored(&on("sqlite", ""), &layer(&STORES));
    assert_eq!(
        findings.gaps,
        [Gap {
            feature: "keeping records in sqlite".to_owned(),
            key: "store.kind".to_owned(),
            why: unserved(&STORES, "store"),
            first_layer: None,
        }]
    );
    assert_eq!(
        unserved(&STORES, "store"),
        "this herald keeps records in git-branch or markers; set [store] kind to one of them"
    );
    assert_eq!(
        unserved(&["a", "b", "c"], "store"),
        "this herald keeps records in a, b or c; set [store] kind to one of them"
    );
    assert_eq!(
        unserved(&["a"], "store"),
        "this herald keeps records in a; set [store] kind to one of them"
    );
}

#[test]
fn the_markers_store_names_the_pins_cursors_and_read_backs_it_lacks() {
    let mut config = on("markers", "");
    config.routes[0].route.delivery.pin = Some(herald_core::Pinning::Store);
    let findings = doctored(&config, &layer(&STORES));
    assert_eq!(keys(&findings.gaps), ["routes[0].pin"]);
    assert!(findings.notes[1].starts_with("`herald poll` stops on the markers store"));
    assert!(findings.notes[2].starts_with("The markers store has no compare-and-set"));
    let mut scheduled = on("markers", "[schedule]\npoll = \"1h\"\n");
    scheduled.sources.clear();
    let polled = doctored(&scheduled, &layer(&STORES));
    assert_eq!(keys(&polled.gaps), ["schedule.poll"]);
    assert_eq!(
        polled.gaps[0].why,
        "the markers store keeps no cursors; choose a store that does"
    );
    let sourced = doctored(&on("markers", ""), &layer(&STORES));
    assert_eq!(sourced.notes.len(), 3);
    let mut bare = on("markers", "");
    bare.sources.clear();
    assert_eq!(doctored(&bare, &layer(&STORES)).notes.len(), 2);
    config.routes[0].route.delivery.pin = Some(herald_core::Pinning::Markers);
    config.routes[0].profile = herald_dest_discord::profile(true, true);
    let forum = doctored(&config, &layer(&STORES));
    assert_eq!(keys(&forum.gaps), ["routes[0].destination"]);
    assert!(
        forum.gaps[0]
            .why
            .contains("a forum's posts are not read back")
    );
    let mut hooked = on("markers", "");
    if let Some(destination) = hooked.destinations.values_mut().next()
        && let Some(mut options) = destination
            .of::<herald_dest_discord::DestinationOptions>()
            .cloned()
    {
        options.webhook = options.token.take();
        *destination = herald_config::Destination::new(options);
    }
    hooked.routes[0].route.delivery.pin = None;
    hooked.routes[0].route.delivery.crosspost = false;
    hooked.routes[0].route.delivery.thread = None;
    hooked.routes[0].profile = herald_dest_discord::profile(false, false);
    let webhook = doctored(&hooked, &layer(&STORES));
    assert!(
        webhook.gaps[0]
            .why
            .contains("a webhook cannot read back its posts")
    );
    assert_eq!(webhook.gaps[0].feature, "sending each announcement once");
    let mut tagged = on("markers", "");
    for prefer in [None, Some(herald_core::Prefer::First)] {
        if let Some(source) = tagged.sources.values_mut().next()
            && let Some(mut forged) = source.of::<herald_sources_forge::ForgeSource>().cloned()
        {
            forged.options.signals =
                Some(vec![herald_core::Signal::Release, herald_core::Signal::Tag]);
            forged.options.prefer = prefer;
            *source = herald_config::Source::new(forged);
        }
        let held = doctored(&tagged, &layer(&STORES));
        let gaps: Vec<&str> = held
            .gaps
            .iter()
            .filter(|gap| gap.feature == "holding a tag for its Release")
            .map(|gap| gap.key.as_str())
            .collect();
        let expected: &[&str] = if prefer.is_none() {
            &["sources.gate.prefer"]
        } else {
            &[]
        };
        assert_eq!(gaps, expected);
    }
    let mut federated = on("markers", "");
    let published = |config: &herald_config::Config| {
        doctored(config, &layer(&STORES))
            .gaps
            .into_iter()
            .filter(|gap| gap.feature == "raising the key set's sequence with each new set")
            .map(|gap| gap.key)
            .collect::<Vec<_>>()
    };
    assert_eq!(published(&federated), Vec::<String>::new());
    federated.federation.keys = vec![herald_core::SecretRef {
        secret: "HERALD_KEY".to_owned(),
    }];
    assert_eq!(published(&federated), ["federation.keys"]);
}

#[test]
fn a_route_taking_docker_hub_tags_without_versions_is_noted() {
    let text = |versions: &str| {
        format!(
            "version = 1\n[store]\nkind = \"git-branch\"\nkey = {{ secret = \"S\" }}\n[markers]\nkey = {{ secret = \"K\" }}\n[destinations.discord]\nkind = \"discord\"\ntoken = {{ secret = \"T\" }}\n[sources.caddy]\nkind = \"docker-hub\"\npackage = \"caddy\"\n[[routes]]\nid = \"images\"\nsources = [\"caddy\"]\ndestination = \"discord\"\nchannel = \"1566200000000000100\"\ntemplate = \"t\"\n{versions}\n[templates.t]\ntitle = \"{{{{ event.attributes.version }}}}\"\nbody = \"\"\n"
        )
    };
    let loaded = |versions: &str| {
        load(
            "herald.toml",
            &text(versions),
            &|_| Err(String::new()),
            &crate::harness::kinds(),
        )
        .unwrap()
    };
    let noted = doctored(&loaded(""), &layer(&STORES));
    assert_eq!(
        noted.notes,
        [
            "The route images takes caddy's tags with no versions pattern, so a tag that moves, such as latest, is announced the first time it is pushed. Set versions = \"*.*.*\" on the route to leave such tags out."
        ]
    );
    assert_eq!(
        doctored(&loaded("versions = \"*.*.*\""), &layer(&STORES)).notes,
        Vec::<String>::new()
    );
}

#[test]
fn an_oci_source_whose_store_chose_its_most_tags_is_noted() {
    let text = |bound: &str| {
        format!(
            "version = 1\n[store]\nkind = \"git-branch\"\nkey = {{ secret = \"S\" }}\n[markers]\nkey = {{ secret = \"K\" }}\n[destinations.discord]\nkind = \"discord\"\ntoken = {{ secret = \"T\" }}\n[sources.app]\nkind = \"oci\"\nregistry = \"https://registry.example\"\nrepository = \"acme/app\"\n{bound}\n[[routes]]\nid = \"images\"\nsources = [\"app\"]\ndestination = \"discord\"\nchannel = \"1566200000000000100\"\ntemplate = \"t\"\n[templates.t]\ntitle = \"{{{{ event.attributes.version }}}}\"\nbody = \"\"\n"
        )
    };
    let loaded = |bound: &str| {
        load(
            "herald.toml",
            &text(bound),
            &|_| Err(String::new()),
            &crate::harness::kinds(),
        )
        .unwrap()
    };
    let each = "registry.example/acme/app/".len() + 128 + 5;
    assert_eq!(
        doctored(&loaded(""), &layer(&STORES)).notes,
        [format!(
            "The source app's most_tags is {}, the most the git-branch store keeps in a record, as its options set none; set it to choose, or give a store that keeps more.",
            (1_000_000 - 4_096) / each
        )]
    );
    assert_eq!(
        doctored(&loaded("most_tags = 100"), &layer(&STORES)).notes,
        Vec::<String>::new()
    );
}

fn interacting(discord: &str, slack: &str, matrix: &str) -> herald_config::Config {
    let text = format!(
        r#"version = 1
[store]
kind = "git-branch"
key = {{ secret = "HERALD_STORE_KEY" }}
[destinations.discord]
kind = "discord"
token = {{ secret = "T" }}
[destinations.discord.interactions]
application = "123456789012345678"
key = "{KEY}"
via = "{discord}"
[destinations.slack]
kind = "slack"
token = {{ secret = "T" }}
[destinations.slack.interactions]
signing = {{ secret = "S" }}
app = {{ secret = "A" }}
via = "{slack}"
[destinations.matrix]
kind = "matrix"
homeserver = "https://matrix.example"
token = {{ secret = "T" }}
[destinations.matrix.interactions]
homeserver_token = {{ secret = "H" }}
appservice_token = {{ secret = "A" }}
via = "{matrix}"
[destinations.fedi]
kind = "mastodon"
server = "https://social.example"
token = {{ secret = "T" }}
[destinations.quiet]
kind = "discord"
token = {{ secret = "T" }}
[destinations.hushed]
kind = "slack"
token = {{ secret = "T" }}
[destinations.still]
kind = "matrix"
homeserver = "https://matrix.example"
token = {{ secret = "T" }}
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn gap_keys(findings: &herald_flows::Findings) -> Vec<String> {
    findings.gaps.iter().map(|gap| gap.key.clone()).collect()
}

/// The layers a test ranks gaps against: none with an endpoint, two
/// serverless ones of which one holds sessions, and one of its own.
fn ranked(stores: &[&'static str]) -> [Layer; 4] {
    let actions = layer(stores);
    let lambda = Layer {
        name: "lambda",
        tier: Tier::Serverless,
        endpoint: true,
        ..actions.clone()
    };
    let worker = Layer {
        name: "worker",
        sessions: true,
        ..lambda.clone()
    };
    let server = Layer {
        name: "server",
        tier: Tier::Container,
        endpoint: true,
        sessions: true,
        rounds: Rounds::Scheduled,
        keyring: Memory::Lasting,
        peers: true,
        steps: true,
        wakes: Wake::Work,
        ..actions.clone()
    };
    [actions, lambda, worker, server]
}

#[test]
fn commands_posted_to_herald_need_an_endpoint_and_sessions_need_a_layer_that_holds_them() {
    let layers = ranked(&STORES);
    let [actions, lambda, worker, server] = layers.clone();
    let on = |config: &herald_config::Config, layer: &Layer| {
        doctor(config, layer, &layers, &Here::default())
    };
    let posted = interacting("http", "http", "appservice");
    let unserved = on(&posted, &actions);
    assert_eq!(
        gap_keys(&unserved),
        [
            "destinations.discord.interactions.via",
            "destinations.matrix.interactions.via",
            "destinations.slack.interactions.via",
        ]
    );
    assert_eq!(unserved.gaps[0].feature, "the interactions Discord posts");
    assert_eq!(
        unserved.gaps[0].why,
        "they are posted to herald's endpoint, which this layer has none of; run herald where it serves one, or carry them over the gateway with via = \"gateway\" on the worker or server layer"
    );
    assert_eq!(unserved.gaps[0].first_layer, Some(Tier::Serverless));
    assert_eq!(
        unserved.gaps[1].feature,
        "the transactions the homeserver pushes"
    );
    assert_eq!(unserved.gaps[2].feature, "the commands Slack posts");
    assert_eq!(
        doctored(&posted, &actions).gaps[0].why,
        "they are posted to herald's endpoint, which this layer has none of; run herald where it serves one"
    );
    for layer in [&lambda, &worker, &server] {
        assert_eq!(gap_keys(&on(&posted, layer)), Vec::<String>::new());
    }
    let held = interacting("gateway", "socket", "sync");
    let gaps = on(&held, &lambda).gaps;
    assert_eq!(gaps.len(), 3);
    assert_eq!(gaps[0].feature, "a session carrying commands");
    assert_eq!(
        gaps[0].why,
        "a session is held open only on the worker or server layer; run herald there, or have the commands posted to herald's endpoint"
    );
    assert_eq!(gaps[0].first_layer, Some(Tier::Serverless));
    assert_eq!(
        doctored(&held, &lambda).gaps[0].why,
        "no layer holds a session open; have the commands posted to herald's endpoint"
    );
    assert_eq!(gap_keys(&on(&held, &worker)), Vec::<String>::new());
    assert_eq!(gap_keys(&on(&held, &server)), Vec::<String>::new());
}

#[test]
fn a_queue_herald_server_steps_is_a_gap_on_every_layer_that_does_not_run_it() {
    let config = config(
        r#"[merge_queues.served]
source = "gate"
branch = "main"
method = "squash"
applied_by = "server"
write = { token = { secret = "HERALD_MERGE" } }
[merge_queues.commanded]
source = "gate"
branch = "next"
method = "squash"
write = { token = { secret = "HERALD_MERGE" } }
"#,
    );
    let layers = ranked(&STORES);
    let [actions, lambda, _, server] = layers.clone();
    let steps = |layer: &Layer, layers: &[Layer]| {
        doctor(&config, layer, layers, &Here::default())
            .gaps
            .into_iter()
            .filter(|gap| gap.key.ends_with(".applied_by"))
            .collect::<Vec<Gap>>()
    };
    let gaps = steps(&lambda, &layers);
    assert_eq!(keys(&gaps), ["merge_queues.served.applied_by"]);
    assert_eq!(gaps[0].feature, "the merge queue \"served\"");
    assert_eq!(
        gaps[0].why,
        "applied_by = \"server\" leaves its steps to the host serving herald's endpoint, and herald on the lambda layer has no timer to pause between reads of a head it updated, so no step is ever taken here; run herald on the server layer, or give applied_by = \"command\" and run herald merge-queue --apply on a schedule"
    );
    assert_eq!(
        steps(&actions, std::slice::from_ref(&actions))[0].why,
        "applied_by = \"server\" leaves its steps to the host serving herald's endpoint, and herald on the actions layer has no timer to pause between reads of a head it updated, so no step is ever taken here; give applied_by = \"command\" and run herald merge-queue --apply on a schedule"
    );
    assert_eq!(keys(&steps(&server, &layers)), Vec::<&str>::new());
}

#[test]
fn each_layer_says_what_asks_for_its_merge_rounds_and_what_wakes_a_queue_it_serves() {
    let config = config(
        r#"[merge_queues.served]
source = "gate"
branch = "main"
method = "squash"
applied_by = "server"
write = { token = { secret = "HERALD_MERGE" } }
[merge_queues.rounded]
source = "gate"
branch = "next"
method = "squash"
applied_by = "rounds"
write = { token = { secret = "HERALD_MERGE" } }
"#,
    );
    let said = |layer: &Layer| {
        let found = doctor(
            &config,
            layer,
            std::slice::from_ref(layer),
            &Here::default(),
        );
        let notes: Vec<String> = found
            .notes
            .into_iter()
            .filter(|note| note.starts_with("The merge queue"))
            .collect();
        let gaps: Vec<String> = found
            .gaps
            .into_iter()
            .filter(|gap| gap.key.ends_with(".applied_by"))
            .map(|gap| gap.why)
            .collect();
        (notes, gaps)
    };
    let actions = layer(&STORES);
    let lambda = Layer {
        name: "lambda",
        tier: Tier::Serverless,
        endpoint: true,
        steps: true,
        rounds: Rounds::Platform(Cadence {
            by: "the schedule",
            poll: jiff::SignedDuration::from_mins(5),
            housekeep: jiff::SignedDuration::from_hours(1),
        }),
        wakes: Wake::Invoked,
        ..actions.clone()
    };
    let (notes, gaps) = said(&lambda);
    assert_eq!(gaps, Vec::<String>::new());
    assert_eq!(
        notes,
        [
            "The merge queue rounded on the lambda layer: its steps are taken in each merge round, after each poll the schedule asks for, every 5m.",
            "The merge queue served on the lambda layer: its steps are taken in each merge round, after each poll the schedule asks for, every 5m, and as each webhook of its source wakes it, in the event invocation the function hands itself."
        ]
    );
    let worker = Layer {
        name: "worker",
        rounds: Rounds::Asked,
        wakes: Wake::Alarm,
        ..lambda
    };
    let (notes, _) = said(&worker);
    assert_eq!(
        notes[1],
        format!(
            "The merge queue served on the worker layer: its steps are taken in each merge round, as POST /herald/round/poll or /herald/round/merge asks for one, carrying {}, and as each webhook of its source wakes it, in a Durable Object's alarm, which runs one at a time.",
            herald_flows::ROUND_SECRET
        )
    );
    let unserving = Layer {
        name: "box",
        steps: true,
        ..actions.clone()
    };
    assert_eq!(
        said(&unserving).1,
        [
            "applied_by = \"server\" leaves its steps to the host serving herald's endpoint, and the box layer serves none, so no step is ever taken here; give applied_by = \"command\" and run herald merge-queue --apply on a schedule"
        ]
    );
    assert_eq!(
        said(&actions).1,
        [
            "applied_by = \"rounds\" leaves its steps to merge rounds, and herald on the actions layer has no timer to pause between reads of a head it updated, so no step is ever taken here; give applied_by = \"command\" and run herald merge-queue --apply on a schedule",
            "applied_by = \"server\" leaves its steps to the host serving herald's endpoint, and herald on the actions layer has no timer to pause between reads of a head it updated, so no step is ever taken here; give applied_by = \"command\" and run herald merge-queue --apply on a schedule"
        ]
    );
}

/// A change to a config that sets one bound above its default.
type Loosening = fn(&mut herald_config::Config);

#[test]
fn a_store_s_own_settings_above_their_default_are_noted_by_their_key() {
    let mut config = config("");
    config.store = load(
        "herald.toml",
        "version = 1\n[store]\nkind = \"repo-variables\"\ntoken = { secret = \"T\" }\nkey = { secret = \"K\" }\nlock_lease = \"20m\"\nlock_patience = 11\n",
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
    .store;
    let notes = doctored(&config, &layer(&STORES)).notes;
    for key in ["store.lock_lease", "store.lock_patience"] {
        assert!(
            notes
                .iter()
                .any(|note| note.starts_with(&format!("{key} is set above its default, so "))),
            "{key}: {notes:?}"
        );
    }
}

#[test]
fn each_bound_set_above_its_default_is_noted_by_its_key() {
    let keyed = || {
        on(
            "git-branch",
            "[markers]\nkey = { secret = \"HERALD_MARKER_SECRET\" }\n",
        )
    };
    let loosen: [(&str, Loosening); 10] = [
        ("server.body", |config| config.server.body += 1),
        ("server.inbound.replay_window", |config| {
            config.server.inbound.replay_window += jiff::SignedDuration::from_secs(1);
        }),
        ("server.inbound.signatures", |config| {
            config.server.inbound.signatures += 1;
        }),
        ("server.inbound.covered", |config| {
            config.server.inbound.covered += 1;
        }),
        ("server.keys.document", |config| {
            config.server.inbound.document += 1;
        }),
        ("http.body", |config| config.http.body += 1),
        ("render.fuel", |config| config.render.fuel += 1),
        ("render.recursion", |config| config.render.recursion += 1),
        ("render.output", |config| config.render.output += 1),
        ("store.attempts", |config| {
            config.attempts = herald_core::Attempts::new(4).unwrap();
        }),
    ];
    for (key, loosened) in loosen {
        let mut config = keyed();
        loosened(&mut config);
        let notes = doctored(&config, &layer(&STORES)).notes;
        assert_eq!(notes.len(), 1, "{key}: {notes:?}");
        assert!(
            notes[0].starts_with(&format!("{key} is set above its default, so ")),
            "{notes:?}"
        );
    }
    let mut tightened = keyed();
    tightened.server.inbound.replay_window = jiff::SignedDuration::from_mins(1);
    tightened.render.output = 1024;
    assert_eq!(
        doctored(&tightened, &layer(&STORES)).notes,
        Vec::<String>::new()
    );
}

#[test]
fn a_route_taking_private_repositories_to_a_public_place_is_named_where_doctor_warns() {
    let unlisted = |extra: &str| {
        crate::owner::owned_in(extra, |options| {
            options.visibility = Some(vec![
                herald_core::Visibility::Public,
                herald_core::Visibility::Private,
            ]);
        })
    };
    let said = "The route releases takes gate's private or internal repositories to a place not declared private, as [doctor] private_to_public = \"warn\" lets it.".to_owned();
    let actions = layer(&["sqlite"]);
    let named = |config: &herald_config::Config| doctored(config, &actions).notes.contains(&said);
    assert!(named(&unlisted("\n[doctor]\nprivate_to_public = \"warn\"")));
    assert!(!named(&unlisted(
        "\n[doctor]\nprivate_to_public = \"allow\""
    )));
    assert!(!named(&unlisted("")));
    assert!(!named(&crate::owner::owning(
        crate::harness::private_config("\n[doctor]\nprivate_to_public = \"warn\""),
        |options| {
            options.visibility = Some(vec![
                herald_core::Visibility::Public,
                herald_core::Visibility::Private,
            ]);
        }
    )));
    assert!(!named(&crate::owner::owned_in(
        "\n[doctor]\nprivate_to_public = \"warn\"",
        |_| {}
    )));
}

#[test]
fn a_route_taking_a_private_kind_without_saying_where_it_goes_is_named_where_doctor_warns() {
    let said = "The route releases takes alert events, which belong in private places, and says nothing of whether its place is private, as [doctor] private_kinds = \"warn\" lets it.".to_owned();
    let actions = layer(&["sqlite"]);
    let config = |guard: herald_config::Guard, unstated: Vec<herald_core::Kind>| {
        let mut config = crate::owner::owned_in("", |_| {});
        config.doctor.private_kinds = guard;
        config.routes[0].unstated = unstated;
        config
    };
    let named = |config: &herald_config::Config| doctored(config, &actions).notes.contains(&said);
    assert!(named(&config(
        herald_config::Guard::Warn,
        vec![herald_core::Kind::ALERT]
    )));
    assert!(!named(&config(
        herald_config::Guard::Allow,
        vec![herald_core::Kind::ALERT]
    )));
    assert!(!named(&config(herald_config::Guard::Warn, Vec::new())));
}

/// The grouping config, its store `store`.
fn grouped_on(store: &str, group: &str) -> herald_config::Config {
    let mut config = crate::grouping::grouped(group, "");
    config.store = on(store, "").store;
    config
}

#[test]
fn a_group_on_the_markers_store_is_a_gap_and_one_its_records_crowd_is_noted() {
    let marked = doctored(&grouped_on("markers", ""), &layer(&STORES));
    let gap = marked
        .gaps
        .iter()
        .find(|gap| gap.feature == "grouping a route's announcements")
        .unwrap();
    assert_eq!(gap.key, "routes[0].group");
    assert!(gap.why.contains("the markers store keeps no held events"));
    let crowded = |store: &'static str, group: &str| -> Vec<String> {
        doctored(&grouped_on(store, group), &layer(&[store]))
            .notes
            .into_iter()
            .filter(|note| note.contains("members with long notes"))
            .collect()
    };
    assert_eq!(
        crowded("deno-kv", ""),
        [
            "The route train groups up to 25 members, and the deno-kv store keeps at most 65536 bytes in a record, room for about 8 members with long notes; each member past what a record holds is announced alone."
        ]
    );
    assert_eq!(crowded("deno-kv", ", most = 8"), Vec::<String>::new());
    assert_eq!(crowded("deno-kv", ", most = 9").len(), 1);
    assert_eq!(crowded("git-branch", ", most = 100"), Vec::<String>::new());
    assert_eq!(crowded("sqlite", ""), Vec::<String>::new());
}

#[test]
fn an_activity_record_a_store_s_records_hold_less_of_is_noted() {
    let active = |store: &'static str, most: Option<usize>| -> Vec<String> {
        let mut config = on(store, "");
        if let Some(most) = most {
            config.retention.activity = Some(herald_core::ActivityBounds {
                most,
                ..herald_core::ActivityBounds::default()
            });
        }
        doctored(&config, &layer(&[store]))
            .notes
            .into_iter()
            .filter(|note| note.starts_with("[store] activity"))
            .collect()
    };
    assert_eq!(
        active("deno-kv", None),
        [
            "[store] activity keeps up to 2000 entries a day, and the deno-kv store keeps at most 65536 bytes in a record, room for about 168 entries; each entry past what a day's record holds is counted, not kept."
        ]
    );
    assert_eq!(active("deno-kv", Some(168)), Vec::<String>::new());
    assert_eq!(active("deno-kv", Some(169)).len(), 1);
    assert_eq!(active("git-branch", None), Vec::<String>::new());
    assert_eq!(active("sqlite", Some(10_000)), Vec::<String>::new());
    let mut off = on("deno-kv", "");
    off.retention.activity = None;
    assert!(
        !doctored(&off, &layer(&["deno-kv"]))
            .notes
            .iter()
            .any(|note| note.starts_with("[store] activity"))
    );
}

#[test]
fn a_route_that_withdraws_on_the_markers_store_is_a_gap_and_one_that_cannot_delete_is_noted() {
    let mut marked = crate::withdraw::withdrawing("delete", "");
    marked.store = on("markers", "").store;
    let gaps = doctored(&marked, &layer(&STORES)).gaps;
    let gap = gaps
        .iter()
        .find(|gap| gap.feature == "withdrawing a deleted release's posts")
        .unwrap();
    assert_eq!(gap.key, "routes[0].withdraw");
    assert!(gap.why.contains("set withdraw = \"keep\""), "{}", gap.why);
    let mut kept = crate::withdraw::withdrawing("keep", "");
    kept.store = on("markers", "").store;
    assert!(
        !doctored(&kept, &layer(&STORES))
            .gaps
            .iter()
            .any(|gap| gap.feature == "withdrawing a deleted release's posts")
    );
    let hooked = |withdraw: &str| {
        let text = format!(
            "version = 1\n[store]\nkind = \"sqlite\"\n[destinations.hook]\nkind = \"slack\"\nwebhook = {{ secret = \"W\" }}\n[sources.gate]\nkind = \"github\"\nrepository = \"o/r\"\n[[routes]]\nid = \"hooked\"\nsources = [\"gate\"]\ndestination = \"hook\"\ntemplate = \"t\"\nwithdraw = \"{withdraw}\"\n[templates.t]\ntitle = \"t\"\nbody = \"b\"\n"
        );
        let config = load(
            "herald.toml",
            &text,
            &|_| Err(String::new()),
            &crate::harness::kinds(),
        )
        .unwrap();
        doctored(&config, &layer(&["sqlite"]))
            .notes
            .into_iter()
            .filter(|note| note.contains("deletes none"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        hooked("delete"),
        [
            "The route hooked keeps a deleted release's posts, as its destination deletes none; set withdraw = \"keep\" to say so."
        ]
    );
    assert_eq!(hooked("keep"), Vec::<String>::new());
    let deletes = doctored(
        &crate::withdraw::withdrawing("delete", ""),
        &layer(&["sqlite"]),
    );
    assert!(
        !deletes
            .notes
            .iter()
            .any(|note| note.contains("deletes none"))
    );
}

#[test]
fn the_markers_store_names_each_peer_whose_rotation_is_signed() {
    let mut peered = on("markers", "");
    let handing = |config: &herald_config::Config| {
        let found = doctored(config, &layer(&STORES));
        let gaps: Vec<String> = found
            .gaps
            .into_iter()
            .filter(|gap| gap.feature == "taking the key set a peer hands over to")
            .map(|gap| gap.key)
            .collect();
        let named = found
            .notes
            .iter()
            .any(|note| note.starts_with("peers.org: rotation = \"signed\""));
        (gaps, named)
    };
    let mut peer = herald_config::Peer {
        url: "https://herald.example".to_owned(),
        domain: "herald.example".to_owned(),
        keys: vec![[7; 32]],
        rotation: herald_config::Rotation::Manual,
        rate: herald_config::Peer::RATE,
        most: herald_config::Peer::MOST,
        hops: herald_config::Peer::HOPS,
        private: false,
        grants: std::collections::BTreeMap::new(),
    };
    peered.peers.insert("org".to_owned(), peer.clone());
    assert_eq!(handing(&peered), (Vec::new(), false));
    peer.rotation = herald_config::Rotation::Signed;
    peered.peers.insert("org".to_owned(), peer);
    assert_eq!(
        handing(&peered),
        (vec!["peers.org.rotation".to_owned()], true)
    );
}

#[test]
fn a_herald_source_fitted_to_the_store_names_what_was_lowered_with_its_pages() {
    let text = format!(
        "version = 1\n[store]\nkind = \"git-branch\"\nkey = {{ secret = \"HERALD_STORE_KEY\" }}\n[sources.up]\nkind = \"herald\"\nurl = \"https://herald.example/herald/v1/feeds/releases\"\nkeys = [\"{}\"]\n",
        herald_peers::multibase::ed25519_public(&[1; 32])
    );
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let findings = doctored(&config, &layer(&["git-branch"]));
    assert!(
        findings.notes.iter().any(|note| note.starts_with(
            "The source up's pages is 1, with tombstones and peer_share lowered to fit, the most the git-branch store keeps in a record"
        )),
        "{:?}",
        findings.notes
    );
}

mod merging;
mod off;
mod oidc;
mod quiet;
mod unfilled;

#[test]
fn doctor_says_what_each_destination_notes_of_itself() {
    let noted = |blind_copies: &str| {
        let text = format!(
            "version = 1\n[store]\nkind = \"sqlite\"\n[destinations.mail]\nkind = \"email\"\ntransport = \"gmail\"\nfrom = \"releases@example.org\"\nclient_id = \"c\"\nrefresh_token = {{ secret = \"R\" }}\n{blind_copies}[sources.gate]\nkind = \"github\"\nrepository = \"o/r\"\n[[routes]]\nid = \"mailed\"\nsources = [\"gate\"]\ndestination = \"mail\"\ntemplate = \"t\"\nto = \"team@example.org\"\n[templates.t]\ntitle = \"t\"\nbody = \"b\"\n"
        );
        let config = load(
            "herald.toml",
            &text,
            &|_| Err(String::new()),
            &crate::harness::kinds(),
        )
        .unwrap();
        doctored(&config, &layer(&["sqlite"]))
            .notes
            .into_iter()
            .filter(|note| note.starts_with("The destination mail "))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        noted("blind_copies = \"header\"\n"),
        [format!(
            "The destination mail {}.",
            herald_dest_email::HEADER_NOTE
        )]
    );
    assert_eq!(noted(""), Vec::<String>::new());
}

const MAILED: &str = "[destinations.mail]\nkind = \"email\"\ntransport = \"smtp\"\nfrom = \"herald@example.org\"\nhost = \"smtp.example.org\"\nport = 25\nusername = \"herald\"\npassword = { secret = \"SMTP_PASSWORD\" }\n";

/// What doctor finds of `config`'s destination `mail` on a layer whose
/// SMTP is `smtp`.
fn mailed(config: &herald_config::Config, smtp: Smtp) -> Findings {
    upgraded(config, smtp, Upgrade::Known)
}

/// What doctor finds of `config`'s destination `mail` on a layer whose
/// SMTP is `smtp` and whose upgrade in place is `upgrade`.
fn upgraded(config: &herald_config::Config, smtp: Smtp, upgrade: Upgrade) -> Findings {
    let mut findings = doctored(
        config,
        &Layer {
            smtp,
            upgrade,
            ..layer(&STORES)
        },
    );
    findings
        .gaps
        .retain(|gap| gap.key.starts_with("destinations.mail"));
    findings.notes.retain(|note| note.contains("by SMTP"));
    findings
}

#[test]
fn a_destination_sending_by_smtp_is_a_gap_where_its_layer_opens_no_connection_or_blocks_its_port() {
    let mailing = config(MAILED);
    let open = mailed(&mailing, Smtp::Open);
    assert_eq!((open.gaps.len(), open.notes.len()), (0, 0));
    let unoffered = mailed(&mailing, Smtp::Unoffered).gaps;
    assert_eq!(keys(&unoffered), ["destinations.mail.transport"]);
    assert_eq!(
        unoffered[0].why,
        "the actions layer opens no TCP connection; send through ses, mailgun, gmail, graph, postmark or resend, which every layer offers"
    );
    let blocks = Smtp::Blocks {
        ports: &[25],
        source: "https://example.org/ports",
    };
    let blocked = mailed(&mailing, blocks).gaps;
    assert_eq!(keys(&blocked), ["destinations.mail.port"]);
    assert_eq!(
        blocked[0].why,
        "the actions layer blocks port 25 (https://example.org/ports); send to the server's submission port, 465 or 587"
    );
    let submitted = config(&MAILED.replace("port = 25", "port = 587"));
    assert_eq!(keys(&mailed(&submitted, blocks).gaps), [] as [&str; 0]);
    assert_eq!(
        mailed(&mailing, Smtp::Undocumented).notes,
        [
            "The destination mail sends by SMTP to port 25, and the provider of the actions layer documents no port rule, so whether it reaches that port is known only once it sends; herald doctor --online connects to it."
        ]
    );
}

#[test]
fn a_destination_upgrading_in_place_is_noted_where_its_layer_s_upgrade_is_not_known() {
    let starttls = config(&MAILED.replace("port = 25", "tls = \"starttls\""));
    let unknown = Upgrade::Unknown("the platform does not say");
    assert_eq!(
        upgraded(&starttls, Smtp::Open, unknown).notes,
        [
            "The destination mail sends by SMTP over a connection upgraded to TLS in place (tls = \"starttls\") on the actions layer, where the platform does not say; tls = \"implicit\" (port 465), TLS from the first byte, leaves nothing to upgrade and is the one to use there where the server takes it."
        ]
    );
    let blocks = Smtp::Blocks {
        ports: &[25],
        source: "https://example.org/ports",
    };
    let blocked = upgraded(&starttls, blocks, unknown);
    assert_eq!((blocked.gaps.len(), blocked.notes.len()), (0, 1));
    assert_eq!(
        upgraded(&starttls, Smtp::Undocumented, unknown).notes.len(),
        2
    );
    let known = upgraded(&starttls, Smtp::Open, Upgrade::Known);
    assert_eq!((known.gaps.len(), known.notes.len()), (0, 0));
    let implicit = config(&MAILED.replace("port = 25", "tls = \"implicit\""));
    let secured = upgraded(&implicit, Smtp::Open, unknown);
    assert_eq!((secured.gaps.len(), secured.notes.len()), (0, 0));
    let unoffered = upgraded(&starttls, Smtp::Unoffered, unknown);
    assert_eq!(keys(&unoffered.gaps), ["destinations.mail.transport"]);
    assert_eq!(unoffered.notes, [] as [&str; 0]);
}

#[test]
fn a_status_page_through_a_proxy_is_a_gap_on_every_layer_herald_server_does_not_run_on() {
    let config = proxied_status("serve = true");
    let layers = ranked(&STORES);
    let [_, lambda, _, server] = layers.clone();
    let found = doctor(&config, &lambda, &layers, &Here::default());
    let gaps: Vec<&Gap> = found
        .gaps
        .iter()
        .filter(|gap| gap.key == "status.access")
        .collect();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0].feature,
        "the status page through an authenticating proxy"
    );
    assert_eq!(
        gaps[0].why,
        "access = \"proxy\" takes a viewer only from a request whose peer address [status.proxy] from names, and only herald server names one, which does not run on the lambda layer, so the page is refused here"
    );
    assert_eq!(gaps[0].first_layer, Some(server.tier));
    let hosted = doctor(&config, &server, &layers, &Here::default());
    assert!(hosted.gaps.iter().all(|gap| gap.key != "status.access"));
    let unserved = proxied_status("serve = false");
    let off = doctor(&unserved, &lambda, &layers, &Here::default());
    assert!(off.gaps.iter().all(|gap| gap.key != "status.access"));
}

#[test]
fn a_status_page_by_link_is_served_on_every_layer_and_a_gap_on_a_store_that_keeps_no_records() {
    let layers = ranked(&STORES);
    let [_, lambda, _, _] = layers.clone();
    let linked = config("[status]\nserve = true\n");
    let found = doctor(&linked, &lambda, &layers, &Here::default());
    assert!(found.gaps.iter().all(|gap| gap.key != "status.access"));
    let marked = on("markers", "[status]\nserve = true\n");
    let gaps: Vec<Gap> = doctored(&marked, &layer(&STORES))
        .gaps
        .into_iter()
        .filter(|gap| gap.key == "status.access")
        .collect();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].feature, "the status page by link");
    assert_eq!(
        gaps[0].why,
        "the markers store keeps no records, so it holds no key to sign a link under; set access = \"proxy\", or choose a store that keeps records"
    );
    let proxied = on(
        "markers",
        "[status]\nserve = true\naccess = \"proxy\"\n[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"10.0.0.2\"]\n",
    );
    let found = doctored(&proxied, &layer(&STORES));
    assert!(
        found
            .gaps
            .iter()
            .all(|gap| gap.feature != "the status page by link")
    );
    let signing_in = on(
        "markers",
        "[status]\nserve = true\naccess = \"sign-in\"\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\n",
    );
    let found = doctored(&signing_in, &layer(&STORES));
    let gap = found.gaps.iter().find(|gap| gap.key == "status.access");
    assert_eq!(
        gap.map(|gap| (gap.feature.as_str(), gap.why.as_str())),
        Some((
            "the status page by sign-in",
            "the markers store keeps no records, so it holds no key to sign a viewer's cookie under; set access = \"proxy\", or choose a store that keeps records"
        ))
    );
}

/// A config whose status page is proxied, `serve` as `serving` says.
fn proxied_status(serving: &str) -> herald_config::Config {
    config(&format!(
        "[status]\n{serving}\naccess = \"proxy\"\n[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"10.0.0.2\"]\n"
    ))
}
