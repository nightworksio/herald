//! The git-branch store over a model of GitHub's APIs.

#[cfg(test)]
#[allow(
    dead_code,
    reason = "a store asks of the model of the forges what its own forge answers"
)]
mod stored;

#[cfg(test)]
mod conformance {
    use herald_core::SecretRef;
    use herald_store_git_branch::{GitBranchKind, StoreOptions};
    use lunarlight_forge::Forge;

    use crate::stored::forge::{Holds, Model};
    use crate::stored::{TOKEN, is_a_store, keeps_on, opened, says_why_it_does_not_open};

    const OLD: &str = include_str!("../../herald-records/tests/old/files.json");

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    fn options(api: Option<&str>) -> StoreOptions {
        StoreOptions {
            repository: Some("cli/cli".to_owned()),
            branch: None,
            token: Some(secret(TOKEN)),
            api: api.map(ToOwned::to_owned),
            key: secret("HERALD_STORE_KEY"),
        }
    }

    #[test]
    fn a_branch_on_github_or_a_server_of_its_own_is_a_store_and_asks_what_its_kind_declares() {
        for api in [None, Some("https://ghe.example/api/v3")] {
            let model = Model::new(
                Forge::GitHub,
                api.unwrap_or("https://api.github.com"),
                "cli/cli",
            );
            is_a_store::<GitBranchKind>(&options(api), &model, Holds::Others, OLD);
        }
    }

    #[test]
    fn a_store_that_does_not_open_says_why() {
        let model = Model::new(Forge::GitHub, "https://api.github.com", "cli/cli");
        says_why_it_does_not_open::<GitBranchKind>(&options(None), &model);
        let unnamed = StoreOptions {
            repository: Some("cli".to_owned()),
            ..options(None)
        };
        let refused = opened::<GitBranchKind>(&unnamed, &model).err().unwrap();
        assert!(
            refused.starts_with("the git-branch store could not be opened: "),
            "{refused}"
        );
        let unreached = options(Some("not a url"));
        let refused = opened::<GitBranchKind>(&unreached, &model).err().unwrap();
        assert!(
            refused.starts_with("the git-branch store could not be opened: "),
            "{refused}"
        );
    }

    #[test]
    fn the_run_s_own_repository_and_token_are_used_where_none_is_named() {
        let own = StoreOptions {
            repository: None,
            token: None,
            ..options(None)
        };
        let model = Model::new(Forge::GitHub, "https://api.github.com", "o/r");
        keeps_on::<GitBranchKind>(&own, &model);
    }
}
