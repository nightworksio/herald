//! The gitlab-branch store over a model of GitLab's APIs.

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
    use herald_store_gitlab_branch::{GitLabBranchKind, StoreOptions};
    use lunarlight_forge::Forge;

    use crate::stored::forge::{Holds, Model};
    use crate::stored::{TOKEN, is_a_store, keeps_on, opened, says_why_it_does_not_open};

    const API: &str = "https://gitlab.example/api/v4";
    const OLD: &str = include_str!("../../herald-records/tests/old/versions.json");

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    fn options(repository: &str) -> StoreOptions {
        StoreOptions {
            repository: Some(repository.to_owned()),
            branch: None,
            token: secret(TOKEN),
            api: Some(format!("{API}/")),
            key: secret("HERALD_STORE_KEY"),
        }
    }

    #[test]
    fn a_branch_of_an_empty_project_is_a_store_and_asks_what_its_kind_declares() {
        let model = Model::new(Forge::GitLab, API, "group/sub/project");
        is_a_store::<GitLabBranchKind>(&options("group/sub/project"), &model, Holds::Nothing, OLD);
    }

    #[test]
    fn a_store_that_does_not_open_says_why() {
        let model = Model::new(Forge::GitLab, API, "group/sub/project");
        says_why_it_does_not_open::<GitLabBranchKind>(&options("group/sub/project"), &model);
        let refused = opened::<GitLabBranchKind>(&options("project"), &model)
            .err()
            .unwrap();
        assert!(
            refused.starts_with("the gitlab-branch store could not be opened: "),
            "{refused}"
        );
        let unreached = StoreOptions {
            api: Some("not a url".to_owned()),
            ..options("group/sub/project")
        };
        let refused = opened::<GitLabBranchKind>(&unreached, &model)
            .err()
            .unwrap();
        assert!(
            refused.starts_with("the gitlab-branch store could not be opened: "),
            "{refused}"
        );
    }

    #[test]
    fn a_branch_named_otherwise_is_not_herald_state() {
        let model = Model::new(Forge::GitLab, API, "group/sub/project");
        keeps_on::<GitLabBranchKind>(&options("group/sub/project"), &model);
        let elsewhere = StoreOptions {
            branch: Some("state".to_owned()),
            ..options("group/sub/project")
        };
        opened::<GitLabBranchKind>(&elsewhere, &model).unwrap();
        assert!(
            model.asked().last().unwrap().contains("state"),
            "{:?}",
            model.asked()
        );
    }
}
