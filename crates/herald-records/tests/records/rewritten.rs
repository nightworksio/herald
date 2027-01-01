//! What an earlier herald kept on a branch, rewritten as the store opens.
//! `old/files.json` is what the git-branch and forgejo-branch stores of
//! herald 0.3.1 left on their branch after the conformance suite, each file
//! by its path, and `old/versions.json` what its gitlab-branch store left.

use std::collections::BTreeMap;

use herald_core::RouteId;
use herald_ports::{
    Announcements as _, Keeper as _, Pins as _, RecordOptions, Schedules as _, StoreError,
};
use herald_records::RecordBackend as _;
use herald_testing::tried_once;
use lunarlight_crypto::{Hash, SharedKey, encode_base64, hmac};
use lunarlight_forge::Forge;
use lunarlight_secret::Secret;
use serde_json::json;

use crate::branch::{FORGES, Kept, block, model, opened, opening};
use crate::forge::{Holds, Model};

type Old = BTreeMap<String, String>;

const FILES: &str = include_str!("../old/files.json");
const VERSIONS: &str = include_str!("../old/versions.json");

/// The records an earlier herald left, each by its path.
fn records() -> Old {
    serde_json::from_str(FILES).unwrap()
}

/// The files an earlier herald kept them in on `forge`.
fn golden(forge: Forge) -> Old {
    match forge {
        Forge::GitLab => serde_json::from_str(VERSIONS).unwrap(),
        Forge::GitHub | Forge::Forgejo => records(),
    }
}

fn options() -> RecordOptions {
    RecordOptions {
        seal: Some(Secret::named("HERALD_STORE_KEY", "golden")),
        ..RecordOptions::default()
    }
}

fn kept(forge: Forge) -> Model {
    let model = model(forge);
    model.put([("README.md", "what this is")]);
    model.put(golden(forge));
    model
}

fn open(forge: Forge, model: &Model) -> Result<Kept, String> {
    opened(forge, model, options()).map_err(|error| error.to_string())
}

/// The files `forge` keeps the record `path` in, holding `text` at first.
fn first(forge: Forge, path: &str, text: &str) -> Vec<(String, String)> {
    match forge {
        Forge::GitLab => vec![
            (format!("{path}/born"), String::new()),
            (format!("{path}/1"), text.to_owned()),
        ],
        Forge::GitHub | Forge::Forgejo => vec![(path.to_owned(), text.to_owned())],
    }
}

/// A record of the shape every sealed one has, saying `record`.
fn sealed(record: &str) -> String {
    json!({"record": record, "seal": ""}).to_string()
}

/// The paths on the branch that no store of Lunarlight's keeps.
fn left(model: &Model) -> Vec<String> {
    let files = model.files().into_keys();
    files.filter(|path| !path.starts_with('_')).collect()
}

/// Whether `store` holds every one of `records` as it was, and no other.
fn holds(store: &Kept, model: &Model, records: &Old) {
    for (path, record) in records {
        let read = block(store.records().read(path)).unwrap();
        assert_eq!(
            read.map(|read| String::from_utf8(read.bytes).unwrap())
                .as_ref(),
            Some(record),
            "{path}"
        );
    }
    let values = model.files().into_keys();
    let values = values.filter(|path| path.ends_with("/value")).count();
    assert_eq!(values, records.len());
}

#[test]
fn every_record_an_earlier_herald_kept_is_read_where_it_was_under_the_same_seal() {
    for forge in FORGES {
        let model = kept(forge);
        let store = open(forge, &model).unwrap();
        holds(&store, &model, &records());
        assert_eq!(left(&model), ["README.md"], "{forge}");
        assert!(
            model
                .messages()
                .iter()
                .all(|message| message == "herald: the records rewritten"),
            "{forge}"
        );
        assert!(
            !block(store.every_schedule()).unwrap().is_empty(),
            "{forge}"
        );
        assert!(!block(store.every_latest()).unwrap().is_empty(), "{forge}");
        assert_eq!(store.skipped(), Vec::<String>::new(), "{forge}");
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
        model.unasked();
        open(forge, &model).unwrap();
        let mut listed: Vec<String> = model
            .asked()
            .iter()
            .filter_map(|line| line.split('?').next().map(ToOwned::to_owned))
            .collect();
        listed.dedup();
        assert_eq!(
            listed.len(),
            1,
            "{forge}: a branch once rewritten: {listed:?}"
        );
    }
}

#[test]
fn more_records_than_are_read_at_once_are_all_moved() {
    for forge in FORGES {
        let model = model(forge);
        let records: Old = (0..230)
            .map(|index| (format!("notes/{index}.json"), sealed(&index.to_string())))
            .collect();
        for (path, record) in &records {
            model.put(first(forge, path, record));
        }
        let store = open(forge, &model).unwrap();
        holds(&store, &model, &records);
        assert_eq!(left(&model), Vec::<String>::new(), "{forge}");
        let queries = model.asked();
        let queries = queries.iter().filter(|line| line.contains("graphql"));
        if forge == Forge::GitHub {
            let commits = model.messages().len();
            assert_eq!(
                queries.count(),
                3 + 2 * commits,
                "a query of each 100 files, and a read and a commit of each part of the rewrite"
            );
        }
    }
}

#[test]
fn a_rewrite_stopped_after_any_commit_or_answer_is_finished_by_the_next_opening() {
    for forge in FORGES {
        let whole = kept(forge);
        open(forge, &whole).unwrap();
        let commits = u64::try_from(whole.messages().len()).unwrap();
        for made in 0..commits {
            let model = kept(forge).with(|state| state.commits_left = Some(made));
            let refused = open(forge, &model).unwrap_err();
            assert!(
                refused.contains("the rewrite stopped"),
                "{forge} {made}: {refused}"
            );
            model.state().commits_left = None;
            let store = open(forge, &model).unwrap();
            holds(&store, &model, &records());
            assert_eq!(left(&model), ["README.md"], "{forge} {made}");
        }
        let answers = u64::try_from(whole.asked().len()).unwrap();
        for answered in (0..answers).step_by(7).chain([answers - 1]) {
            let model = kept(forge).with(|state| state.answers_left = Some(answered));
            assert!(open(forge, &model).is_err(), "{forge} {answered}");
            model.state().answers_left = None;
            let store = open(forge, &model).unwrap();
            holds(&store, &model, &records());
            assert_eq!(left(&model), ["README.md"], "{forge} {answered}");
        }
    }
}

#[test]
fn a_token_that_only_reads_refuses_old_records_and_opens_a_branch_with_none() {
    for forge in FORGES {
        let model = kept(forge).with(|state| state.reads_only = true);
        let before = model.files();
        let refused = open(forge, &model).unwrap_err();
        assert!(
            refused.starts_with(
                "the store could not be reached: the branch herald-state of o/r holds records as an earlier herald kept them, which herald rewrites before it reads any, and the rewrite stopped: "
            ),
            "{forge}: {refused}"
        );
        assert!(
            refused.ends_with(
                "; give the store a token that may write the branch and run herald again, which goes on from what is rewritten"
            ),
            "{forge}: {refused}"
        );
        assert!(!refused.contains("hunter2"), "{forge}: {refused}");
        assert_eq!(model.files(), before, "{forge}");
        let mut listings: Vec<String> = model
            .asked()
            .into_iter()
            .filter(|line| {
                line.contains("trees/herald-state") || line.contains("/repository/tree?")
            })
            .collect();
        let asked = listings.len();
        listings.sort_unstable();
        listings.dedup();
        assert_eq!(
            listings.len(),
            asked,
            "{forge}: a refusal is not tried again"
        );
        model.state().reads_only = false;
        open(forge, &model).unwrap();
        model.state().reads_only = true;
        assert!(open(forge, &model).is_ok(), "{forge}");
    }
}

#[test]
fn a_rewrite_that_loses_a_race_is_tried_as_often_as_the_store_says() {
    for forge in FORGES {
        let raced = |busy: usize| kept(forge).with(|state| state.busy = busy);
        assert!(open(forge, &raced(1)).is_ok(), "{forge}");
        let once = RecordOptions {
            seal: options().seal,
            ..tried_once()
        };
        let model = raced(3);
        let refused = opened(forge, &model, once.clone()).unwrap_err();
        assert!(
            matches!(refused, StoreError::Unavailable { .. }),
            "{forge}: {refused}"
        );
        assert!(opened(forge, &kept(forge), once).is_ok(), "{forge}");
        assert!(open(forge, &raced(1_000)).is_err(), "{forge}");
    }
}

#[test]
fn an_old_file_written_while_it_is_moved_is_moved_as_it_was_written() {
    for forge in FORGES {
        let path = "notes/k.json";
        let model = model(forge);
        model.put(first(forge, path, &sealed("before")));
        let landing = match forge {
            Forge::GitLab => vec![
                (format!("{path}/2"), Some(sealed("after").into_bytes())),
                (format!("{path}/1"), None),
            ],
            Forge::GitHub | Forge::Forgejo => {
                vec![(path.to_owned(), Some(sealed("after").into_bytes()))]
            }
        };
        model.state().landing = Some(landing);
        let store = open(forge, &model).unwrap();
        let read = block(store.records().read(path)).unwrap().unwrap();
        assert_eq!(read.bytes, sealed("after").into_bytes(), "{forge}");
        assert_eq!(left(&model), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_record_another_writes_anew_while_each_attempt_moves_it_stops_the_rewrite() {
    let model = model(Forge::GitHub);
    let place = "_notes/_k%2Ejson/value";
    model.put(first(Forge::GitHub, "notes/k.json", &sealed("old")));
    model.put([(place, format!("{}\nfirst", "1".repeat(32)))]);
    let landing = |stamp: &str, value: &str| {
        vec![(
            place.to_owned(),
            Some(format!("{}\n{value}", stamp.repeat(32)).into_bytes()),
        )]
    };
    let changes = vec![landing("2", "second"), landing("3", "third")];
    model.state().landing_at = Some((place.to_owned(), changes));
    let once = RecordOptions {
        seal: options().seal,
        ..tried_once()
    };
    let refused = opened(Forge::GitHub, &model, once).unwrap_err().to_string();
    assert!(
        refused.contains("records kept changing while herald moved them"),
        "{refused}"
    );
}

#[test]
fn a_record_the_store_holds_already_stands_and_its_old_files_go() {
    for forge in FORGES {
        let model = kept(forge);
        let store = open(forge, &model).unwrap();
        block(store.put_pinned(&RouteId::new("later"), "1")).unwrap();
        let stands = block(store.records().read("pins/later.json")).unwrap();
        model.put(first(forge, "pins/later.json", &sealed("older")));
        model.put(first(forge, "pins/missed.json", &sealed("missed")));
        for options in [
            options(),
            RecordOptions {
                attempts: tried_once().attempts,
                ..options()
            },
        ] {
            let again = opened(forge, &model, options).unwrap();
            assert_eq!(
                block(again.records().read("pins/later.json"))
                    .unwrap()
                    .map(|read| read.bytes),
                stands.as_ref().map(|read| read.bytes.clone()),
                "{forge}"
            );
            assert!(
                block(again.records().read("pins/missed.json"))
                    .unwrap()
                    .is_some(),
                "{forge}"
            );
            assert_eq!(left(&model), ["README.md"], "{forge}");
            model.put(first(forge, "pins/later.json", &sealed("older")));
        }
    }
}

#[test]
fn a_file_another_wrote_where_a_record_is_to_go_refuses_the_store_naming_the_record() {
    for forge in FORGES {
        let model = model(forge);
        model.put(first(forge, "notes/k.json", &sealed("kept")));
        model.put([("_notes/_k%2Ejson/value", "not herald's")]);
        let before = model.files();
        let refused = open(forge, &model).unwrap_err();
        assert!(
            refused.contains("notes/k.json is kept where a file herald did not write stands"),
            "{forge}: {refused}"
        );
        assert_eq!(model.files(), before, "{forge}");
    }
}

#[test]
fn a_record_s_new_place_the_forge_fails_to_read_stops_the_rewrite_without_naming_another_s_file() {
    let model = model(Forge::GitHub);
    model.put(first(Forge::GitHub, "notes/k.json", &sealed("kept")));
    model.put([("_notes/_k%2Ejson/value", "not herald's")]);
    model.state().answering = Some((
        "/contents/_notes/_k%252Ejson/value".to_owned(),
        500,
        json!({}),
    ));
    let refused = open(Forge::GitHub, &model).unwrap_err();
    assert!(refused.contains("the rewrite stopped"), "{refused}");
    assert!(!refused.contains("did not write stands"), "{refused}");
}

#[test]
fn a_file_that_is_no_sealed_record_is_left_as_it_is() {
    for forge in FORGES {
        let model = model(forge);
        let mut others = vec![
            ("docs/guide.json".to_owned(), sealed("not a record's place")),
            ("notes/deep/readme.md".to_owned(), sealed("no .json")),
            ("rules.json".to_owned(), sealed("no record's name")),
            ("standings.yaml".to_owned(), String::new()),
        ];
        others.extend(first(forge, "notes/plain.json", "{\"version\":1}"));
        others.extend(first(forge, "notes/binary.json", "\u{0}"));
        if forge == Forge::GitLab {
            others.push(("notes/k.json/readme".to_owned(), String::new()));
            others.push(("notes/k.json/01".to_owned(), sealed("no version")));
            others.push(("notes/k.json/0".to_owned(), sealed("no version")));
            others.push(("notes/k.json/7/deeper".to_owned(), sealed("no version")));
            others.push(("notes/k/born".to_owned(), String::new()));
            others.push(("recalls.json".to_owned(), sealed("a file, not a directory")));
        } else {
            others.push((
                "recalls.json/1".to_owned(),
                sealed("a directory, not a file"),
            ));
        }
        model.put(others.clone());
        let before = model.files();
        let store = open(forge, &model).unwrap();
        assert_eq!(model.files(), before, "{forge}");
        assert_eq!(model.messages(), Vec::<String>::new(), "{forge}");
        model.state().reads_only = true;
        assert!(
            open(forge, &model).is_ok(),
            "{forge}: nothing is to be moved"
        );
        drop(store);
    }
}

#[test]
fn a_link_is_no_record_and_an_executable_file_is() {
    for forge in FORGES {
        let model = model(forge);
        let files = first(forge, "notes/k.json", &sealed("kept"));
        for (path, _) in &files {
            model.state().modes.insert(path.clone(), "100755");
        }
        model.put(files);
        let link = match forge {
            Forge::GitLab => "notes/l.json/1",
            Forge::GitHub | Forge::Forgejo => "notes/l.json",
        };
        model.state().modes.insert(link.to_owned(), "120000");
        model.put([(link, sealed("elsewhere"))]);
        open(forge, &model).unwrap();
        assert_eq!(left(&model), [link], "{forge}");
    }
}

#[test]
fn a_record_longer_than_herald_reads_is_left_and_one_past_a_megabyte_is_moved() {
    for forge in FORGES {
        let model = model(forge);
        model.put(first(
            forge,
            "notes/long.json",
            &sealed(&"x".repeat(9 << 20)),
        ));
        if forge == Forge::GitHub {
            model.put(first(
                forge,
                "notes/large.json",
                &sealed(&"x".repeat(1_500_000)),
            ));
        }
        open(forge, &model).unwrap();
        assert!(
            left(&model)
                .iter()
                .all(|path| path.starts_with("notes/long.json")),
            "{forge}"
        );
    }
}

#[test]
fn a_record_read_alone_that_the_forge_fails_to_answer_stops_the_rewrite() {
    let model = model(Forge::GitHub);
    model.put(first(
        Forge::GitHub,
        "notes/large.json",
        &sealed(&"x".repeat(1_500_000)),
    ));
    model.state().answering = Some(("large.json".to_owned(), 500, json!({})));
    assert!(open(Forge::GitHub, &model).is_err());
    assert_eq!(left(&model).len(), 1);
    model.state().answering = None;
    open(Forge::GitHub, &model).unwrap();
    assert_eq!(left(&model), Vec::<String>::new());
}

#[test]
fn a_record_sealed_by_another_key_is_moved_as_it_is_and_named_as_skipped() {
    for forge in FORGES {
        let model = model(forge);
        model.put(first(forge, "schedules/k.json", &sealed("{}")));
        let store = open(forge, &model).unwrap();
        assert_eq!(block(store.every_schedule()), Ok(Vec::new()), "{forge}");
        assert_eq!(store.skipped(), ["schedules/k.json"], "{forge}");
        assert_eq!(left(&model), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_record_of_several_versions_is_its_newest() {
    let model = model(Forge::GitLab);
    let path = "notes/k.json";
    model.put([(format!("{path}/born"), String::new())]);
    for version in [9, 10, 2] {
        model.put([(format!("{path}/{version}"), sealed(&version.to_string()))]);
    }
    let store = open(Forge::GitLab, &model).unwrap();
    let read = block(store.records().read(path)).unwrap().unwrap();
    assert_eq!(read.bytes, sealed("10").into_bytes());
    assert_eq!(left(&model), Vec::<String>::new());
}

#[test]
fn half_a_record_on_gitlab_refuses_the_store_and_says_what_mends_it() {
    let path = "notes/k.json";
    let sealed = sealed("half");
    for files in [
        vec![(format!("{path}/born"), String::new())],
        vec![(format!("{path}/1"), sealed.clone())],
        vec![
            (format!("{path}/1"), sealed.clone()),
            (format!("{path}/2"), sealed.clone()),
        ],
    ] {
        let model = model(Forge::GitLab);
        model.put(files);
        let before = model.files();
        let refused = open(Forge::GitLab, &model).unwrap_err();
        assert!(
            refused.contains(
                "notes/k.json is half a record, a born file without a version or a version without one; delete the directory notes/k.json from the branch, or put back what it lacks"
            ),
            "{refused}"
        );
        assert_eq!(model.files(), before);
    }
    let unsealed = model(Forge::GitLab);
    unsealed.put([(format!("{path}/1"), "a user's own")]);
    assert!(open(Forge::GitLab, &unsealed).is_ok());
}

#[test]
fn a_record_whose_born_file_is_longer_than_herald_reads_on_gitlab_is_half_a_record() {
    let model = model(Forge::GitLab);
    let path = "notes/k.json";
    model.put([(format!("{path}/born"), "x".repeat(9 << 20))]);
    for version in [1, 2] {
        model.put([(format!("{path}/{version}"), sealed(&version.to_string()))]);
    }
    let before = model.files();
    let refused = open(Forge::GitLab, &model).unwrap_err();
    assert!(
        refused.contains("notes/k.json is half a record"),
        "{refused}"
    );
    assert_eq!(model.files(), before);
}

#[test]
fn a_record_alone_on_gitlab_is_read_with_one_request_for_both_its_files() {
    let model = model(Forge::GitLab);
    model.put(first(Forge::GitLab, "notes/k.json", &sealed("kept")));
    open(Forge::GitLab, &model).unwrap();
    let asked = model.asked();
    let files: Vec<&String> = asked
        .iter()
        .filter(|line| line.contains("/repository/files/"))
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
}

#[test]
fn a_github_token_that_may_not_use_graphql_rewrites_through_the_rest_api() {
    let model = kept(Forge::GitHub).with(|state| state.graphql = Some(403));
    let store = open(Forge::GitHub, &model).unwrap();
    holds(&store, &model, &records());
    assert_eq!(left(&model), ["README.md"]);
    let failing = kept(Forge::GitHub).with(|state| state.graphql = Some(502));
    let refused = open(Forge::GitHub, &failing).unwrap_err();
    assert!(refused.contains("the rewrite stopped"), "{refused}");
    let asked = failing.asked();
    assert!(
        !asked.iter().any(|line| line.contains("/contents/")),
        "{asked:?}"
    );
}

#[test]
fn two_runs_that_rewrite_at_once_leave_each_record_in_one_place() {
    for forge in FORGES {
        let model = kept(forge);
        let runs = [(); 2].map(|()| opening(forge, &model, options()));
        let opened = block(futures_util::future::join_all(runs));
        assert!(opened.iter().any(Result::is_ok), "{forge}");
        let store = open(forge, &model).unwrap();
        holds(&store, &model, &records());
        assert_eq!(left(&model), ["README.md"], "{forge}");
    }
}

#[test]
fn github_answering_the_branch_late_is_read_as_the_store_left_it_and_never_as_empty() {
    let model = kept(Forge::GitHub);
    model.state().stand_still();
    let store = open(Forge::GitHub, &model).unwrap();
    holds(&store, &model, &records());
    let listed = block(store.records().list("ledger")).unwrap();
    assert_ne!(listed, Vec::<String>::new());
    let refused = open(Forge::GitHub, &model).unwrap_err();
    assert!(refused.contains("the rewrite stopped"), "{refused}");
    model.state().still = None;
    assert!(open(Forge::GitHub, &model).is_ok());
}

#[test]
fn a_branch_listed_in_part_or_gone_meanwhile_is_never_read_as_one_with_no_old_records() {
    let cut = kept(Forge::GitHub).with(|state| state.truncated = true);
    let refused = open(Forge::GitHub, &cut).unwrap_err();
    assert!(
        refused.contains("the branch holds more files than herald reads"),
        "{refused}"
    );
    for forge in FORGES {
        let gone = model(forge).with(|state| state.holds = Holds::Others);
        assert!(open(forge, &gone).is_ok(), "{forge}");
        let lost = kept(forge);
        let branch = match forge {
            Forge::GitLab => "/repository/branches/herald-state",
            Forge::GitHub | Forge::Forgejo => "/branches/herald-state",
        };
        lost.state().answering = Some((branch.to_owned(), 404, json!({})));
        let refused = open(forge, &lost).unwrap_err();
        assert!(
            refused.contains("the branch was listed and is not there"),
            "{forge}: {refused}"
        );
        let unread = kept(forge);
        let reading = match forge {
            Forge::GitLab => "/repository/files/",
            Forge::GitHub => "graphql",
            Forge::Forgejo => "/contents/",
        };
        let status = if forge == Forge::GitHub { 500 } else { 404 };
        unread.state().answering = Some((reading.to_owned(), status, json!({})));
        let refused = open(forge, &unread).unwrap_err();
        assert!(
            refused.contains("the rewrite stopped"),
            "{forge}: {refused}"
        );
    }
}

/// `record`, sealed at `path` with the key `key`.
fn sealed_at(path: &str, record: &str, key: &str) -> String {
    let key = SharedKey::from_text(&Secret::named("HERALD_STORE_KEY", key)).unwrap();
    let message = [path.as_bytes(), &[0], record.as_bytes()].concat();
    let seal = encode_base64(&hmac(&key, Hash::Sha256, &message));
    json!({"record": record, "seal": seal}).to_string()
}

#[test]
fn a_record_whose_name_is_shortened_is_moved_to_that_name_and_sealed_for_it() {
    for forge in FORGES {
        let model = model(forge);
        let (route, other) = ("r".repeat(400), "o".repeat(400));
        let [path, another] = [&route, &other].map(|name| format!("pins/{name}.json"));
        let record = r#"{"version":4,"record":"post"}"#;
        model.put(first(forge, &path, &sealed_at(&path, record, "golden")));
        model.put(first(
            forge,
            &another,
            &sealed_at(&another, record, "another"),
        ));
        let store = open(forge, &model).unwrap();
        assert_eq!(
            block(store.pinned(&RouteId::new(&route))),
            Ok(Some("post".to_owned())),
            "{forge}"
        );
        let shortened = format!("pins/~~{}.json", herald_core::digest(&route));
        assert_eq!(
            block(store.records().list("pins")),
            Ok(vec![shortened]),
            "{forge}"
        );
        assert!(
            left(&model).iter().all(|file| file.starts_with(&another)),
            "{forge}: {:?}",
            left(&model)
        );
        assert!(!left(&model).is_empty(), "{forge}");
        assert_eq!(block(store.pinned(&RouteId::new(&other))), Ok(None));
    }
}

#[test]
fn a_record_whose_name_is_shortened_stays_where_it_is_where_the_store_has_no_key() {
    let model = model(Forge::GitHub);
    let path = format!("pins/{}.json", "r".repeat(400));
    model.put([(path.as_str(), sealed("post"))]);
    opened(Forge::GitHub, &model, RecordOptions::default()).unwrap();
    assert_eq!(left(&model), [path]);
}
