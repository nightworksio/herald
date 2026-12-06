use super::world::*;
use crate::*;

const WRANGLER: &str = r#"name = "herald"
[triggers]
crons = ["*/10 * * * *", "0 */2 * * *"]
[vars]
HERALD_HOUSEKEEP_CRON = "0 */2 * * *"
[[d1_databases]]
binding = "HERALD_DB"
database_name = "herald"
"#;

#[test]
fn doctor_reads_the_worker_s_own_wrangler_toml_beside_the_config_or_where_it_is_named() {
    let world = World::default();
    let d1 = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"d1\""));
    let shipped = herald(&d1, &world, &["doctor", "--layer", "worker"]);
    assert!(
        shipped.out.contains("No wrangler.toml stands beside the config, so doctor reads the Worker's rounds as deploy/worker/wrangler.toml ships them; give --wrangler <path> to read the Worker's own."),
        "{}",
        shipped.out
    );
    assert!(shipped.out.contains(", as shipped."), "{}", shipped.out);
    let beside = d1.directory.path().join("wrangler.toml");
    std::fs::write(&beside, WRANGLER).unwrap();
    let read = herald(&d1, &world, &["doctor", "--layer", "worker"]);
    assert!(
        read.out.contains(&format!(
            "On the worker layer, the cron triggers in {} asks for rounds: a poll every 10m and housekeeping every 2h.",
            beside.display()
        )),
        "{}",
        read.out
    );
    assert!(!read.out.contains("No wrangler.toml"), "{}", read.out);
    let elsewhere = d1.directory.path().join("worker.toml");
    std::fs::write(&elsewhere, WRANGLER.replace("*/10", "*/15")).unwrap();
    let named = elsewhere.display().to_string();
    let chosen = herald(
        &d1,
        &world,
        &["doctor", "--layer", "worker", "--wrangler", &named],
    );
    assert!(
        chosen.out.contains(&format!(
            "the cron triggers in {named} asks for rounds: a poll every 15m"
        )),
        "{}",
        chosen.out
    );
}

#[test]
fn a_wrangler_toml_doctor_cannot_read_or_named_off_the_worker_layer_is_refused() {
    let world = World::default();
    let d1 = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"d1\""));
    let missing = d1
        .directory
        .path()
        .join("missing.toml")
        .display()
        .to_string();
    let unread = herald(
        &d1,
        &world,
        &["doctor", "--layer", "worker", "--wrangler", &missing],
    );
    assert_eq!(unread.code, MISTAKEN);
    assert!(
        unread
            .err
            .starts_with(&format!("{missing} could not be read: ")),
        "{}",
        unread.err
    );
    let broken = d1.directory.path().join("wrangler.toml");
    std::fs::write(&broken, "crons = [").unwrap();
    let untoml = herald(&d1, &world, &["doctor", "--layer", "worker"]);
    assert_eq!(untoml.code, MISTAKEN);
    assert!(
        untoml
            .err
            .starts_with(&format!("{} is not TOML: ", broken.display())),
        "{}",
        untoml.err
    );
    let offlayer = herald(
        &d1,
        &world,
        &["doctor", "--layer", "deno", "--wrangler", &missing],
    );
    assert_eq!(
        (offlayer.code, offlayer.err.as_str()),
        (
            MISTAKEN,
            "--wrangler is read on the worker layer alone, not the deno layer\n"
        )
    );
}
