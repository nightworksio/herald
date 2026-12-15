//! The git-branch store against a model of GitHub's contents API, through
//! the conformance suite every store passes.

#[cfg(test)]
#[allow(
    clippy::unused_async_trait_impl,
    reason = "the model answers at once, and is written as the async trait it fakes"
)]
mod conformance {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use herald_core::{Identity, Key, RouteId};
    use herald_ports::{Ledger, Pins, Schedules, StoreError, Subscriptions};
    use herald_store_git_branch::{GitBranch, GitBranchStore};
    use herald_testing::store_conformance;
    use lunarlight_http::{Http, HttpError, Method, Request, Response};
    use lunarlight_secret::Secret;
    use serde_json::{Value, json};

    const PREFIX: &str = "https://api.github.com/repos/o/r";

    type Files = BTreeMap<String, (String, String)>;

    #[derive(Debug, Default)]
    struct Model {
        branch: bool,
        files: Files,
        commits: BTreeMap<String, Files>,
        stale: Option<Files>,
        made: u64,
        requests: Vec<String>,
        race: u32,
        fail: Option<(String, u16, String)>,
        refs: Option<u16>,
        raced: bool,
        reference: Option<u16>,
        truncated: bool,
    }

    #[derive(Debug, Default)]
    struct GitHub {
        model: Mutex<Model>,
    }

    fn answer(status: u16, body: &Value) -> Response {
        Response {
            most: usize::MAX,
            status,
            headers: lunarlight_http::Headers::new(),
            body: if body.is_null() {
                Some(Vec::new())
            } else {
                Some(body.to_string().into_bytes())
            },
        }
    }

    impl Model {
        fn sha(&mut self) -> String {
            self.made += 1;
            format!("sha{}", self.made)
        }

        fn at(&self, reference: &str) -> Option<&Files> {
            match reference {
                "herald-state" => Some(self.stale.as_ref().unwrap_or(&self.files)),
                commit => self.commits.get(commit),
            }
        }

        fn committed(&mut self, before: Files) -> String {
            let commit = self.sha();
            self.commits.insert(commit.clone(), self.files.clone());
            if self.stale.is_some() {
                self.stale = Some(before);
            }
            commit
        }

        fn get(&self, path: &str) -> Response {
            let Some((path, reference)) = path.split_once("?ref=") else {
                return answer(400, &json!({}));
            };
            let Some(files) = self.at(reference).filter(|_| self.branch) else {
                return answer(404, &json!({}));
            };
            if let Some((sha, content)) = files.get(path) {
                return answer(200, &json!({ "sha": sha, "content": content }));
            }
            answer(404, &json!({}))
        }

        fn tree(&self, reference: &str) -> Response {
            let Some((files, directory)) = reference
                .split_once(':')
                .and_then(|(reference, directory)| Some((self.at(reference)?, directory)))
            else {
                return answer(400, &json!({}));
            };
            let inside: Vec<Value> = files
                .keys()
                .filter_map(|file| file.strip_prefix(&format!("{directory}/")))
                .map(|name| json!({ "path": name, "type": "blob" }))
                .collect();
            if !self.branch || inside.is_empty() {
                answer(404, &json!({}))
            } else {
                answer(200, &json!({ "tree": inside, "truncated": self.truncated }))
            }
        }

        fn reference(&self) -> Response {
            match self.reference {
                Some(status) => answer(status, &json!({})),
                None if self.branch => answer(200, &json!({ "object": { "sha": "head" } })),
                None => answer(404, &json!({})),
            }
        }

        fn put(&mut self, path: &str, body: &Value) -> Response {
            if !self.branch {
                return answer(404, &json!({ "message": "Branch herald-state not found" }));
            }
            if self.race > 0 {
                self.race -= 1;
                return answer(409, &json!({ "message": "is at another sha" }));
            }
            let current = self.files.get(path).map(|(sha, _)| sha.clone());
            match (current, body.get("sha").and_then(Value::as_str)) {
                (Some(current), Some(given)) if current != given => answer(409, &json!({})),
                (Some(_), None) => answer(422, &json!({ "message": "sha wasn't supplied" })),
                (None, Some(_)) => answer(409, &json!({})),
                _ => {
                    let sha = self.sha();
                    let content = body["content"].as_str().unwrap_or_default().to_owned();
                    let before = self.files.clone();
                    self.files.insert(path.to_owned(), (sha.clone(), content));
                    let commit = self.committed(before);
                    answer(
                        201,
                        &json!({ "content": { "sha": sha }, "commit": { "sha": commit } }),
                    )
                }
            }
        }

        fn delete(&mut self, path: &str, body: &Value) -> Response {
            match self.files.get(path) {
                None => answer(404, &json!({})),
                Some((sha, _)) if Some(sha.as_str()) != body["sha"].as_str() => {
                    answer(409, &json!({}))
                }
                Some(_) => {
                    let before = self.files.clone();
                    self.files.remove(path);
                    let commit = self.committed(before);
                    answer(
                        200,
                        &json!({ "content": null, "commit": { "sha": commit } }),
                    )
                }
            }
        }

        fn git(&mut self, path: &str) -> Response {
            match path {
                "/git/trees" | "/git/commits" => {
                    let sha = self.sha();
                    answer(201, &json!({ "sha": sha }))
                }
                "/git/refs" => {
                    let status = self.refs.unwrap_or(if self.branch { 422 } else { 201 });
                    self.branch |= status == 201 || self.raced;
                    answer(status, &json!({}))
                }
                _ => answer(400, &json!({})),
            }
        }
    }

    impl Http for GitHub {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let mut model = self.model.lock().unwrap();
            let url = request.url.expose().to_string();
            let path = url.strip_prefix(PREFIX).unwrap_or(&url).to_owned();
            model
                .requests
                .push(format!("{} {path}", request.method.as_str()));
            if let Some((method, status, body)) = model.fail.clone()
                && method == request.method.as_str()
            {
                return Ok(answer(
                    status,
                    &serde_json::from_str(&body).unwrap_or(Value::Null),
                ));
            }
            assert_eq!(
                request
                    .headers
                    .iter()
                    .find(|(name, _)| name == "Authorization")
                    .map(|(_, value)| value.redacted()),
                Some("Bearer [REDACTED:GITHUB_TOKEN]".to_owned())
            );
            let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
            let file = path.strip_prefix("/contents/").map(ToOwned::to_owned);
            if let (Method::Get, Some(reference)) =
                (request.method, path.strip_prefix("/git/trees/"))
            {
                return Ok(model.tree(reference));
            }
            if request.method == Method::Get && path == "/git/ref/heads/herald-state" {
                return Ok(model.reference());
            }
            Ok(match (request.method, file) {
                (Method::Get, Some(file)) => model.get(&file),
                (Method::Put, Some(file)) => model.put(&file, &body),
                (Method::Delete, Some(file)) => model.delete(&file, &body),
                (Method::Post, None) => model.git(&path),
                _ => answer(400, &json!({})),
            })
        }
    }

    fn store(github: GitHub) -> GitBranchStore<GitHub> {
        GitBranch::new("o/r", Secret::named("GITHUB_TOKEN", "hunter2"), None, None).store(github)
    }

    fn key() -> Key {
        Key::derive(&RouteId::new("r"), &Identity::new("i"))
    }

    #[test]
    fn the_store_passes_the_conformance_suite_and_makes_its_branch_on_first_write() {
        let github = store(GitHub::default());
        assert_eq!(pollster::block_on(store_conformance(&github)), Ok(()));
        assert!(herald_ports::Store::writes_one_at_a_time(&github));
    }

    #[test]
    fn a_directory_lists_past_a_thousand_records_and_a_part_listing_is_refused() {
        let files: BTreeMap<String, (String, String)> = (0..1_001)
            .map(|index| {
                (
                    format!("deliveries/app.{index}.json"),
                    (format!("sha{index}"), String::new()),
                )
            })
            .collect();
        let model = Model {
            branch: true,
            files: files.clone(),
            ..Model::default()
        };
        let github = store(GitHub {
            model: Mutex::new(model),
        });
        let listed = pollster::block_on(herald_records::RecordBackend::list(
            github.records(),
            "deliveries",
        ))
        .unwrap();
        assert_eq!(listed.len(), 1_001);
        assert!(listed.contains(&"deliveries/app.1000.json".to_owned()));
        let truncated = store(GitHub {
            model: Mutex::new(Model {
                branch: true,
                files,
                truncated: true,
                ..Model::default()
            }),
        });
        assert_eq!(
            pollster::block_on(herald_records::RecordBackend::list(
                truncated.records(),
                "deliveries",
            )),
            Err(StoreError::Unavailable {
                reason: "GitHub listed deliveries only in part".to_owned()
            })
        );
    }

    #[test]
    fn each_write_of_a_record_counts_its_version_up_by_one() {
        let github = store(GitHub::default());
        let entry = herald_core::Entry::new(key());
        let versions: Vec<_> = [None, Some(1), Some(2)]
            .into_iter()
            .map(|expected| {
                pollster::block_on(github.put_entry(&entry, expected.map(herald_ports::Version)))
            })
            .collect();
        assert_eq!(
            versions,
            [1, 2, 3].map(
                |version| Ok(herald_ports::Written::Written(herald_ports::Version(
                    version
                )))
            )
        );
    }

    #[test]
    fn a_write_that_loses_a_race_to_an_unrelated_write_is_tried_again() {
        let model = Model {
            branch: true,
            race: 2,
            ..Model::default()
        };
        let github = store(GitHub {
            model: Mutex::new(model),
        });
        let entry = herald_core::Entry::new(key());
        assert!(matches!(
            pollster::block_on(github.put_entry(&entry, None)),
            Ok(herald_ports::Written::Written(_))
        ));
        let model = Model {
            branch: true,
            race: 3,
            ..Model::default()
        };
        let github = store(GitHub {
            model: Mutex::new(model),
        });
        assert_eq!(
            pollster::block_on(github.put_entry(&entry, None)),
            Ok(herald_ports::Written::Conflict)
        );
        let model = Model {
            branch: true,
            race: 3,
            ..Model::default()
        };
        let github = store(GitHub {
            model: Mutex::new(model),
        });
        assert_eq!(
            pollster::block_on(github.put_pinned(&RouteId::new("r"), "1")),
            Err(StoreError::Unavailable {
                reason: "pins/r.json kept changing while herald wrote it".to_owned()
            })
        );
    }

    fn lagging() -> GitHub {
        GitHub {
            model: Mutex::new(Model {
                branch: true,
                stale: Some(Files::new()),
                ..Model::default()
            }),
        }
    }

    #[test]
    fn a_run_reads_what_it_wrote_though_the_branch_still_answers_the_record_before() {
        let github = lagging();
        let store = GitBranch::new("o/r", Secret::named("GITHUB_TOKEN", "hunter2"), None, None)
            .store(&github);
        let entry = herald_core::Entry::new(key());
        let versions: Vec<_> = [None, Some(1), Some(2)]
            .into_iter()
            .map(|expected| {
                pollster::block_on(store.put_entry(&entry, expected.map(herald_ports::Version)))
            })
            .collect();
        assert_eq!(
            versions,
            [1, 2, 3].map(
                |version| Ok(herald_ports::Written::Written(herald_ports::Version(
                    version
                )))
            )
        );
        pollster::block_on(store.put_pinned(&RouteId::new("r"), "1")).unwrap();
        assert_eq!(
            pollster::block_on(herald_records::RecordBackend::list(store.records(), "pins")),
            Ok(vec!["pins/r.json".to_owned()])
        );
        assert_eq!(
            reads_of(&github, &format!("ledger/{}.json", key())),
            ["herald-state", "sha2", "sha4"]
        );
    }

    fn reads_of(github: &GitHub, path: &str) -> Vec<String> {
        let read = format!("GET /contents/{path}?ref=");
        github
            .model
            .lock()
            .unwrap()
            .requests
            .iter()
            .filter_map(|request| request.strip_prefix(&read))
            .map(ToOwned::to_owned)
            .collect()
    }

    #[test]
    fn a_write_that_made_no_commit_sends_the_next_read_to_the_branch() {
        let github = GitHub {
            model: Mutex::new(Model {
                branch: true,
                ..Model::default()
            }),
        };
        let store = GitBranch::new("o/r", Secret::named("GITHUB_TOKEN", "hunter2"), None, None)
            .store(&github);
        pollster::block_on(store.put_pinned(&RouteId::new("r"), "1")).unwrap();
        github.model.lock().unwrap().race = 1;
        pollster::block_on(store.put_pinned(&RouteId::new("r"), "2")).unwrap();
        assert_eq!(
            reads_of(&github, "pins/r.json"),
            ["herald-state", "sha2", "herald-state"]
        );
        pollster::block_on(store.put_pinned(&RouteId::new("s"), "1")).unwrap();
        github.model.lock().unwrap().fail = Some(("PUT".to_owned(), 201, "{}".to_owned()));
        pollster::block_on(store.put_pinned(&RouteId::new("s"), "2")).unwrap();
        pollster::block_on(store.put_pinned(&RouteId::new("s"), "3")).unwrap();
        assert_eq!(
            reads_of(&github, "pins/s.json"),
            ["herald-state", "sha6", "herald-state"]
        );
    }

    fn failing(method: &str, status: u16, body: &str) -> GitBranchStore<GitHub> {
        let model = Model {
            branch: true,
            fail: Some((method.to_owned(), status, body.to_owned())),
            ..Model::default()
        };
        store(GitHub {
            model: Mutex::new(model),
        })
    }

    fn subscription() -> herald_core::Subscription {
        herald_core::Subscription {
            destination: herald_core::DestinationName::new("slack"),
            project: "p".to_owned(),
            subscriber: "u".to_owned(),
            inbox: None,
            pending: None,
        }
    }

    #[test]
    fn what_github_refuses_or_garbles_says_so() {
        let unavailable = |reason: &str| StoreError::Unavailable {
            reason: reason.to_owned(),
        };
        assert_eq!(
            pollster::block_on(failing("GET", 500, "{}").entry(&key())),
            Err(unavailable("GitHub answered 500"))
        );
        assert_eq!(
            pollster::block_on(failing("GET", 500, "{}").every_schedule()),
            Err(unavailable("GitHub answered 500"))
        );
        assert!(matches!(
            pollster::block_on(failing("GET", 200, "[]").entry(&key())),
            Err(StoreError::Corrupt { .. })
        ));
        assert!(matches!(
            pollster::block_on(failing("GET", 200, r#"{"sha":"s","content":"!!"}"#).entry(&key())),
            Err(StoreError::Corrupt { .. })
        ));
        let not_a_record = STANDARD.encode("[]");
        assert!(matches!(
            pollster::block_on(
                failing(
                    "GET",
                    200,
                    &format!(r#"{{"sha":"s","content":"{not_a_record}"}}"#)
                )
                .entry(&key())
            ),
            Err(StoreError::Corrupt { .. })
        ));
        let wrong_shape = STANDARD.encode(r#"{"version":1,"record":7}"#);
        let error = pollster::block_on(
            failing(
                "GET",
                200,
                &format!(r#"{{"sha":"s","content":"{wrong_shape}"}}"#),
            )
            .entry(&key()),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("ledger/{}.json", key())),
            "{error}"
        );
        assert!(matches!(
            pollster::block_on(failing("GET", 200, "{}").every_schedule()),
            Err(StoreError::Corrupt { .. })
        ));
        let entry = herald_core::Entry::new(key());
        assert_eq!(
            pollster::block_on(failing("PUT", 403, "{}").put_entry(&entry, None)),
            Err(unavailable("GitHub answered 403"))
        );
        let subscription = subscription();
        let deleting = failing("DELETE", 403, "{}");
        pollster::block_on(deleting.subscribe(&subscription)).unwrap();
        assert_eq!(
            pollster::block_on(deleting.unsubscribe(&subscription)),
            Err(unavailable("GitHub answered 403"))
        );
        let racing = failing("DELETE", 409, "{}");
        pollster::block_on(racing.subscribe(&subscription)).unwrap();
        assert_eq!(
            pollster::block_on(racing.unsubscribe(&subscription)),
            Err(unavailable(
                "subscriptions/slack/p/u.json kept changing while herald removed it"
            ))
        );
    }

    #[test]
    fn a_branch_that_cannot_be_made_says_so() {
        let cases = [
            ("{}", 403, "GitHub answered 403"),
            ("not json", 201, "could not be read"),
        ];
        for (body, status, reason) in cases {
            let model = Model {
                fail: Some(("POST".to_owned(), status, body.to_owned())),
                ..Model::default()
            };
            let github = store(GitHub {
                model: Mutex::new(model),
            });
            let error = pollster::block_on(github.put_pinned(&RouteId::new("r"), "1")).unwrap_err();
            assert!(error.to_string().contains(reason), "{error}");
        }
    }

    #[test]
    fn a_branch_reference_github_refuses_says_so() {
        let model = Model {
            refs: Some(403),
            ..Model::default()
        };
        let github = store(GitHub {
            model: Mutex::new(model),
        })
        .with(herald_testing::tried_once());
        assert_eq!(
            pollster::block_on(github.put_pinned(&RouteId::new("r"), "1")),
            Err(StoreError::Unavailable {
                reason: "GitHub answered 403".to_owned()
            })
        );
    }

    /// What GitHub was asked while one run wrote a pin for each of
    /// `routes`, and what the last write came to.
    fn written(model: Model, routes: &[&str]) -> (Vec<String>, Result<(), StoreError>) {
        let github = GitHub {
            model: Mutex::new(model),
        };
        let store = GitBranch::new("o/r", Secret::named("GITHUB_TOKEN", "hunter2"), None, None)
            .store(&github);
        let mut wrote = Ok(());
        for route in routes {
            wrote = pollster::block_on(store.put_pinned(&RouteId::new(*route), "1"));
        }
        let requests = github.model.lock().unwrap().requests.clone();
        (requests, wrote)
    }

    fn reads_of_the_branch(requests: &[String]) -> usize {
        requests
            .iter()
            .filter(|request| *request == "GET /git/ref/heads/herald-state")
            .count()
    }

    fn unavailable(reason: &str) -> Result<(), StoreError> {
        Err(StoreError::Unavailable {
            reason: reason.to_owned(),
        })
    }

    #[test]
    fn a_branch_there_is_read_once_and_never_made_again() {
        let model = Model {
            branch: true,
            ..Model::default()
        };
        let (requests, wrote) = written(model, &["r", "s"]);
        assert_eq!(wrote, Ok(()));
        assert_eq!(reads_of_the_branch(&requests), 1);
        assert!(!requests.iter().any(|request| request.starts_with("POST")));
    }

    #[test]
    fn a_missing_branch_is_made_with_no_parent_before_the_first_write() {
        let (requests, wrote) = written(Model::default(), &["r"]);
        assert_eq!(wrote, Ok(()));
        let made = [
            "GET /git/ref/heads/herald-state",
            "POST /git/trees",
            "POST /git/commits",
            "POST /git/refs",
        ];
        assert!(
            requests.windows(made.len()).any(|asked| asked == made),
            "{requests:?}"
        );
        let first_put = requests
            .iter()
            .position(|request| request.starts_with("PUT"));
        assert!(
            first_put
                > requests
                    .iter()
                    .position(|request| request == "POST /git/refs")
        );
    }

    #[test]
    fn a_branch_another_run_made_first_is_written_on() {
        let model = Model {
            refs: Some(422),
            raced: true,
            ..Model::default()
        };
        let (requests, wrote) = written(model, &["r"]);
        assert_eq!(wrote, Ok(()));
        assert_eq!(reads_of_the_branch(&requests), 2);
    }

    #[test]
    fn a_reference_refused_and_not_made_by_another_run_says_so() {
        let refused = Model {
            refs: Some(422),
            ..Model::default()
        };
        assert_eq!(
            written(refused, &["r"]).1,
            unavailable("GitHub answered 422")
        );
        let unread = Model {
            reference: Some(409),
            ..Model::default()
        };
        let (requests, wrote) = written(unread, &["r"]);
        assert_eq!(wrote, unavailable("GitHub answered 409"));
        assert!(!requests.iter().any(|request| request.starts_with("POST")));
    }

    #[test]
    fn a_branch_made_here_or_by_another_run_and_a_removal_each_succeed_on_one_try() {
        let made_elsewhere = Model {
            refs: Some(422),
            raced: true,
            ..Model::default()
        };
        for model in [Model::default(), made_elsewhere] {
            let github = store(GitHub {
                model: Mutex::new(model),
            })
            .with(herald_testing::tried_once());
            assert_eq!(
                pollster::block_on(github.put_pinned(&RouteId::new("r"), "1")),
                Ok(())
            );
        }
        let subscription = subscription();
        let removing = store(GitHub::default()).with(herald_testing::tried_once());
        pollster::block_on(removing.subscribe(&subscription)).unwrap();
        assert_eq!(
            pollster::block_on(removing.unsubscribe(&subscription)),
            Ok(())
        );
        let gone = failing("DELETE", 404, "{}").with(herald_testing::tried_once());
        pollster::block_on(gone.subscribe(&subscription)).unwrap();
        assert_eq!(pollster::block_on(gone.unsubscribe(&subscription)), Ok(()));
    }

    struct Unreachable;

    impl Http for Unreachable {
        async fn send(&self, _: Request) -> Result<Response, HttpError> {
            Err(herald_testing::late())
        }
    }

    #[test]
    fn an_unreachable_github_is_an_unavailable_store() {
        let branch = GitBranch::new(
            "o/r",
            Secret::named("T", "t"),
            Some("state"),
            Some("https://ghe.example/api/v3/"),
        );
        assert_eq!(branch.api(), "https://ghe.example/api/v3");
        let store = branch.store(Unreachable);
        assert_eq!(
            pollster::block_on(store.entry(&key())),
            Err(StoreError::Unavailable {
                reason: "https://elsewhere.example did not answer in time: no answer is scripted"
                    .to_owned()
            })
        );
    }
}
