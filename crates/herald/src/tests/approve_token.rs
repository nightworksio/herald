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
