//! What the CLI reaches of the store a layer keeps records in, and whether
//! a Worker serves its store endpoint (ADR-0119).

use super::*;

const COMMANDS: &str = "herald queue, herald status, herald rerun --apply and herald peer log";

fn notes(text: &str, layer: &Layer) -> Vec<String> {
    doctor(
        &loaded(&format!("version = 1\n{text}")),
        layer,
        &layers(),
        &Here::default(),
    )
    .notes
}

fn fronting() -> Layer {
    Layer {
        stores: vec!["sqlite", "d1", "durable-object"],
        ..actions()
    }
}

#[test]
fn a_store_the_cli_cannot_reach_is_named_with_the_commands_that_read_none_of_it() {
    let kept = Layer {
        stores: vec!["fastly-kv", "sqlite"],
        ..fastly()
    };
    let unreached = format!(
        "On the fastly layer records are kept in fastly-kv, which the CLI cannot reach, so {COMMANDS} read none of them; where [status] serve is true, a [status] token reads the status page's JSON from the fastly layer's endpoint."
    );
    let fastly = notes("[store]\nkind = \"fastly-kv\"\n", &kept);
    assert!(fastly.contains(&unreached), "{fastly:?}");
    let behind = doctor(
        &loaded("version = 1\n[store]\nkind = \"fastly-kv\"\n"),
        &kept,
        &[kept.clone(), actions()],
        &Here::default(),
    );
    assert!(behind.notes.contains(&unreached), "{:?}", behind.notes);
    for (store, layer) in [
        ("[store]\nkind = \"sqlite\"\n", &kept),
        ("[store]\nkind = \"fastly-kv\"\n", &actions()),
    ] {
        let reached = notes(store, layer);
        assert!(
            !reached
                .iter()
                .any(|note| note.contains("the CLI cannot reach")),
            "{reached:?}"
        );
    }
}

fn serving() -> Layer {
    Layer {
        stores: vec!["d1", "durable-object"],
        ..worker()
    }
}

#[test]
fn the_cli_reaches_a_store_a_worker_keeps_at_its_endpoint_with_a_store_token() {
    let token = format!("\"sha256:{}\"", herald_core::digest("store-reader"));
    let addressed = format!(
        "[store]\nkind = \"d1\"\ntokens = [{token}]\ntoken = {{ secret = \"WORKER_TOKEN\" }}\n[server]\nurl = \"https://herald.example/\"\n"
    );
    let reached = notes(&addressed, &fronting());
    assert!(
        reached.contains(&"The CLI reaches the d1 store a Worker keeps at https://herald.example/herald/store, presenting the store token in WORKER_TOKEN.".to_owned()),
        "{reached:?}"
    );
    let on = format!(
        "On the worker layer the Worker serves the d1 store at /herald/store to each token [store] tokens holds: whoever holds one runs the statements herald keeps its records with there, so reads and writes every record herald keeps, sealed ones as sealed, and reaches what {COMMANDS} reach."
    );
    assert!(
        !reached.iter().any(|note| note.starts_with("On the")),
        "{reached:?}"
    );
    let on_the_worker = notes(&addressed, &serving());
    assert!(on_the_worker.contains(&on), "{on_the_worker:?}");
    assert!(
        !on_the_worker
            .iter()
            .any(|note| note.starts_with("The CLI reaches")),
        "{on_the_worker:?}"
    );
    let unaddressed = notes(
        &format!("[store]\nkind = \"durable-object\"\ntokens = [{token}]\n"),
        &fronting(),
    );
    assert!(
        unaddressed.contains(&format!("The CLI reaches the durable-object store a Worker keeps at the Worker's store endpoint under [server] url, which is not set, so {COMMANDS} read none of its records; set it to the Worker's address.")),
        "{unaddressed:?}"
    );
    let status = format!("\"sha256:{}\"", herald_core::digest("status-reader"));
    let untokened = format!(
        "[store]\nkind = \"d1\"\n[server]\nurl = \"https://herald.example\"\n[status]\ntokens = [{status}]\n"
    );
    let unreached = notes(&untokened, &fronting());
    assert!(
        unreached.contains(&format!("The CLI reaches the d1 store a Worker keeps at the Worker's store endpoint, which the Worker serves where [store] tokens holds a token; it holds none, so {COMMANDS} read none of its records; add one that herald token store prints.")),
        "{unreached:?}"
    );
    let off = notes(&untokened, &serving());
    assert!(
        off.contains(&"On the worker layer the Worker serves no store endpoint, as [store] tokens holds no token, so the CLI reaches none of the d1 store's records.".to_owned()),
        "{off:?}"
    );
    let sqlite = notes("[store]\nkind = \"sqlite\"\n", &fronting());
    assert!(
        !sqlite
            .iter()
            .any(|note| note.contains("store endpoint") || note.starts_with("The CLI reaches")),
        "{sqlite:?}"
    );
}
