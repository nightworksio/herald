use jiff::SignedDuration;

use super::*;

const HTTP: [&str; 6] = [
    "dynamodb",
    "git-branch",
    "forgejo-branch",
    "gitlab-branch",
    "markers",
    "repo-variables",
];

fn with(offered: &[&'static str]) -> Vec<&'static str> {
    offered.iter().copied().chain(HTTP).collect()
}

#[test]
fn a_host_sends_by_smtp_where_it_offers_streams_and_names_the_port_its_provider_blocks() {
    let named = |kept: fn(Hosting) -> bool| -> Vec<&str> {
        Hosting::ALL
            .into_iter()
            .filter(|hosting| kept(*hosting))
            .map(Hosting::name)
            .collect()
    };
    assert_eq!(
        named(|hosting| hosting.offers(Offer::Streams) == (hosting.smtp() == Smtp::Unoffered)),
        [] as [&str; 0]
    );
    assert_eq!(
        named(|hosting| hosting.smtp() == Smtp::Unoffered),
        ["wasi", "spin", "spin-postgres", "fastly"]
    );
    assert_eq!(
        named(|hosting| matches!(
            hosting.smtp(),
            Smtp::Blocks { ports: [25], source } if source.starts_with("https://")
        )),
        ["worker", "lambda", "azure"]
    );
    assert_eq!(
        named(|hosting| hosting.smtp() == Smtp::Undocumented),
        ["deno"]
    );
    assert_eq!(Hosting::Server.layer().smtp, Smtp::Open);
}

#[test]
fn a_host_whose_platform_upgrades_in_place_unseen_says_what_is_not_known() {
    let unknown: Vec<(&str, &str)> = Hosting::ALL
        .into_iter()
        .filter_map(|hosting| match hosting.layer().upgrade {
            Upgrade::Unknown(why) => Some((hosting.name(), why)),
            Upgrade::Known => None,
        })
        .collect();
    assert_eq!(
        unknown,
        [
            ("worker", WORKER_UPGRADE),
            ("deno", DENO_UPGRADE),
            ("node", BUN_UPGRADE)
        ]
    );
    for (_, why) in unknown {
        assert!(why.contains("TLS handshake, which refuses them"), "{why}");
    }
}

#[test]
fn only_a_worker_and_spin_run_models_beside_herald() {
    for hosting in Hosting::ALL {
        let runs = match hosting {
            Hosting::Worker => vec![Speaks::WorkersAi],
            Hosting::Spin => vec![Speaks::Spin],
            _ => Vec::new(),
        };
        assert_eq!(hosting.runs(), runs, "{}", hosting.name());
    }
}

#[test]
fn each_host_is_found_by_its_name_and_serves_what_it_describes() {
    for hosting in Hosting::ALL {
        assert_eq!(
            Hosting::running(hosting.name(), hosting.artefact()),
            Ok(hosting)
        );
        assert!(hosting.offers(Offer::Http));
        assert_eq!(hosting.endpoint(), hosting != Hosting::Actions);
        assert_eq!(
            hosting.layer(),
            Layer {
                name: hosting.name(),
                tier: hosting.tier(),
                stores: hosting.stores(),
                runs: hosting.runs(),
                endpoint: hosting.endpoint(),
                sessions: hosting.sessions(),
                egress: hosting.egress(),
                rounds: hosting.rounds(),
                round_secrets: hosting.round_secrets(),
                keyring: hosting.keyring(),
                peers: hosting.peers(),
                steps: hosting.steps(),
                wakes: hosting.wakes(),
                smtp: hosting.smtp(),
                upgrade: hosting.upgrade(),
            }
        );
    }
    assert_eq!(Hosting::layers(), Hosting::ALL.map(Hosting::layer).to_vec());
    assert_eq!(
        Hosting::running("cloud", Artefact::Native),
        Err("cloud is no host herald knows; it runs on actions, lambda, azure, server".to_owned())
    );
    let sessions: Vec<Hosting> = Hosting::ALL
        .into_iter()
        .filter(|hosting| hosting.sessions())
        .collect();
    assert_eq!(sessions, [Hosting::Worker, Hosting::Server]);
    let peers: Vec<Hosting> = Hosting::ALL
        .into_iter()
        .filter(|hosting| hosting.peers())
        .collect();
    assert_eq!(peers, [Hosting::Azure, Hosting::Server]);
    let unstepped: Vec<Hosting> = Hosting::ALL
        .into_iter()
        .filter(|hosting| !hosting.steps())
        .collect();
    assert_eq!(unstepped, [Hosting::Fastly]);
}

#[test]
fn a_webhook_wakes_a_queue_s_steps_through_each_host_s_own_deferral() {
    let woken = |wake: Wake| -> Vec<&str> {
        Hosting::ALL
            .into_iter()
            .filter(|hosting| hosting.wakes() == wake)
            .map(Hosting::name)
            .collect()
    };
    assert_eq!(woken(Wake::Work), ["azure", "node", "server"]);
    assert_eq!(woken(Wake::Invoked), ["lambda"]);
    assert_eq!(woken(Wake::Alarm), ["worker"]);
    assert_eq!(
        woken(Wake::Rounds),
        ["actions", "deno", "wasi", "spin", "spin-postgres", "fastly"]
    );
}

#[test]
fn a_round_lasts_as_long_as_each_platform_lets_it_run() {
    let lasts: Vec<(&str, Option<i64>)> = Hosting::ALL
        .into_iter()
        .map(|hosting| (hosting.name(), hosting.lasts().map(|lasts| lasts.as_secs())))
        .collect();
    assert_eq!(
        lasts,
        [
            ("actions", None),
            ("worker", Some(900)),
            ("deno", None),
            ("lambda", Some(900)),
            ("azure", None),
            ("wasi", None),
            ("spin", None),
            ("spin-postgres", None),
            ("fastly", None),
            ("node", None),
            ("server", None),
        ]
    );
}

#[test]
fn only_workers_bound_the_time_after_an_answer_and_only_fastly_the_requests() {
    for hosting in Hosting::ALL {
        assert_eq!(
            hosting.after(),
            (hosting == Hosting::Worker).then_some(SignedDuration::from_secs(30))
        );
        assert_eq!(
            hosting.requests().map(NonZeroUsize::get),
            (hosting == Hosting::Fastly).then_some(32)
        );
    }
}

#[test]
fn each_host_is_described_as_doctor_s_help_names_it() {
    let described: Vec<&str> = Hosting::ALL.map(Hosting::description).to_vec();
    assert_eq!(
        described,
        [
            "The CLI, on GitHub Actions or anywhere else",
            "The wasm module on a Cloudflare Worker",
            "The wasm module on Deno",
            "`herald lambda`, as an AWS Lambda function",
            "`herald server` as an Azure Functions custom handler",
            "The WASI component on a `wasi:http` host",
            "The WASI component on Spin",
            "The spin-postgres component on a Spin host without SQLite or models, as Akamai Functions",
            "herald on Fastly Compute",
            "The wasm module on Node or Bun",
            "`herald server`, in a container or on any host",
        ]
    );
}

#[test]
fn an_artefact_runs_only_on_its_own_hosts() {
    assert_eq!(
        Hosting::running("server", Artefact::Module),
        Err("server is no host herald knows; it runs on worker, deno, node".to_owned())
    );
    assert_eq!(
        Hosting::running("worker", Artefact::Component),
        Err("worker is no host herald knows; it runs on wasi, spin, spin-postgres".to_owned())
    );
    assert_eq!(
        Hosting::running("spin", Artefact::Compute),
        Err("spin is no host herald knows; it runs on fastly".to_owned())
    );
    assert_eq!(
        Hosting::running("wasi", Artefact::Native),
        Err("wasi is no host herald knows; it runs on actions, lambda, azure, server".to_owned())
    );
}

#[test]
fn each_host_keeps_records_in_every_store_whose_needs_it_offers() {
    let kept = [
        (
            Hosting::Actions,
            vec![
                "sqlite",
                "postgres",
                "d1",
                "durable-object",
                "dynamodb",
                "git-branch",
                "forgejo-branch",
                "gitlab-branch",
                "markers",
                "actions-cache",
                "repo-variables",
            ],
        ),
        (Hosting::Worker, with(&["d1", "durable-object"])),
        (Hosting::Deno, with(&["deno-kv"])),
        (Hosting::Lambda, with(&["postgres"])),
        (Hosting::Azure, with(&["sqlite", "postgres"])),
        (Hosting::Wasi, with(&[])),
        (Hosting::Spin, with(&["sqlite", "postgres"])),
        (Hosting::SpinPostgres, with(&["postgres"])),
        (Hosting::Fastly, with(&["fastly-kv"])),
        (Hosting::Node, with(&["sqlite", "postgres", "deno-kv"])),
        (Hosting::Server, with(&["sqlite", "postgres"])),
    ];
    for (hosting, stores) in kept {
        assert_eq!(hosting.stores(), stores, "{}", hosting.name());
    }
    assert!(!Hosting::Server.offers(Offer::WorkflowCache));
    assert!(Hosting::Actions.offers(Offer::WorkflowCache));
    let fronted: Vec<Hosting> = Hosting::ALL
        .into_iter()
        .filter(|hosting| hosting.fronted())
        .collect();
    assert_eq!(fronted, [Hosting::Actions]);
}

#[test]
fn each_host_names_its_layer_its_egress_and_what_asks_it_for_rounds() {
    let described = |hosting: Hosting| {
        (
            hosting.tier(),
            hosting.egress(),
            hosting.round_secrets(),
            hosting.keyring(),
        )
    };
    let unchecked = (
        Tier::Serverless,
        Egress::Unchecked,
        &[ROUND_SECRET][..],
        Memory::PerRequest,
    );
    for hosting in [
        Hosting::Wasi,
        Hosting::Spin,
        Hosting::SpinPostgres,
        Hosting::Fastly,
    ] {
        assert_eq!(described(hosting), unchecked);
        assert_eq!(hosting.rounds(), Rounds::Asked);
    }
    let served = (
        Tier::Serverless,
        Egress::Checked,
        &[][..],
        Memory::PerRequest,
    );
    for hosting in [Hosting::Worker, Hosting::Deno, Hosting::Lambda] {
        assert_eq!(described(hosting), served);
    }
    assert_eq!(
        described(Hosting::Azure),
        (Tier::Serverless, Egress::Checked, &[][..], Memory::Lasting)
    );
    let held = (Tier::Container, Egress::Checked, &[][..], Memory::Lasting);
    for hosting in [Hosting::Node, Hosting::Server] {
        assert_eq!(described(hosting), held);
        assert_eq!(hosting.rounds(), Rounds::Scheduled);
    }
    assert_eq!(
        described(Hosting::Actions),
        (Tier::Actions, Egress::Checked, &[][..], Memory::PerRequest)
    );
    assert_eq!(Hosting::Actions.rounds(), Rounds::Workflow);
    assert_eq!(
        Hosting::Lambda.rounds(),
        Rounds::Platform(Cadence {
            by: Cow::Borrowed("the Rounds schedule in deploy/lambda/template.yaml"),
            poll: Period::Every(POLLED),
            housekeep: Period::Every(POLLED),
        })
    );
    assert_eq!(POLLED, SignedDuration::from_mins(5));
    assert_eq!(HOUSEKEPT, SignedDuration::from_hours(1));
}

#[test]
fn each_platform_s_deploy_files_ask_for_rounds_as_its_host_says() {
    let shipped: [(Hosting, &str, &[&str]); 3] = [
        (
            Hosting::Worker,
            "deploy/worker/wrangler.toml",
            &[include_str!("../../../../deploy/worker/wrangler.toml")],
        ),
        (
            Hosting::Deno,
            "deploy/deno/main.ts",
            &[include_str!("../../../../deploy/deno/main.ts")],
        ),
        (
            Hosting::Azure,
            "deploy/azure",
            &[
                include_str!("../../../../deploy/azure/poll/function.json"),
                include_str!("../../../../deploy/azure/housekeep/function.json"),
            ],
        ),
    ];
    for (hosting, path, files) in shipped {
        let asked = matches!(
            hosting.rounds(),
            Rounds::Platform(cadence) if cadence.by.contains(path)
                && (&cadence.poll, &cadence.housekeep)
                    == (&Period::Every(POLLED), &Period::Every(HOUSEKEPT))
        );
        assert!(asked, "{}", hosting.name());
        let text = files.concat();
        assert!(text.contains("*/5 * * * *\""), "{path}");
        assert!(
            text.contains(" 17 * * * *\"") || text.contains("\"17 * * * *\""),
            "{path}"
        );
    }
}

#[test]
fn each_spin_manifest_names_its_host_and_gives_only_what_that_host_offers() {
    let spin = include_str!("../../../../deploy/spin/spin.toml");
    let postgres = include_str!("../../../../deploy/spin/spin-postgres.toml");
    assert!(spin.contains(&format!("HERALD_HOST = \"{}\"", Hosting::Spin.name())));
    assert!(postgres.contains(&format!(
        "herald_host = {{ default = \"{}\" }}",
        Hosting::SpinPostgres.name()
    )));
    assert!(postgres.contains("herald_host = \"{{ herald_host }}\""));
    assert!(postgres.contains("key_value_stores = [\"default\"]"));
    assert!(!postgres.contains("sqlite_databases") && !postgres.contains("ai_models"));
    assert!(!postgres.contains("environment"));
    let pieced = include_str!("../../../../deploy/spin/spin-postgres-pieces.toml");
    let writer = pieced.strip_prefix(postgres).unwrap_or_default();
    assert!(
        writer.contains("route = \"/herald/pieces/...\""),
        "{pieced}"
    );
    assert!(writer.contains("herald_pieces_writer.wasm"));
    assert!(!writer.contains("[component.herald]"));
    assert!(!Hosting::SpinPostgres.offers(Offer::Sqlite));
    assert_eq!(Hosting::SpinPostgres.runs(), Vec::new());
}

#[test]
fn the_deploy_readme_lists_the_stores_each_host_keeps_records_in() {
    let readme = include_str!("../../../../deploy/README.md");
    let shims = [
        (Hosting::Worker, "`worker/`"),
        (Hosting::Deno, "`deno/`"),
        (Hosting::Node, "`node/`"),
        (Hosting::Lambda, "`lambda/`"),
        (Hosting::Azure, "`azure/`"),
        (Hosting::Wasi, "`component/`"),
        (Hosting::Spin, "`spin/`"),
        (Hosting::SpinPostgres, "`spin/spin-postgres.toml`"),
        (Hosting::Fastly, "`fastly/`"),
        (Hosting::Server, "`compose/`, `kubernetes/`, `helm/herald/`"),
    ];
    for (hosting, shim) in shims {
        let row: Vec<&str> = readme
            .lines()
            .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
            .find(|cells| cells.get(2) == Some(&shim))
            .unwrap_or_default();
        let listed: Vec<String> = hosting
            .stores()
            .iter()
            .map(|store| format!("`{store}`"))
            .collect();
        assert_eq!(
            row.get(3).copied(),
            Some(listed.join(", ").as_str()),
            "{shim}"
        );
    }
}
