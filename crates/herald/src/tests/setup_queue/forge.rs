use super::*;

/// GitHub's answers on `main` of cli/cli: a merge queue merging by
/// squash, and the repository allowing a squash, and a rebase where
/// `rebases`.
fn squashing(world: &World, rebases: bool) {
    answered(
        world,
        [
            (
                "/repos/cli/cli",
                json!({"id": 1, "name": "cli", "full_name": "cli/cli", "html_url": "https://github.com/cli/cli",
                    "private": false, "owner": {"type": "Organization"},
                    "allow_merge_commit": false, "allow_squash_merge": true, "allow_rebase_merge": rebases}),
            ),
            (
                "/repos/cli/cli/branches/main",
                json!({"commit": {"sha": "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1"}, "protected": true}),
            ),
            (
                "/repos/cli/cli/rules/branches/main?per_page=100",
                json!([{"type": "merge_queue", "parameters": {"merge_method": "SQUASH"}}]),
            ),
            (
                "/repos/cli/cli/rules/branches/main?per_page=100&page=1",
                json!([{"type": "merge_queue", "parameters": {"merge_method": "SQUASH"}}]),
            ),
        ],
    );
}

#[test]
fn the_forge_s_queue_method_and_the_repository_s_methods_are_said_and_narrow_the_offer() {
    let setup = setup(CONFIG);
    let world = World::default();
    squashing(&world, true);
    let (done, out) = wizard(
        &setup,
        &world,
        &["--branch", "main", "--source", "cli", "--yes"],
        "",
    );
    assert_eq!(done, Ok(DONE), "{out}");
    for said in [
        "The forge has a merge queue on main, merging by \"squash\".",
        "The forge merges into main through its queue alone, so it refuses herald's own merge.",
        "The repository allows a merge by \"squash\", \"rebase\".",
    ] {
        assert!(out.contains(said), "{said} in {out}");
    }
    let written = config_of(&setup);
    assert!(written.contains("runs = \"forge\"\n"), "{written}");
    assert!(written.contains("method = \"squash\"\n"), "{written}");
    let refused = |flags: &[&str]| {
        let mut all = vec!["--branch", "main", "--source", "cli", "--yes"];
        all.extend(flags);
        wizard(&setup, &world, &all, "").0
    };
    assert_eq!(
        refused(&["--method", "rebase"]),
        Err("--method: answer one of squash".to_owned())
    );
    assert_eq!(
        refused(&["--runs", "herald", "--method", "merge"]),
        Err("--method: answer one of squash, rebase".to_owned())
    );
    squashing(&world, false);
    assert_eq!(
        refused(&["--runs", "herald", "--method", "repository"]),
        Ok(DONE)
    );
    assert!(config_of(&setup).contains("method = \"repository\"\n"));
}

#[test]
fn an_enterprise_server_whose_graphql_takes_no_enqueue_is_said_and_runs_herald_by_default() {
    let setup = setup(&enterprise());
    let world = World::default();
    answered(
        &world,
        [
            (
                "/v3/repos/cli/cli",
                json!({"id": 1, "name": "cli", "full_name": "cli/cli", "html_url": "https://ghe.example/cli/cli",
                    "private": false, "owner": {"type": "Organization"}}),
            ),
            (
                "/v3/repos/cli/cli/branches/main",
                json!({"commit": {"sha": "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1"}, "protected": false}),
            ),
            (
                "/v3/repos/cli/cli/rules/branches/main?per_page=100",
                json!([{"type": "merge_queue", "parameters": {}}]),
            ),
            (
                "/v3/repos/cli/cli/rules/branches/main?per_page=100&page=1",
                json!([{"type": "merge_queue", "parameters": {}}]),
            ),
            (
                "/graphql",
                json!({"data": {"__type": {"fields": [{"name": "mergePullRequest"}]}}}),
            ),
        ],
    );
    let (done, out) = wizard(
        &setup,
        &world,
        &[
            "--branch", "main", "--source", "cli", "--method", "squash", "--yes",
        ],
        "",
    );
    assert_eq!(done, Ok(DONE), "{out}");
    for said in [
        "GraphQL API has no enqueuePullRequest",
        "Without the forge's queue, herald's own runs it",
    ] {
        assert!(out.contains(said), "{said} in {out}");
    }
    let written = config_of(&setup);
    assert!(written.contains("runs = \"herald\"\n"), "{written}");
}
