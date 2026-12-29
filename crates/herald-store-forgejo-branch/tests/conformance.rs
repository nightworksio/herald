//! The forgejo-branch store over a model of Forgejo's APIs.

#[cfg(test)]
#[allow(
    dead_code,
    reason = "a store asks of the model of the forges what its own forge answers"
)]
#[path = "../../herald-store-git-branch/tests/stored/mod.rs"]
mod stored;

#[cfg(test)]
mod conformance {
    use herald_core::SecretRef;
    use herald_store_forgejo_branch::{ForgejoBranchKind, StoreOptions};
    use lunarlight_forge::Forge;

    use crate::stored::forge::{Holds, Model};
    use crate::stored::{TOKEN, is_a_store, keeps_on, opened, says_why_it_does_not_open};

    const API: &str = "https://forge.example/api/v1";
    const OLD: &str = include_str!("../../herald-records/tests/old/files.json");

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    fn options(repository: &str) -> StoreOptions {
        StoreOptions {
            repository: Some(repository.to_owned()),
            branch: None,
            token: Some(secret(TOKEN)),
            api: Some(format!("{API}/")),
            key: secret("HERALD_STORE_KEY"),
        }
    }

    #[test]
    fn a_branch_of_an_empty_repository_is_a_store_and_asks_what_its_kind_declares() {
        let model = Model::new(Forge::Forgejo, API, "o/r");
        is_a_store::<ForgejoBranchKind>(&options("o/r"), &model, Holds::Nothing, OLD);
    }

    #[test]
    fn a_store_that_does_not_open_says_why() {
        let model = Model::new(Forge::Forgejo, API, "o/r");
        says_why_it_does_not_open::<ForgejoBranchKind>(&options("o/r"), &model);
        let refused = opened::<ForgejoBranchKind>(&options("r"), &model)
            .err()
            .unwrap();
        assert!(
            refused.starts_with("the forgejo-branch store could not be opened: "),
            "{refused}"
        );
        let unreached = StoreOptions {
            api: Some("not a url".to_owned()),
            ..options("o/r")
        };
        let refused = opened::<ForgejoBranchKind>(&unreached, &model)
            .err()
            .unwrap();
        assert!(
            refused.starts_with("the forgejo-branch store could not be opened: "),
            "{refused}"
        );
    }

    #[test]
    fn a_branch_named_otherwise_is_not_herald_state() {
        let model = Model::new(Forge::Forgejo, API, "o/r");
        keeps_on::<ForgejoBranchKind>(&options("o/r"), &model);
        let elsewhere = StoreOptions {
            branch: Some("state".to_owned()),
            ..options("o/r")
        };
        opened::<ForgejoBranchKind>(&elsewhere, &model).unwrap();
        assert!(
            model.asked().last().unwrap().contains("state"),
            "{:?}",
            model.asked()
        );
    }
}
