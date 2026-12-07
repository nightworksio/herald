//! What doctor says of a host's own store, `[layers.<host>.store]`: what
//! the runs on that host do not serve of it.

use herald_config::load;
use herald_flows::{Here, Layer, doctor};

use super::layer;
use crate::harness::*;

#[test]
fn a_host_s_own_store_is_doctored_against_the_runs_on_that_host_alone() {
    let text = "version = 1\n[store]\nkind = \"sqlite\"\n[layers.worker.store]\nkind = \"d1\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n";
    let config = load(
        "herald.toml",
        text,
        &|_| Err("no file".to_owned()),
        &kinds().hosts(&["worker"]),
    )
    .unwrap();
    let actions = layer(&["sqlite", "d1"]);
    let gaps = |worker: &[&'static str]| -> Vec<String> {
        let worker = Layer {
            name: "worker",
            ..layer(worker)
        };
        doctor(
            &config,
            &actions,
            &[actions.clone(), worker],
            &Here::default(),
        )
        .gaps
        .into_iter()
        .map(|gap| gap.key)
        .filter(|key| key.starts_with("layers."))
        .collect()
    };
    assert_eq!(gaps(&["sqlite"]), ["layers.worker.store.kind"]);
    assert_eq!(gaps(&["sqlite", "d1"]), Vec::<String>::new());
}
