use serde_json::json;

use super::world::*;

#[test]
fn herald_import_prints_what_a_forgejo_repository_s_hooks_would_write_and_writes_nothing() {
    let setup = setup(CONFIG);
    let world = World::default();
    world.state.lock().unwrap().forge.insert(
        "/repos/o/r/hooks?limit=50&page=1".to_owned(),
        (
            200,
            json!([{"id": 1, "type": "discord", "active": true, "url": "https://discord.com/api/webhooks/1/x", "events": ["release"]}]).to_string(),
        ),
    );
    let before = std::fs::read_to_string(setup.directory.path().join("herald.toml")).unwrap();
    let run = herald(
        &setup,
        &world,
        &[
            "import",
            "webhooks",
            "--forge",
            "forgejo",
            "--repo",
            "o/r",
            "--token-secret",
            "GITHUB_TOKEN",
            "--print",
        ],
    );
    assert_eq!(run.code, crate::DONE, "{}", run.err);
    assert!(
        run.out.starts_with("hook 1 of o/r: release: mapped\n"),
        "{}",
        run.out
    );
    assert_eq!(
        std::fs::read_to_string(setup.directory.path().join("herald.toml")).unwrap(),
        before
    );
    let run = herald(
        &setup,
        &world,
        &[
            "import",
            "webhooks",
            "--forge",
            "forgejo",
            "--repo",
            "o/r",
            "--token-secret",
            "UNSET",
            "--print",
        ],
    );
    assert_eq!(run.code, crate::STOPPED);
    assert!(
        run.err
            .contains("--token-secret names a variable the environment does not set"),
        "{}",
        run.err
    );
}
