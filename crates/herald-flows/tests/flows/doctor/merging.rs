//! What doctor says of each merge queue: where it merges, through whose
//! queue, how, its update style, its write credential and where its steps
//! run; and a gap for each reason one does not start.

use super::*;

const FORGEJO: &str = "[sources.codeberg]\nkind = \"forgejo\"\nrepository = \"acme/app\"\napi = \"https://codeberg.org/api/v1\"\n";

#[test]
fn a_queue_that_can_start_is_said_and_has_no_gap() {
    let config = on(
        "git-branch",
        "[merge_queues.main]\nsource = \"gate\"\nbranch = \"main\"\nmethod = \"squash\"\nwrite = { token = { secret = \"HERALD_MERGE\" } }\n",
    );
    let findings = doctored(&config, &layer(&STORES));
    assert_eq!(keys(&findings.gaps), Vec::<&str>::new());
    assert!(
        findings.notes.contains(&"The merge queue main merges into main of nightworksio/php-mutation-gate on github through the forge's merge queue, with method squash, a gesture vouching for the head at the gesture's time on the forge, a push stamped up to 5s before it counted as after it, a branch brought up to date by merge, the write credential HERALD_MERGE, held apart, its steps taken by `herald merge-queue --apply`, a pull request it handed over taken out of the forge's queue once its gesture's maker no longer holds its least role. It reads with its source's read credential: a GitHub App or fine-grained token with Metadata, Contents, Pull requests, Checks and Commit statuses read on the repository (and on a fork's, for its pushes), on GitHub Enterprise Server and GHE.com too; a classic token needs repo for a private repository.".to_owned()),
        "{:?}",
        findings.notes
    );
    let staying = on(
        "git-branch",
        "[merge_queues.main]\nsource = \"gate\"\nbranch = \"main\"\nmethod = \"squash\"\nrole_lost = \"stay\"\nwrite = { token = { secret = \"HERALD_MERGE\" } }\n",
    );
    let findings = doctored(&staying, &layer(&STORES));
    assert!(
        findings.notes.iter().any(|note| note.contains(", a pull request it handed over left in the forge's queue once its gesture's maker no longer holds its least role. It reads")),
        "{:?}",
        findings.notes
    );
    let served = on(
        "git-branch",
        &format!(
            "{FORGEJO}[merge_queues.main]\nsource = \"codeberg\"\nbranch = \"main\"\nruns = \"herald\"\nupdated = \"never\"\nvouches = \"approved\"\nskew = \"1m\"\nmethod = \"fast-forward\"\napplied_by = \"server\"\nwrite = {{ token = {{ secret = \"HERALD_MERGE\" }} }}\n"
        ),
    );
    let serving = Layer {
        endpoint: true,
        steps: true,
        ..layer(&STORES)
    };
    let findings = doctored(&served, &serving);
    assert_eq!(keys(&findings.gaps), Vec::<&str>::new());
    assert!(
        findings.notes.contains(&"The merge queue main merges into main of acme/app on forgejo through herald's own queue, with method fast-forward, a gesture vouching for the head herald first reads with the gesture, once one holding its least role approved it, a push stamped up to 1m before it counted as after it, a branch brought up to date by merge, the write credential HERALD_MERGE, held apart, its steps taken by the host serving herald's endpoint, which then reads its write credential. It reads with its source's read credential: a token with read:repository and read:issue, of a user who administers the repository: Forgejo and Gitea say another person's role to an administrator alone.".to_owned()),
        "{:?}",
        findings.notes
    );
}

#[test]
fn a_queue_without_a_method_a_write_credential_a_store_that_keeps_records_or_a_forge_queue_does_not_start()
 {
    let config = on(
        "markers",
        &format!(
            "{FORGEJO}[merge_queues.main]\nsource = \"codeberg\"\nbranch = \"main\"\nvouches = \"seen\"\n"
        ),
    );
    let findings = doctored(&config, &layer(&STORES));
    let queued: Vec<&Gap> = findings
        .gaps
        .iter()
        .filter(|gap| gap.feature == "the merge queue \"main\"")
        .collect();
    assert_eq!(
        queued
            .iter()
            .map(|gap| (gap.key.as_str(), gap.why.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                "merge_queues.main.method",
                "a merge queue without a method does not start; give method = \"merge\", \"squash\", \"rebase\", \"fast-forward\" or \"repository\""
            ),
            (
                "merge_queues.main.write",
                "a merge queue without a write credential does not start; give write = { token = { secret = \"NAME\" } }, or on GitHub write = { app = \"<github_apps name>\" }"
            ),
            (
                "store.kind",
                "the markers store keeps no record to write before each step, so a merge queue on it does not start; choose a store that keeps records"
            ),
            (
                "merge_queues.main.runs",
                "Forgejo and Gitea have no merge queue, so with runs = \"forge\" the queue does not start; give runs = \"herald\" to run herald's own"
            ),
        ]
    );
    assert!(
        findings.notes.iter().any(|note| note.starts_with("The merge queue main merges into main of acme/app on forgejo through the forge's merge queue, with no method, a gesture vouching for the head herald first reads with the gesture, a push stamped up to 5s before it counted as after it, a branch brought up to date by merge, no write credential,")),
        "{:?}",
        findings.notes
    );
}

#[test]
fn a_signed_update_herald_cannot_prove_is_said_where_set_and_never_the_default() {
    let server = "[sources.server]\nkind = \"github\"\nrepository = \"acme/app\"\napi = \"https://ghe.example/api/v3\"\n[sources.lab]\nkind = \"gitlab\"\nrepository = \"group/app\"\n";
    let queue = |source: &str, rest: &str| {
        format!(
            "{FORGEJO}{server}[merge_queues.main]\nsource = \"{source}\"\nbranch = \"main\"\nruns = \"herald\"\nmethod = \"merge\"\nwrite = {{ token = {{ secret = \"HERALD_MERGE\" }} }}\n{rest}"
        )
    };
    let signed = "updated = \"signed\"\n";
    for (source, rest, gapped) in [
        ("gate", "", false),
        ("gate", signed, false),
        ("server", "", false),
        ("server", signed, true),
        ("server", "signer = \"noreply@ghe.example\"\n", false),
        ("server", "updated = \"approved\"\n", false),
        ("lab", "", false),
        ("lab", signed, true),
        ("lab", "updated = \"never\"\n", false),
        ("codeberg", "", false),
        ("codeberg", signed, true),
        ("codeberg", "updated = \"approved\"\n", false),
    ] {
        let config = on("git-branch", &queue(source, rest));
        let findings = doctored(&config, &layer(&STORES));
        let expected: &[&str] = if gapped {
            &["merge_queues.main.updated"]
        } else {
            &[]
        };
        assert_eq!(keys(&findings.gaps), expected, "{source} {rest}");
        let said = findings
            .gaps
            .iter()
            .map(|gap| gap.why.clone())
            .collect::<String>();
        assert_eq!(
            said.contains("give signer"),
            gapped && source == "server",
            "{said}"
        );
    }
}

fn crontab_rounds() -> Rounds {
    Rounds::Platform(herald_flows::Cadence {
        by: "the crontab".into(),
        poll: herald_flows::Period::As("*/5 * * * *".to_owned()),
        housekeep: herald_flows::Period::Never,
    })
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
            .filter(|note| note.starts_with("The merge queue") && note.contains(" layer: "))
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
        rounds: Rounds::Platform(herald_flows::Cadence {
            by: "the schedule".into(),
            poll: herald_flows::Period::Every(jiff::SignedDuration::from_mins(5)),
            housekeep: herald_flows::Period::Every(jiff::SignedDuration::from_hours(1)),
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
    let crontab = Layer {
        name: "cron",
        rounds: crontab_rounds(),
        ..lambda.clone()
    };
    assert_eq!(
        said(&crontab).0[0],
        "The merge queue rounded on the cron layer: its steps are taken in each merge round, after each poll the crontab asks for, which polls as \"*/5 * * * *\" says."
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
