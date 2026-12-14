//! The gitlab-branch store against a model of GitLab's repository tree,
//! blobs, branches and commits APIs, answering as GitLab's own handlers
//! do, through the conformance suite every store passes.

#[cfg(test)]
#[allow(
    clippy::unused_async_trait_impl,
    reason = "the model answers at once, and is written as the async trait it fakes"
)]
mod conformance {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::{Arc, Mutex};

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use herald_core::{Identity, Key, RouteId};
    use herald_ports::{
        Http, HttpError, Ledger, Method, Pins, Request, Response, Schedules, StoreError,
        Subscriptions, Version, Written,
    };
    use herald_records::{RecordBackend, Wrote};
    use herald_store_gitlab_branch::{GitLabBranch, GitLabBranchKind, GitLabBranchStore};
    use herald_testing::store_conformance;
    use lunarlight_secret::Secret;
    use serde_json::{Value, json};

    const API: &str = "https://gitlab.example/api/v4";
    const PREFIX: &str = "https://gitlab.example/api/v4/projects/group%2Fsub%2Fproject";
    const TREE: &str = "/repository/tree?path=";
    const ASKED: &str = "&ref=herald-state&per_page=100&pagination=keyset";

    /// Whether the project holds the store's branch.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Branched {
        Held,
        Unmade,
        Empty,
    }

    #[derive(Debug)]
    struct Model {
        branch: Branched,
        files: BTreeMap<String, (String, Vec<u8>)>,
        made: u64,
        requests: Vec<String>,
        raced: u32,
        fail: Option<(String, u16, String)>,
        page: usize,
        unlinked: bool,
        pruned: bool,
        branches: Option<u16>,
    }

    impl Default for Model {
        fn default() -> Self {
            Self {
                branch: Branched::Held,
                files: BTreeMap::new(),
                made: 0,
                requests: Vec::new(),
                raced: 0,
                fail: None,
                page: 100,
                unlinked: false,
                pruned: false,
                branches: None,
            }
        }
    }

    #[derive(Debug, Clone, Default)]
    struct GitLab {
        model: Arc<Mutex<Model>>,
    }

    impl GitLab {
        fn of(model: Model) -> Self {
            Self {
                model: Arc::new(Mutex::new(model)),
            }
        }

        fn requests(&self) -> Vec<String> {
            self.model.lock().unwrap().requests.clone()
        }

        fn files(&self) -> Vec<String> {
            self.model.lock().unwrap().files.keys().cloned().collect()
        }

        fn with(&self, change: impl FnOnce(&mut Model)) {
            change(&mut self.model.lock().unwrap());
        }
    }

    fn answer(status: u16, body: &Value) -> Response {
        Response {
            status,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        }
    }

    fn message(status: u16, message: &str) -> Response {
        answer(status, &json!({ "message": message }))
    }

    fn file(path: &str, bytes: &[u8]) -> (String, (String, Vec<u8>)) {
        (path.to_owned(), (format!("blob-{path}"), bytes.to_vec()))
    }

    impl Model {
        fn inside(&self, directory: &str) -> Vec<Value> {
            let prefix = format!("{directory}/");
            let mut entries = BTreeSet::new();
            for (path, (id, _)) in &self.files {
                if let Some(rest) = path.strip_prefix(&prefix) {
                    entries.insert(match rest.split_once('/') {
                        Some((name, _)) => (name.to_owned(), "tree", format!("tree-{name}")),
                        None => (rest.to_owned(), "blob", id.clone()),
                    });
                }
            }
            entries
                .into_iter()
                .map(|(name, kind, id)| {
                    json!({ "id": id, "name": name, "type": kind, "path": format!("{prefix}{name}"), "mode": "100644" })
                })
                .collect()
        }

        fn tree(&self, asked: &str) -> Response {
            let Some((directory, rest)) = asked.split_once(ASKED) else {
                return message(400, "unasked");
            };
            let directory = directory.replace("%2F", "/");
            let start = match rest.strip_prefix("&page_token=t") {
                Some(start) => start.parse::<usize>().unwrap(),
                None if rest.is_empty() => 0,
                None => return message(400, "unasked"),
            };
            let entries = self.inside(&directory);
            if self.branch != Branched::Held || entries.is_empty() {
                return message(404, "404 Tree Not Found");
            }
            let end = entries.len().min(start + self.page);
            let mut response = answer(200, &Value::Array(entries[start..end].to_vec()));
            if end < entries.len() {
                let token = if self.unlinked {
                    String::new()
                } else {
                    format!("&page_token=t{end}")
                };
                response.headers.push((
                    "link".to_owned(),
                    format!("<{PREFIX}/repository/tree?id=1{token}&pagination=keyset&per_page=100>; rel=\"next\""),
                ));
            }
            response
        }

        fn blob(&self, id: &str) -> Response {
            match self
                .files
                .values()
                .find(|(held, _)| held == id && !self.pruned)
            {
                Some((_, bytes)) => Response {
                    status: 200,
                    headers: Vec::new(),
                    body: bytes.clone(),
                },
                None => message(404, "404 Blob Not Found"),
            }
        }

        fn commit(&mut self, body: &Value) -> Response {
            assert_eq!(body["branch"], "herald-state");
            assert_eq!(body["stats"], false);
            let actions = body["actions"].as_array().unwrap();
            let first = actions[0]["file_path"].as_str().unwrap();
            let record = first.rsplit_once('/').unwrap().0;
            assert_eq!(body["commit_message"], format!("herald: {record}"));
            match self.branch {
                Branched::Held => {}
                Branched::Unmade => {
                    return message(
                        400,
                        "You can only create or edit files when you are on a branch",
                    );
                }
                Branched::Empty => self.branch = Branched::Held,
            }
            if self.raced > 0 {
                self.raced -= 1;
                return message(400, "Could not update refs/heads/herald-state");
            }
            let mut files = self.files.clone();
            for action in actions {
                let path = action["file_path"].as_str().unwrap().to_owned();
                match action["action"].as_str().unwrap() {
                    "create" => {
                        assert_eq!(action["encoding"], "base64");
                        if files.contains_key(&path) {
                            return message(400, "A file with this name already exists");
                        }
                        self.made += 1;
                        let bytes = STANDARD
                            .decode(action["content"].as_str().unwrap())
                            .unwrap();
                        files.insert(path, (format!("sha{}", self.made), bytes));
                    }
                    "delete" => {
                        if files.remove(&path).is_none() {
                            return message(400, "A file with this name doesn't exist");
                        }
                    }
                    other => panic!("{other}"),
                }
            }
            self.files = files;
            answer(201, &json!({ "id": "c" }))
        }
    }

    impl Http for GitLab {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let mut model = self.model.lock().unwrap();
            let url = request.url.expose().to_string();
            let path = url
                .strip_prefix(PREFIX)
                .unwrap_or_else(|| panic!("{url} is not the project's"))
                .to_owned();
            model
                .requests
                .push(format!("{} {path}", request.method.as_str()));
            let header = |name: &str| {
                request
                    .headers
                    .iter()
                    .find(|(named, _)| named == name)
                    .map(|(_, value)| value.redacted())
            };
            assert_eq!(
                header("Authorization"),
                Some("Bearer [REDACTED:HERALD_STORE_TOKEN]".to_owned())
            );
            if let Some((method, status, body)) = model.fail.clone()
                && method == request.method.as_str()
            {
                return Ok(answer(
                    status,
                    &serde_json::from_str(&body).unwrap_or(Value::Null),
                ));
            }
            Ok(match request.method {
                Method::Get => {
                    if let Some(asked) = path.strip_prefix(TREE) {
                        model.tree(asked)
                    } else if let Some(branch) = path.strip_prefix("/repository/branches/") {
                        if let Some(status) = model.branches {
                            message(status, "")
                        } else if model.branch == Branched::Held && branch == "herald-state" {
                            answer(200, &json!({ "name": branch }))
                        } else {
                            message(404, "404 Branch Not Found")
                        }
                    } else if let Some(id) = path
                        .strip_prefix("/repository/blobs/")
                        .and_then(|rest| rest.strip_suffix("/raw"))
                    {
                        model.blob(id)
                    } else {
                        message(404, "404 Not Found")
                    }
                }
                Method::Post if path == "/repository/commits" => {
                    assert_eq!(header("Content-Type"), Some("application/json".to_owned()));
                    model.commit(&serde_json::from_slice(&request.body).unwrap())
                }
                _ => message(405, "405 Method Not Allowed"),
            })
        }
    }

    fn store(gitlab: GitLab) -> GitLabBranchStore<GitLab> {
        GitLabBranch::new(
            "group/sub/project",
            Secret::named("HERALD_STORE_TOKEN", "hunter2"),
            None,
            API,
        )
        .store(gitlab)
    }

    fn modelled(model: Model) -> GitLabBranchStore<GitLab> {
        store(GitLab::of(model))
    }

    fn key() -> Key {
        Key::derive(&RouteId::new("r"), &Identity::new("i"))
    }

    fn unavailable(reason: &str) -> StoreError {
        StoreError::Unavailable {
            reason: reason.to_owned(),
        }
    }

    fn block<T>(future: impl Future<Output = T>) -> T {
        pollster::block_on(future)
    }

    #[test]
    fn the_store_passes_the_conformance_suite_and_makes_its_branch_in_an_empty_project() {
        let gitlab = modelled(Model {
            branch: Branched::Empty,
            ..Model::default()
        });
        assert_eq!(block(store_conformance(&gitlab)), Ok(()));
        assert!(herald_ports::Store::writes_one_at_a_time(&gitlab));
    }

    #[test]
    fn each_request_the_store_makes_is_one_its_kind_declares() {
        let gitlab = GitLab::of(Model {
            branch: Branched::Empty,
            ..Model::default()
        });
        assert_eq!(block(store_conformance(&store(gitlab.clone()))), Ok(()));
        let permits = <GitLabBranchKind as herald_kinds::StoreKind>::PERMITS;
        let undeclared: Vec<String> = gitlab
            .requests()
            .into_iter()
            .filter(|request| {
                let (method, path) = request.split_once(' ').unwrap_or_default();
                let path = path.split('?').next().unwrap_or_default();
                !herald_kinds::declares(
                    permits,
                    method,
                    &format!("/projects/group%2Fsub%2Fproject{path}"),
                )
            })
            .collect();
        assert_eq!(undeclared, Vec::<String>::new());
    }

    #[test]
    fn a_project_holding_other_branches_but_not_the_store_s_says_how_to_make_it() {
        let gitlab = modelled(Model {
            branch: Branched::Unmade,
            ..Model::default()
        });
        assert_eq!(block(gitlab.pinned(&RouteId::new("r"))), Ok(None));
        assert_eq!(block(gitlab.every_schedule()), Ok(Vec::new()));
        assert_eq!(
            block(gitlab.put_pinned(&RouteId::new("r"), "1")),
            Err(unavailable(
                "GitLab found no project group/sub/project with a branch herald-state; make the branch once, with no history, such as with `git switch --orphan herald-state && git commit --allow-empty -m \"herald: the state branch\" && git push origin herald-state`"
            ))
        );
        let unfound = modelled(Model {
            fail: Some(("POST".to_owned(), 404, "{}".to_owned())),
            ..Model::default()
        });
        assert!(matches!(
            block(unfound.put_pinned(&RouteId::new("r"), "1")),
            Err(StoreError::Unavailable { reason }) if reason.starts_with("GitLab found no project group/sub/project")
        ));
    }

    #[test]
    fn a_record_is_its_newest_version_and_each_write_replaces_it_with_the_next_in_one_commit() {
        let model = GitLab::default();
        let gitlab = store(model.clone());
        let entry = herald_core::Entry::new(key());
        let versions: Vec<_> = [None, Some(1), Some(2)]
            .into_iter()
            .map(|expected| block(gitlab.put_entry(&entry, expected.map(Version))))
            .collect();
        assert_eq!(
            versions,
            [1, 2, 3].map(|version| Ok(Written::Written(Version(version))))
        );
        let directory = format!("ledger/{key}.json", key = key());
        assert_eq!(
            model.files(),
            [format!("{directory}/3"), format!("{directory}/born")]
        );
        assert_eq!(
            block(gitlab.put_entry(&entry, Some(Version(1)))),
            Ok(Written::Conflict),
            "a write expecting an earlier version is refused"
        );
        let asked = model.requests();
        let read: Vec<_> = asked.iter().rev().take(2).rev().cloned().collect();
        assert_eq!(
            read,
            [
                format!("GET {TREE}{}{ASKED}", herald_core::unreserved(&directory)),
                "GET /repository/blobs/sha4/raw".to_owned(),
            ],
            "a read lists the record's directory and reads its newest version's blob"
        );
    }

    #[test]
    fn a_write_naming_a_version_gone_is_refused_and_one_racing_the_branch_is_not_taken() {
        let gitlab = store(GitLab::default());
        let path = format!("ledger/{}.json", key());
        let records = gitlab.records();
        assert_eq!(
            block(records.write(&path, b"first", None)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            block(records.write(&path, b"again", None)),
            Ok(Wrote::Conflict)
        );
        let read = block(records.read(&path)).unwrap().unwrap();
        assert_eq!(
            (read.token.as_str(), read.bytes.as_slice()),
            ("1", &b"first"[..])
        );
        assert_eq!(
            block(records.write(&path, b"second", Some(&read.token))),
            Ok(Wrote::Written)
        );
        assert_eq!(
            block(records.write(&path, b"lost", Some(&read.token))),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            block(records.remove(&path, &read.token)),
            Ok(Wrote::Conflict)
        );
        assert_eq!(block(records.remove(&path, "2")), Ok(Wrote::Written));
        assert_eq!(block(records.read(&path)), Ok(None));
        assert_eq!(
            block(records.remove(&path, "2")),
            Ok(Wrote::Written),
            "a record already gone counts as removed"
        );
        assert!(matches!(
            block(records.write(&path, b"x", Some("sha1"))),
            Err(StoreError::Corrupt { reason }) if reason.ends_with("sha1 names no version of it")
        ));
        let late = modelled(Model {
            raced: 3,
            ..Model::default()
        });
        assert_eq!(
            block(late.records().write(&path, b"x", None)),
            Err(unavailable("GitLab answered 400"))
        );
        let raced = GitLab::of(Model::default());
        let racing = store(raced.clone());
        assert_eq!(
            block(racing.records().write(&path, b"x", None)),
            Ok(Wrote::Written)
        );
        raced.with(|model| {
            model.raced = 2;
            model.requests.clear();
        });
        assert_eq!(
            block(racing.records().write(&path, b"y", Some("1"))),
            Err(unavailable("GitLab answered 400"))
        );
        let tree = format!("GET {TREE}{}{ASKED}", herald_core::unreserved(&path));
        assert_eq!(
            raced.requests(),
            ["POST /repository/commits".to_owned(), tree],
            "a refused write over a version still there asks nothing of the branch"
        );
        assert_eq!(
            block(racing.records().remove(&path, "1")),
            Err(unavailable("GitLab answered 400"))
        );
    }

    #[test]
    fn a_directory_is_listed_a_page_at_a_time_by_the_page_token_its_link_names() {
        let files: BTreeMap<String, (String, Vec<u8>)> = (0..5)
            .flat_map(|index| {
                [
                    file(&format!("inboxes/k/i{index}.json/born"), b""),
                    file(&format!("inboxes/k/i{index}.json/1"), b"x"),
                ]
            })
            .chain([
                file("inboxes/k/stray", b""),
                file("inboxes/other/x.json/born", b""),
                file("ledger/e.json/born", b""),
            ])
            .collect();
        let model = GitLab::of(Model {
            files,
            page: 2,
            ..Model::default()
        });
        let gitlab = store(model.clone());
        assert_eq!(
            block(gitlab.records().list("inboxes/k")),
            Ok((0..5)
                .map(|index| format!("inboxes/k/i{index}.json"))
                .collect::<Vec<_>>())
        );
        let tree = format!("GET {TREE}inboxes%2Fk{ASKED}");
        assert_eq!(
            model.requests(),
            [
                tree.clone(),
                format!("{tree}&page_token=t2"),
                format!("{tree}&page_token=t4"),
            ]
        );
        assert_eq!(
            block(gitlab.records().list("inboxes/other")),
            Ok(vec!["inboxes/other/x.json".to_owned()])
        );
        assert_eq!(block(gitlab.records().list("inboxes/none")), Ok(Vec::new()));
        model.with(|model| model.unlinked = true);
        assert_eq!(
            block(gitlab.records().list("inboxes/k")),
            Err(unavailable(
                "GitLab's next page names no page_token herald may send on"
            ))
        );
    }

    #[test]
    fn a_directory_past_the_most_herald_lists_is_refused() {
        let files = |count: usize| -> BTreeMap<String, (String, Vec<u8>)> {
            (0..count)
                .map(|index| file(&format!("notes/n{index}.json/born"), b""))
                .collect()
        };
        let most = modelled(Model {
            files: files(10_000),
            ..Model::default()
        });
        assert_eq!(
            block(most.records().list("notes")).map(|listed| listed.len()),
            Ok(10_000)
        );
        let crowded = modelled(Model {
            files: files(10_001),
            ..Model::default()
        });
        assert_eq!(
            block(crowded.records().list("notes")),
            Err(unavailable(
                "notes holds more than the 10000 entries herald lists on GitLab"
            ))
        );
    }

    #[test]
    fn a_record_s_directory_holding_no_version_or_no_born_file_is_corrupt() {
        let path = format!("ledger/{}.json", key());
        for (files, says) in [
            (
                vec![file(&format!("{path}/born"), b"")],
                "GitLab holds its born file and no version of it",
            ),
            (
                vec![file(&format!("{path}/2"), b"x")],
                "GitLab holds versions of it and no born file",
            ),
            (
                vec![
                    file(&format!("{path}/born"), b""),
                    file(&format!("{path}/01"), b"x"),
                    file(&format!("{path}/0"), b"x"),
                    file(&format!("{path}/next"), b"x"),
                    file(&format!("{path}/7/deeper"), b"x"),
                ],
                "GitLab holds its born file and no version of it",
            ),
        ] {
            let gitlab = modelled(Model {
                files: files.into_iter().collect(),
                ..Model::default()
            });
            let error = block(gitlab.entry(&key())).unwrap_err();
            assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
            let error = error.to_string();
            assert!(error.contains(&path) && error.contains(says), "{error}");
        }
    }

    fn failing(method: &str, status: u16, body: &str) -> GitLabBranchStore<GitLab> {
        modelled(Model {
            fail: Some((method.to_owned(), status, body.to_owned())),
            ..Model::default()
        })
    }

    #[test]
    fn what_gitlab_refuses_or_garbles_says_so_without_the_token() {
        for body in ["{}", "[{\"id\":1}]", "\"hunter2\""] {
            let error = block(failing("GET", 200, body).entry(&key())).unwrap_err();
            assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
            assert!(
                error.to_string().contains(
                    "GitLab answered a tree listing herald cannot read, at line 1 column"
                ),
                "{error}"
            );
            assert!(!error.to_string().contains("hunter2"), "{error}");
        }
        assert_eq!(
            block(failing("GET", 500, "{}").entry(&key())),
            Err(unavailable("GitLab answered 500"))
        );
        assert_eq!(
            block(failing("GET", 500, "{}").every_schedule()),
            Err(unavailable("GitLab answered 500"))
        );
        let path = format!("ledger/{}.json", key());
        let entry = herald_core::Entry::new(key());
        for expected in [None, Some(Version(1))] {
            let model = GitLab::default();
            let refusing = store(model.clone());
            if expected.is_some() {
                block(refusing.put_entry(&entry, None)).unwrap();
            }
            model.with(|model| {
                model.fail = Some((
                    "POST".to_owned(),
                    403,
                    r#"{"message":"token hunter2 may not push"}"#.to_owned(),
                ));
            });
            assert_eq!(
                block(refusing.put_entry(&entry, expected)),
                Err(unavailable("GitLab answered 403"))
            );
        }
        let replaced = GitLab::default();
        let replacing = store(replaced.clone());
        block(replacing.records().write(&path, b"x", None)).unwrap();
        replaced.with(|model| model.fail = Some(("POST".to_owned(), 404, "{}".to_owned())));
        assert_eq!(
            block(replacing.records().write(&path, b"y", Some("1"))),
            Err(unavailable("GitLab answered 404"))
        );
        assert_eq!(
            block(replacing.records().remove(&path, "1")),
            Err(unavailable("GitLab answered 404"))
        );
        let unlisted = modelled(Model {
            fail: Some(("GET".to_owned(), 500, "{}".to_owned())),
            raced: 1,
            ..Model::default()
        });
        assert_eq!(
            block(unlisted.records().write(&path, b"x", None)),
            Err(unavailable("GitLab answered 500")),
            "a refused commit whose record cannot be listed again says why"
        );
        let unbranched = modelled(Model {
            branches: Some(503),
            raced: 1,
            ..Model::default()
        });
        assert_eq!(
            block(unbranched.records().write(&path, b"x", None)),
            Err(unavailable("GitLab answered 503"))
        );
    }

    #[test]
    fn a_blob_gone_between_the_listing_and_its_read_is_the_store_s_refusal() {
        let gitlab = GitLab::default();
        let pruned = store(gitlab.clone());
        let path = format!("ledger/{}.json", key());
        block(pruned.records().write(&path, b"x", None)).unwrap();
        gitlab.with(|model| model.pruned = true);
        assert_eq!(
            block(pruned.records().read(&path)),
            Err(unavailable("GitLab answered 404"))
        );
    }

    struct Unreachable;

    impl Http for Unreachable {
        async fn send(&self, _: Request) -> Result<Response, HttpError> {
            Err(HttpError::TimedOut)
        }
    }

    #[test]
    fn an_unreachable_gitlab_is_an_unavailable_store() {
        let branch = GitLabBranch::new(
            "o/r",
            Secret::named("T", "t"),
            Some("state"),
            "https://gitlab.example/api/v4/",
        );
        assert_eq!(branch.api(), API);
        let store = branch.store(Unreachable);
        assert_eq!(
            block(store.entry(&key())),
            Err(unavailable("the host did not answer in time"))
        );
    }

    #[test]
    fn a_subscription_removed_twice_is_removed() {
        let subscription = herald_core::Subscription {
            destination: herald_core::DestinationName::new("slack"),
            project: "p".to_owned(),
            subscriber: "u".to_owned(),
            inbox: None,
            pending: None,
        };
        let gitlab = store(GitLab::default());
        block(gitlab.subscribe(&subscription)).unwrap();
        assert_eq!(block(gitlab.unsubscribe(&subscription)), Ok(()));
        assert_eq!(block(gitlab.unsubscribe(&subscription)), Ok(()));
    }
}
