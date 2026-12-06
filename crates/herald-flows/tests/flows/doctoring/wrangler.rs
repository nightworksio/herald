//! On the worker layer, the Worker's own `wrangler.toml`: what asks it for
//! rounds, and each binding the config reaches through that it does not
//! declare (ADR-0116).

use std::collections::BTreeMap;

use herald_flows::Wrangler;

use super::*;

/// A config keeping its records in D1 through `binding`, taking Discord's
/// commands over the gateway and asking a model through Workers AI.
fn bound(binding: &str) -> Config {
    loaded(&format!(
        r#"version = 1
[store]
kind = "d1"
binding = "{binding}"
[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}
[destinations.discord.interactions]
application = "1566190000000000999"
via = "gateway"
[models.ai]
kind = "workers-ai"
binding = "AI"
model = "@cf/meta/llama-x"
"#
    ))
}

fn wrangler() -> Wrangler {
    Wrangler {
        path: "worker/wrangler.toml".to_owned(),
        crons: vec!["*/10 * * * *".to_owned(), "0 */2 * * *".to_owned()],
        vars: BTreeMap::from([("HERALD_HOUSEKEEP_CRON".to_owned(), "0 */2 * * *".to_owned())]),
        databases: vec!["HERALD_DB".to_owned()],
        objects: vec![("HERALD".to_owned(), "HeraldObject".to_owned())],
        ai: Some("AI".to_owned()),
    }
}

fn notes(config: &Config, wrangler: Wrangler) -> Vec<String> {
    let here = Here {
        wrangler: Some(wrangler),
        ..Here::default()
    };
    on(config, &worker(), &here).notes
}

#[test]
fn the_worker_s_own_crons_say_what_asks_it_for_rounds_and_the_schedule_is_held_to_them() {
    let read = notes(&bound("HERALD_DB"), wrangler());
    assert!(
        read.contains(&"On the worker layer, the cron triggers in worker/wrangler.toml asks for rounds: a poll every 10m and housekeeping every 2h.".to_owned()),
        "{read:?}"
    );
    for unsaid in [
        "[store] reaches its D1 database",
        "A destination takes commands over a session",
        "The model ai is asked",
        "never keeps house",
    ] {
        assert!(
            !read.iter().any(|note| note.contains(unsaid)),
            "{unsaid}\n{read:?}"
        );
    }
    let scheduled = loaded(&format!(
        "{}[schedule]\npoll = \"5m\"\n",
        r#"version = 1
[store]
kind = "sqlite"
"#
    ));
    let disagreeing = notes(&scheduled, wrangler());
    assert!(
        disagreeing.contains(&"schedule.poll is 5m, while on the worker layer the cron triggers in worker/wrangler.toml asks for a poll every 10m; set the two alike.".to_owned()),
        "{disagreeing:?}"
    );
    let unhoused = notes(
        &bound("HERALD_DB"),
        Wrangler {
            vars: BTreeMap::from([("HERALD_HOUSEKEEP_CRON".to_owned(), "17 * * * *".to_owned())]),
            ..wrangler()
        },
    );
    assert!(
        unhoused.contains(&"HERALD_HOUSEKEEP_CRON in worker/wrangler.toml is \"17 * * * *\", which no cron of [triggers] crons is, so the Worker never keeps house; set it to one of them.".to_owned()),
        "{unhoused:?}"
    );
    assert!(
        unhoused.contains(&"On the worker layer, the cron triggers in worker/wrangler.toml asks for rounds: a poll as \"*/10 * * * *\", \"0 */2 * * *\" says and housekeeping never.".to_owned()),
        "{unhoused:?}"
    );
}

#[test]
fn each_binding_the_config_reaches_through_that_the_worker_does_not_declare_is_named() {
    let unbound = notes(
        &bound("DB"),
        Wrangler {
            objects: Vec::new(),
            ai: None,
            ..wrangler()
        },
    );
    for said in [
        "[store] reaches its D1 database through the binding DB, which no [[d1_databases]] binding in worker/wrangler.toml names, so the Worker keeps no records; add it, or set [store] binding to the one it names.",
        "A destination takes commands over a session, which the Worker holds in the Durable Object bound as HERALD, which no [[durable_objects.bindings]] in worker/wrangler.toml names with class_name = \"HeraldObject\", so no session is held; add it.",
        "The model ai is asked through the Workers AI binding AI, which [ai] binding in worker/wrangler.toml is not, so it answers nothing; set [ai] binding = \"AI\".",
    ] {
        assert!(unbound.contains(&said.to_owned()), "{said}\n{unbound:?}");
    }
    let objects = loaded(
        r#"version = 1
[store]
kind = "durable-object"
binding = "RECORDS"
"#,
    );
    let unkept = notes(&objects, wrangler());
    assert!(
        unkept.contains(&"[store] keeps its records through the binding RECORDS, which no [[durable_objects.bindings]] in worker/wrangler.toml names with class_name = \"HeraldObject\", so the Worker keeps no records; add it, or set [store] binding to the one it names.".to_owned()),
        "{unkept:?}"
    );
    let held = notes(
        &objects,
        Wrangler {
            objects: vec![("RECORDS".to_owned(), "HeraldObject".to_owned())],
            ..wrangler()
        },
    );
    assert!(
        !held.iter().any(|note| note.contains("[store] keeps")),
        "{held:?}"
    );
}
