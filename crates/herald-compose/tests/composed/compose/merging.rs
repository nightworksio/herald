//! `herald merge-queue` composed: each queue read through the composed
//! sources.

use super::*;

#[test]
fn each_merge_queue_is_read_and_applied_through_the_composed_herald() {
    let text = "version = 1\n[store]\nkind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n[sources.gate]\nkind = \"github\"\nrepository = \"cli/cli\"\n[merge_queues.app]\nsource = \"gate\"\nbranch = \"main\"\n";
    let config = load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap();
    let composed =
        pollster::block_on(Composed::new(github(), config, NODE, Uses::Polls, "test")).unwrap();
    let read = pollster::block_on(composed.merge_queues((None, herald_core::Printed::Configured)))
        .unwrap();
    assert_eq!(
        read.iter()
            .map(|queue| (queue.name.as_str(), queue.repository.as_str()))
            .collect::<Vec<_>>(),
        [("app", "cli/cli")]
    );
    let applied = pollster::block_on(composed.merge_apply(
        (None, herald_core::Printed::Configured),
        &herald_testing::FakeTimer::default(),
    ))
    .unwrap();
    assert_eq!(
        applied
            .iter()
            .map(|queue| (queue.name.as_str(), queue.repository.as_str()))
            .collect::<Vec<_>>(),
        [("app", "cli/cli")]
    );
}

/// Whether a run reaches the merge queues' write side, and makes a
/// connection to GitHub's API through it.
struct Steps;

impl<H: Host> Through<H> for Steps {
    type Done = Option<bool>;

    fn through<S: herald_ports::Store, K: herald_ports::Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> impl Future<Output = Option<bool>> {
        ready(
            serving
                .merging
                .map(|handing| (handing.connect)(Base::At("https://api.github.com")).is_ok()),
        )
    }
}

#[test]
fn the_server_reaches_the_write_side_only_where_a_queue_s_steps_are_its_own() {
    let text = |extra: &str| {
        format!(
            "version = 1\n[store]\nkind = \"git-branch\"\nkey = {{ secret = \"HERALD_STORE_KEY\" }}\n[sources.gate]\nkind = \"github\"\nrepository = \"cli/cli\"\n[merge_queues.app]\nsource = \"gate\"\nbranch = \"main\"\n{extra}"
        )
    };
    let timer = herald_testing::FakeTimer::default();
    for (extra, reached) in [("", None), ("applied_by = \"server\"\n", Some(true))] {
        let config = load(
            "herald.toml",
            &text(extra),
            &|_| Err(String::new()),
            &herald_compose::kinds(),
        )
        .unwrap();
        let composed =
            pollster::block_on(Composed::new(github(), config, NODE, Uses::Serves, "test"))
                .unwrap();
        assert_eq!(pollster::block_on(composed.serve(Steps, &timer)), reached);
    }
}

/// The config of one queue on GitHub, applied as `applied_by` says, with
/// `extra` settings of its own and `work` of `[server.work]`.
fn queued(applied_by: &str, extra: &str, work: &str) -> Config {
    let text = format!(
        "version = 1\n[store]\nkind = \"dynamodb\"\n[sources.gate]\nkind = \"github\"\nrepository = \"cli/cli\"\n[merge_queues.app]\nsource = \"gate\"\nbranch = \"main\"\nruns = \"herald\"\nmethod = \"squash\"\napplied_by = \"{applied_by}\"\nwrite = {{ token = {{ secret = \"HERALD_MERGE\" }} }}\n{extra}[server.work]\n{work}"
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap()
}

/// What composing `config` on `hosting` refuses, where it does.
fn refused(config: Config, hosting: herald_compose::Hosting) -> Option<String> {
    let host = Hosting {
        timer: Some(Arc::default()),
        ..github()
    };
    pollster::block_on(Composed::new(host, config, hosting, Uses::Serves, "test"))
        .err()
        .map(|error| error.to_string())
}

#[test]
fn a_queue_whose_pause_or_wait_leaves_its_host_no_room_is_not_composed() {
    use herald_compose::Hosting::{Fastly, Lambda, Node, Worker};
    let room = "update_wait = \"10s\"\n";
    for (hosting, applied_by) in [(Worker, "rounds"), (Lambda, "server"), (Node, "server")] {
        assert_eq!(
            refused(queued(applied_by, room, ""), hosting),
            None,
            "{hosting:?}"
        );
    }
    let spare = "spare = \"15m\"\n";
    assert_eq!(
        refused(queued("rounds", "update_wait = \"25s\"\n", spare), Lambda),
        Some("[merge_queues.app] update_wait, 25s, and [server.work] spare, 15m, leave no time for a step in the 15m a round may run on the lambda host; make update_wait shorter".to_owned())
    );
    assert_eq!(
        refused(queued("command", "update_wait = \"25s\"\n", spare), Lambda),
        None,
        "a queue herald merge-queue --apply steps is judged by no host"
    );
    assert_eq!(
        refused(queued("rounds", room, ""), Fastly),
        None,
        "Fastly takes no step, so it judges none"
    );
    assert_eq!(
        refused(queued("rounds", "wait = \"5m\"\n", ""), Worker),
        Some("[merge_queues.app] wait, 5m, ends before the next round the worker host runs, every 5m, so each head's checks would time out before a round read them again; make wait longer".to_owned())
    );
    let short = || queued("server", "wait = \"5m\"\n", "");
    assert_eq!(refused(short(), Worker), None, "an alarm wakes it too");
    assert!(
        refused(short(), herald_compose::Hosting::Deno)
            .is_some_and(|why| why.contains("before the next round the deno host runs, every 5m")),
    );
    assert_eq!(
        refused(queued("server", room, "after = \"15s\"\n"), Node),
        Some("[merge_queues.app] update_wait, 10s, and [server.work] spare, 10s, leave no time for a step in the 15s the work a webhook leaves may run after its answer; make update_wait shorter".to_owned())
    );
    assert_eq!(
        refused(queued("rounds", room, "after = \"15s\"\n"), Node),
        None
    );
}

#[test]
fn a_merge_round_steps_only_where_herald_takes_steps_and_a_queue_is_its_own() {
    let rounds = |config: Config,
                  hosting: herald_compose::Hosting,
                  timer: Option<Arc<FakeTimer>>| {
        let host = Hosting { timer, ..github() };
        let composed =
            pollster::block_on(Composed::new(host, config, hosting, Uses::Serves, "test")).unwrap();
        let merged = pollster::block_on(composed.merge());
        let woken = pollster::block_on(composed.wake());
        (
            merged
                .iter()
                .map(|queue| queue.name.clone())
                .collect::<Vec<_>>(),
            woken
                .iter()
                .map(|queue| queue.name.clone())
                .collect::<Vec<_>>(),
        )
    };
    let timed = || Some(Arc::default());
    let app = || vec!["app".to_owned()];
    assert_eq!(
        rounds(queued("rounds", "", ""), NODE, timed()),
        (app(), Vec::new())
    );
    assert_eq!(
        rounds(queued("server", "", ""), NODE, timed()),
        (app(), app())
    );
    assert_eq!(
        rounds(queued("command", "", ""), NODE, timed()),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        rounds(queued("rounds", "", ""), NODE, None),
        (Vec::new(), Vec::new())
    );
    assert_eq!(
        rounds(
            queued("rounds", "update_wait = \"10s\"\n", ""),
            herald_compose::Hosting::Worker,
            timed()
        ),
        (app(), Vec::new()),
        "a round on a host that bounds it runs within its bound"
    );
    assert_eq!(
        rounds(
            queued("server", "", ""),
            herald_compose::Hosting::Deno,
            timed()
        ),
        (app(), Vec::new())
    );
    assert_eq!(
        rounds(
            queued("rounds", "", ""),
            herald_compose::Hosting::Fastly,
            timed()
        ),
        (Vec::new(), Vec::new())
    );
}

#[test]
fn a_webhook_wakes_a_worker_s_alarm_in_place_of_the_work_it_leaves_elsewhere() {
    use herald_compose::Hosting::{Deno, Worker};
    let text = "version = 1\n[store]\nkind = \"dynamodb\"\n[sources.gate]\nkind = \"github\"\nrepository = \"cli/cli\"\nwebhook = { secret = \"HOOK\" }\n[merge_queues.app]\nsource = \"gate\"\nbranch = \"main\"\nruns = \"herald\"\nmethod = \"squash\"\napplied_by = \"server\"\nwrite = { token = { secret = \"HERALD_MERGE\" } }\n";
    let body = br#"{"zen": "Keep it logically awesome."}"#;
    let signature = format!(
        "sha256={}",
        lunarlight_crypto::encode_hex(&[b"HmacSha256|hook|".as_slice(), body].concat())
    );
    let headers = [
        ("X-Hub-Signature-256", signature.as_str()),
        ("X-GitHub-Event", "ping"),
    ];
    let inbound = Inbound {
        method: "POST",
        path: "/hooks/gate",
        query: None,
        headers: &headers,
        body,
        peer: None,
    };
    for (hosting, woken) in [
        (Worker, (202, true, false)),
        (NODE, (202, false, true)),
        (Deno, (200, false, false)),
    ] {
        let config = load(
            "herald.toml",
            text,
            &|_| Err(String::new()),
            &herald_compose::kinds(),
        )
        .unwrap();
        let mut host = Hosting {
            timer: Some(Arc::default()),
            ..github()
        };
        host.secrets = host.secrets.with("HOOK", "hook");
        let composed =
            pollster::block_on(Composed::new(host, config, hosting, Uses::Serves, "test")).unwrap();
        let by = (Route::Hook, ["gate"].as_slice());
        let answer = pollster::block_on(composed.answer(by, &inbound, Admission::Once));
        assert_eq!(
            (answer.reply.status, answer.wake, answer.left.is_some()),
            woken,
            "{hosting:?}"
        );
        if let Some(left) = answer.left {
            let worked = pollster::block_on(composed.work(left));
            assert!(
                matches!(worked.did, herald_flows::Did::Stepped(_)),
                "{hosting:?}"
            );
        }
    }
}
