//! The store kept on a branch of GitHub, GitLab and Forgejo, over a model
//! of each.

use herald_core::{Identity, Key, RouteId};
use herald_ports::{
    Ledger as _, Pins as _, RecordOptions, Schedules as _, Store as _, StoreError, Version, Written,
};
use herald_records::{Branch, BranchStore, RecordBackend as _, Seal, Wrote};
use herald_testing::{FakeSigner, store_conformance, tried_once};
use lunarlight_forge::{Api, Forge, Kind, Token};
use lunarlight_secret::Secret;
use serde_json::json;

use crate::forge::{BRANCH, Holds, Model};

pub(crate) const FORGES: [Forge; 3] = [Forge::GitHub, Forge::GitLab, Forge::Forgejo];

const API: &str = "https://forge.example/api";

pub(crate) fn block<T>(future: impl Future<Output = T>) -> T {
    pollster::block_on(future)
}

pub(crate) fn model(forge: Forge) -> Model {
    Model::new(forge, API, "o/r")
}

fn named(forge: Forge, repository: &str, name: Option<&str>) -> Result<Branch, Kind> {
    let token = Token::Access(Secret::named("STORE_TOKEN", "hunter2"));
    let api = Api::at(forge, API).unwrap().token(token).unwrap();
    Branch::new(api, repository, name).map_err(|error| error.reason())
}

pub(crate) type Kept = BranchStore<Model, FakeSigner>;

pub(crate) async fn opening(
    forge: Forge,
    model: &Model,
    options: RecordOptions,
) -> Result<Kept, StoreError> {
    let branch = named(forge, "o/r", None).unwrap();
    branch.opened(model.clone(), FakeSigner, options).await
}

pub(crate) fn opened(
    forge: Forge,
    model: &Model,
    options: RecordOptions,
) -> Result<Kept, StoreError> {
    block(opening(forge, model, options))
}

fn store(forge: Forge, model: &Model) -> Kept {
    opened(forge, model, RecordOptions::default()).unwrap()
}

fn key() -> Key {
    Key::derive(&RouteId::new("r"), &Identity::new("i"))
}

fn unavailable(reason: &str) -> StoreError {
    StoreError::Unavailable {
        reason: reason.to_owned(),
    }
}

#[test]
fn a_branch_on_each_forge_passes_the_conformance_suite() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        assert_eq!(block(store_conformance(&store)), Ok(()), "{forge}");
        assert!(store.writes_one_at_a_time(), "{forge}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_store_with_nothing_to_rewrite_opens_with_one_listing_of_the_root() {
    let root = |forge| match forge {
        Forge::GitHub | Forge::Forgejo => "GET /repos/o/r/git/trees/herald-state",
        Forge::GitLab => "GET /projects/o%2Fr/repository/tree",
    };
    for forge in FORGES {
        let model = model(forge);
        model.put([("README.md", "what this is")]);
        block(store(forge, &model).put_pinned(&RouteId::new("r"), "1")).unwrap();
        model.unasked();
        store(forge, &model);
        let sent = model.asked();
        let asked: Vec<&str> = sent
            .iter()
            .filter_map(|one| one.split('?').next())
            .collect();
        assert_eq!(asked, [root(forge)], "{forge}");
    }
}

#[test]
fn each_write_is_one_commit_named_for_the_record_s_path() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        let route = RouteId::new("r");
        block(store.put_pinned(&route, "1")).unwrap();
        block(store.put_pinned(&route, "2")).unwrap();
        assert_eq!(block(store.pinned(&route)), Ok(Some("2".to_owned())));
        assert_eq!(
            model.messages(),
            ["herald: pins/r.json", "herald: pins/r.json"],
            "{forge}"
        );
        let marks = usize::from(forge == Forge::GitLab);
        let files = model.files();
        assert!(files.contains_key("_pins/_r%2Ejson/value"), "{forge}");
        assert_eq!(files.len(), 1 + marks, "{forge}: {files:?}");
    }
}

#[test]
fn a_missing_branch_is_made_with_a_readme_where_the_forge_makes_one_with_no_history() {
    for (forge, holds) in [
        (Forge::GitHub, Holds::Others),
        (Forge::GitLab, Holds::Nothing),
        (Forge::Forgejo, Holds::Nothing),
    ] {
        let model = model(forge).with(|state| state.holds = holds);
        let store = store(forge, &model);
        assert_eq!(block(store.pinned(&RouteId::new("r"))), Ok(None), "{forge}");
        assert_eq!(block(store.every_schedule()), Ok(Vec::new()), "{forge}");
        block(store.put_pinned(&RouteId::new("r"), "1")).unwrap();
        assert_eq!(
            model.messages(),
            ["herald: the state branch", "herald: pins/r.json"],
            "{forge}"
        );
        assert_eq!(
            model.files().get("README.md").map(Vec::as_slice),
            Some(&b"herald keeps its records on this branch, one directory per record.\n"[..]),
            "{forge}"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_repository_holding_other_branches_alone_says_how_the_branch_is_made() {
    for (forge, holds) in [(Forge::GitLab, "project"), (Forge::Forgejo, "repository")] {
        let model = model(forge).with(|state| state.holds = Holds::Others);
        let store = store(forge, &model);
        assert_eq!(
            block(store.put_pinned(&RouteId::new("r"), "1")),
            Err(unavailable(&format!(
                "{forge} found no {holds} o/r with a branch herald-state; make the branch once, with no history, such as with `git switch --orphan herald-state && git commit --allow-empty -m \"herald: the state branch\" && git push origin herald-state`"
            )))
        );
    }
}

#[test]
fn a_write_the_forge_refuses_says_what_it_said_and_never_the_token() {
    for forge in FORGES {
        let model = model(forge).with(|state| state.reads_only = true);
        let store = store(forge, &model);
        let error = block(store.put_pinned(&RouteId::new("r"), "1")).unwrap_err();
        let said = error.to_string();
        assert!(said.contains("403"), "{forge}: {said}");
        assert!(
            said.contains("Resource not accessible by personal access token"),
            "{forge}: {said}"
        );
        assert!(!said.contains("hunter2"), "{forge}: {said}");
        assert!(!said.contains("make the branch"), "{forge}: {said}");
    }
}

#[test]
fn a_github_repository_holding_no_commit_makes_no_branch_and_gives_no_advice() {
    let model = model(Forge::GitHub);
    let store = store(Forge::GitHub, &model);
    model.state().holds = Holds::Nothing;
    let error = block(store.put_pinned(&RouteId::new("r"), "1")).unwrap_err();
    assert!(!error.to_string().contains("make the branch"), "{error}");
}

#[test]
fn an_unreachable_forge_opens_no_store_and_is_an_unavailable_one() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        model.state().answers_left = Some(0);
        assert!(
            matches!(
                block(store.entry(&key())),
                Err(StoreError::Unavailable { .. })
            ),
            "{forge}"
        );
        let refused = opened(forge, &model, RecordOptions::default()).unwrap_err();
        assert!(
            matches!(&refused, StoreError::Unavailable { reason } if !reason.contains("rewrit")),
            "{forge}: {refused}"
        );
    }
}

#[test]
fn a_write_names_the_value_it_replaces_and_a_removal_the_one_it_removes() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        let records = store.records();
        let path = "ledger/k.json";
        assert_eq!(
            block(records.write(path, b"first", None)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            block(records.write(path, b"again", None)),
            Ok(Wrote::Conflict)
        );
        let read = block(records.read(path)).unwrap().unwrap();
        assert_eq!(read.bytes, b"first");
        assert_eq!(
            block(records.write(path, b"second", Some(&read.token))),
            Ok(Wrote::Written)
        );
        assert_eq!(
            block(records.write(path, b"lost", Some(&read.token))),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            block(records.remove(path, &read.token)),
            Ok(Wrote::Conflict)
        );
        let read = block(records.read(path)).unwrap().unwrap();
        assert_eq!(read.bytes, b"second");
        assert_eq!(block(records.remove(path, &read.token)), Ok(Wrote::Written));
        assert_eq!(block(records.read(path)), Ok(None));
        assert_eq!(
            block(records.remove(path, &read.token)),
            Ok(Wrote::Written),
            "a record already gone counts as removed"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_write_the_branch_moved_on_from_is_tried_again() {
    for forge in FORGES {
        let model = model(forge);
        let store = opened(forge, &model, tried_once()).unwrap();
        model.state().busy = 2;
        let entry = herald_core::Entry::new(key());
        assert_eq!(
            block(store.put_entry(&entry, None)),
            Ok(Written::Written(Version(1))),
            "{forge}"
        );
    }
}

#[test]
fn a_directory_past_a_thousand_records_is_listed_whole_and_one_cut_short_is_refused() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        let stamp = "0".repeat(32);
        model.put((0..1_001).map(|index| {
            (
                format!("_deliveries/_app%2E{index}%2Ejson/value"),
                format!("{stamp}\nx"),
            )
        }));
        let listed = block(store.records().list("deliveries")).unwrap();
        assert_eq!(listed.len(), 1_001, "{forge}");
        assert!(listed.contains(&"deliveries/app.1000.json".to_owned()));
        assert_eq!(block(store.records().list("notes")), Ok(Vec::new()));
        if forge == Forge::GitHub {
            model.state().truncated = true;
            assert!(matches!(
                block(store.records().list("deliveries")),
                Err(StoreError::Unavailable { .. })
            ));
        }
    }
}

#[test]
fn a_file_another_wrote_at_a_record_s_path_reads_as_corrupt_and_is_named_by_it() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        model.put([("_schedules/_a%2Ejson/value", "not herald's")]);
        let error = block(store.records().read("schedules/a.json")).unwrap_err();
        assert!(
            matches!(&error, StoreError::Corrupt { reason } if reason.starts_with("schedules/a.json: ")),
            "{forge}: {error}"
        );
        assert!(matches!(
            block(store.records().write("schedules/a.json", b"x", None)),
            Err(StoreError::Corrupt { reason }) if reason.starts_with("schedules/a.json: ")
        ));
        assert!(matches!(
            block(store.records().remove("schedules/a.json", "t")),
            Err(StoreError::Corrupt { reason }) if reason.starts_with("schedules/a.json: ")
        ));
        assert_eq!(block(store.every_schedule()), Ok(Vec::new()), "{forge}");
        assert_eq!(store.skipped(), ["schedules/a.json"], "{forge}");
    }
}

#[test]
fn a_file_longer_than_is_read_at_a_record_s_path_keeps_no_other_from_being_listed() {
    for forge in FORGES {
        let model = model(forge);
        let store = store(forge, &model);
        block(store.records().write("notes/kept.json", b"{}", None)).unwrap();
        model.put([("_notes/_planted%2Ejson/value", "x".repeat(9 << 20))]);
        let mut listed = block(store.records().list("notes")).unwrap();
        listed.sort_unstable();
        assert_eq!(listed, ["notes/kept.json", "notes/planted.json"], "{forge}");
        let kept = block(store.records().read("notes/kept.json")).unwrap();
        assert!(kept.is_some(), "{forge}");
        let error = block(store.records().read("notes/planted.json")).unwrap_err();
        assert!(
            matches!(&error, StoreError::Corrupt { reason } if reason.starts_with("notes/planted.json: ")),
            "{forge}: {error}"
        );
    }
}

#[test]
fn a_run_reads_what_it_wrote_though_github_answers_the_branch_late() {
    let model = model(Forge::GitHub);
    let store = store(Forge::GitHub, &model);
    model.state().stand_still();
    let entry = herald_core::Entry::new(key());
    for (expected, version) in [(None, 1), (Some(Version(1)), 2), (Some(Version(2)), 3)] {
        assert_eq!(
            block(store.put_entry(&entry, expected)),
            Ok(Written::Written(Version(version)))
        );
    }
    assert_eq!(
        block(store.records().list("ledger")).map(|listed| listed.len()),
        Ok(1)
    );
}

#[test]
fn a_record_another_store_removed_is_gone_for_the_store_that_made_it() {
    for forge in FORGES {
        let model = model(forge);
        let made = store(forge, &model);
        let other = store(forge, &model);
        for path in ["notes/read.json", "notes/listed.json"] {
            block(made.records().write(path, b"{}", None)).unwrap();
            let read = block(other.records().read(path)).unwrap().unwrap();
            assert_eq!(
                block(other.records().remove(path, &read.token)),
                Ok(Wrote::Written),
                "{forge}"
            );
        }
        assert_eq!(
            block(made.records().read("notes/read.json")),
            Ok(None),
            "{forge}"
        );
        assert_eq!(
            block(made.records().list("notes")),
            Ok(Vec::new()),
            "{forge}"
        );
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_branch_is_the_one_named_else_herald_state_of_a_repository_the_forge_names() {
    assert!(format!("{:?}", named(Forge::GitHub, "o/r", None)).contains(BRANCH));
    let other = named(Forge::GitHub, "o/r", Some("state")).unwrap();
    assert!(
        format!("{other:?}").contains(r#"name: "state""#),
        "{other:?}"
    );
    assert_eq!(
        named(Forge::GitHub, "o", None).map(|_| ()),
        Err(Kind::BadRepository)
    );
    let unnamed = named(Forge::GitHub, "o/r", Some("a..b")).unwrap();
    let refused = block(unnamed.opened(model(Forge::GitHub), FakeSigner, RecordOptions::default()));
    assert!(matches!(refused, Err(StoreError::Unavailable { .. })));
    let empty = named(Forge::GitHub, "o/r", Some("")).unwrap();
    let refused = block(empty.opened(model(Forge::GitHub), FakeSigner, RecordOptions::default()));
    assert!(refused.is_err());
}

#[test]
fn a_store_seals_its_records_as_its_options_say() {
    let model = model(Forge::GitHub);
    let options = RecordOptions {
        seal: Some(Secret::named("HERALD_STORE_KEY", "k")),
        ..RecordOptions::default()
    };
    let sealed = opened(Forge::GitHub, &model, options).unwrap();
    block(sealed.put_pinned(&RouteId::new("r"), "1")).unwrap();
    let other =
        store(Forge::GitHub, &model).sealed(Seal::new(Secret::named("HERALD_STORE_KEY", "other")));
    assert!(matches!(
        block(other.pinned(&RouteId::new("r"))),
        Err(StoreError::Corrupt { .. })
    ));
    assert_eq!(
        block(sealed.pinned(&RouteId::new("r"))),
        Ok(Some("1".to_owned()))
    );
    model.state().answering = Some(("/contents/".to_owned(), 500, json!({})));
    assert!(matches!(
        block(sealed.pinned(&RouteId::new("r"))),
        Err(StoreError::Unavailable { .. })
    ));
}

#[test]
fn an_earlier_path_that_a_forge_fails_to_answer_is_not_taken_to_hold_nothing() {
    let model = model(Forge::GitHub);
    let store = store(Forge::GitHub, &model);
    block(store.put_pinned(&RouteId::new("r"), "1")).unwrap();
    let earlier = || block(store.records().read_earlier("pins/r.json"));
    assert!(earlier().unwrap().is_some());
    model.state().answering = Some(("/contents/".to_owned(), 500, json!({})));
    assert!(matches!(earlier(), Err(StoreError::Unavailable { .. })));
}
