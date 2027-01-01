use super::world::*;
use crate::*;

const TOKENED: &str = r#"version = 1
[store]
kind = "git-branch"
key = { secret = "HERALD_STORE_KEY" }
[sources.lab]
kind = "gitlab"
repository = "g/open"
approve = "as-person"
approve_token = { key = { secret = "HERALD_APPROVE_KEY" } }
[sources.cli]
kind = "github"
repository = "cli/cli"
[people.ada]
chat = {}
forge = { "gitlab.com" = "ada" }
"#;

fn tokened() -> Setup {
    let mut setup = setup(TOKENED);
    setup
        .vars
        .insert("HERALD_APPROVE_KEY".to_owned(), "approve-key".to_owned());
    setup
}

#[test]
fn the_operator_deletes_a_person_s_approve_token_and_is_told_what_cannot_be_done() {
    let setup = tokened();
    let world = World::default();
    let deleted = herald(
        &setup,
        &world,
        &[
            "approve-token",
            "delete",
            "--source",
            "lab",
            "--person",
            "ada",
        ],
    );
    assert_eq!(
        (deleted.code, deleted.out.as_str(), deleted.err.as_str()),
        (
            DONE,
            "herald keeps no Approve token of ada's for lab.\n",
            ""
        )
    );
    for (source, person, said) in [
        ("lab", "bo", "[people] names nobody by that name\n"),
        (
            "cli",
            "ada",
            "the source approves with no stored token; give it approve = \"as-person\" and approve_token\n",
        ),
        ("gone", "ada", "no source is named \"gone\"\n"),
    ] {
        let refused = herald(
            &setup,
            &world,
            &[
                "approve-token",
                "delete",
                "--source",
                source,
                "--person",
                person,
            ],
        );
        assert_eq!((refused.code, refused.err.as_str()), (STOPPED, said));
    }
}

/// What `herald approve-token store` does for ada on `lab` in `world`, the
/// token given on standard input as `input`, and what it printed.
fn stored_from(setup: &Setup, world: &World, input: &str) -> (Result<u8, String>, String) {
    let path = setup
        .directory
        .path()
        .join("herald.toml")
        .display()
        .to_string();
    let config = crate::read(&path, &setup.vars).unwrap();
    let connect =
        |_: herald_ports::Base<'_>, _: &herald_ports::Outbound| Ok(Connection::new(world.clone()));
    let unscoped = |_: &str, _: &herald_ports::Outbound| Ok(Connection::new(world.clone()));
    let connector = Connector::new(&connect, &unscoped);
    let asked = crate::cli::Tokening::Store {
        source: "lab".to_owned(),
        person: "ada".to_owned(),
    };
    let mut out = Vec::new();
    let done = on_tokio(crate::approve_token::tokening(
        &config,
        &setup.vars,
        &connector,
        (&asked, &mut input.as_bytes()),
        &mut out,
    ))
    .map_err(|why| why.to_string());
    (done, String::from_utf8(out).unwrap())
}

#[test]
fn the_operator_stores_a_person_s_approve_token_from_standard_input_and_is_told_when_it_ends() {
    let world = World::default();
    let answered = |path: &str, body: serde_json::Value| {
        world
            .state
            .lock()
            .unwrap()
            .forge
            .insert(path.to_owned(), (200, body.to_string()));
    };
    answered("/user", serde_json::json!({ "id": 42, "username": "ada" }));
    let paged = tokened();
    assert_eq!(
        stored_from(&paged, &world, "glpat-approve\n"),
        (
            Ok(DONE),
            "herald keeps ada's Approve token for lab, sealed.\n".to_owned()
        )
    );
    let keyless = stored_from(&setup(TOKENED), &world, "glpat-approve\n").0;
    assert!(
        keyless
            .err()
            .unwrap_or_default()
            .starts_with("the source's approve key could not be read")
    );
    assert_eq!(
        stored_from(&paged, &world, "two words\n").0,
        Err(herald_flows::APPROVE_TOKEN_UNSHAPED.to_owned())
    );
    answered(
        "/personal_access_tokens/self",
        serde_json::json!({ "name": "approve", "scopes": [], "active": true, "expires_at": "2027-06-30", "user_id": 42 }),
    );
    let mut expiring = setup(&TOKENED.replace(
        "approve_token = { key = { secret = \"HERALD_APPROVE_KEY\" } }",
        "approve_token = { key = { secret = \"HERALD_APPROVE_KEY\" }, expiry = true }",
    ));
    expiring
        .vars
        .insert("HERALD_APPROVE_KEY".to_owned(), "approve-key".to_owned());
    assert_eq!(
        stored_from(&expiring, &world, "glpat-approve\n"),
        (
            Ok(DONE),
            "herald keeps ada's Approve token for lab, sealed; GitLab says it ends at 2027-06-30T00:00:00Z.\n"
                .to_owned()
        )
    );
}
