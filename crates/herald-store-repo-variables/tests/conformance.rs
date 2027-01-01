//! The repository-variables store against a model of GitHub's variables API,
//! through the conformance suite every store passes, and through the lock
//! another run holds or abandoned.

#[cfg(test)]
#[allow(
    clippy::unused_async_trait_impl,
    reason = "the model answers at once, and is written as the async trait it fakes"
)]
mod conformance {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use herald_core::{DestinationName, Entry, Identity, Key, RouteId, Subscription};
    use herald_ports::{Boxed, Ledger, Pins, Schedules, StoreError, Subscriptions, Written};
    use herald_records::{RecordBackend, Wrote};
    use herald_store_repo_variables::{
        LockLease, LockPatience, RepoVariables, RepoVariablesStore, Writer,
    };
    use herald_testing::store_conformance;
    use lunarlight_http::{Http, HttpError, Method, Request, Response};
    use lunarlight_secret::Secret;
    use serde_json::{Value, json};

    const PREFIX: &str = "https://api.github.com/repos/o/r/actions/variables";
    const NOW: &str = "Sun, 01 Nov 2026 12:00:00 GMT";
    const LOCK: &str = "HERALDLOCK";
    /// The holder this run's store writes into the lock.
    const THIS_RUN: &str = "run-1";
    /// The holder another run writes into the lock.
    const OTHER_RUN: &str = "run-2";
    /// When a variable written in the model was created, a minute before
    /// [`NOW`].
    const RECENT: &str = "2026-11-01T11:59:00Z";

    /// What another run does to the lock once this run has read it to
    /// judge it, past the look a refused create of it takes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum OnRead {
        Replaced,
        Released,
    }

    /// What befalls the lock once this run has written a record under it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum OnWrite {
        Stolen,
        Unreadable,
    }

    #[derive(Debug, Default)]
    struct Model {
        variables: BTreeMap<String, (String, Option<String>)>,
        fail: Option<(String, u16)>,
        undated: bool,
        lock_refusals: usize,
        stolen: bool,
        on_read: Option<OnRead>,
        lock_reads: usize,
        on_write: Option<OnWrite>,
        gone: Option<String>,
        endless: bool,
        silent: Option<Method>,
        full: Option<u16>,
    }

    #[derive(Debug, Default)]
    struct GitHub {
        model: Mutex<Model>,
    }

    fn answer(status: u16, body: &Value, dated: bool) -> Response {
        Response {
            most: usize::MAX,
            status,
            headers: if dated {
                lunarlight_http::Headers::received([("Date", NOW)])
            } else {
                lunarlight_http::Headers::new()
            },
            body: if body.is_null() {
                Some(Vec::new())
            } else {
                Some(body.to_string().into_bytes())
            },
        }
    }

    fn shown(name: &str, value: &str, created: Option<&String>) -> Value {
        json!({ "name": name, "value": value, "created_at": created })
    }

    impl Model {
        fn answer(&mut self, method: Method, path: &str, body: &Value) -> Response {
            let dated = !self.undated;
            if let Some((failing, status)) = &self.fail
                && (failing == method.as_str() || failing == path)
            {
                return answer(*status, &json!({ "message": "no" }), dated);
            }
            if let Some(query) = path.strip_prefix('?') {
                let page: usize = query
                    .split_once("&page=")
                    .and_then(|(_, page)| page.parse().ok())
                    .unwrap_or(1);
                let all: Vec<Value> = self
                    .variables
                    .iter()
                    .map(|(name, (value, created))| shown(name, value, created.as_ref()))
                    .collect();
                let total = all.len();
                let listed: Vec<Value> = if self.endless {
                    all.into_iter().take(1).cycle().take(30).collect()
                } else {
                    all.into_iter().skip((page - 1) * 30).take(30).collect()
                };
                return answer(
                    200,
                    &json!({ "total_count": total, "variables": listed }),
                    dated,
                );
            }
            let name = path.trim_start_matches('/').to_ascii_uppercase();
            match method {
                Method::Get => self.read(&name, dated),
                Method::Post => self.posted(body, dated),
                Method::Patch => match self.variables.get_mut(&name) {
                    Some(held) => {
                        held.0 = body["value"].as_str().unwrap_or_default().to_owned();
                        answer(204, &Value::Null, dated)
                    }
                    None => answer(404, &Value::Null, dated),
                },
                Method::Delete => {
                    let status = if self.variables.remove(&name).is_some() {
                        204
                    } else {
                        404
                    };
                    answer(status, &Value::Null, dated)
                }
                Method::Put | Method::Head => answer(400, &Value::Null, dated),
            }
        }

        fn read(&mut self, name: &str, dated: bool) -> Response {
            let read = match self.variables.get(name) {
                Some((value, created)) => answer(200, &shown(name, value, created.as_ref()), dated),
                None => answer(404, &Value::Null, dated),
            };
            if self.gone.as_deref() == Some(name) {
                self.variables.remove(name);
            }
            if name == LOCK {
                self.lock_reads += 1;
            }
            if name == LOCK && self.lock_reads == 2 {
                match self.on_read.take() {
                    Some(OnRead::Replaced) => {
                        self.variables.insert(
                            LOCK.to_owned(),
                            (OTHER_RUN.to_owned(), Some(RECENT.to_owned())),
                        );
                    }
                    Some(OnRead::Released) => {
                        self.variables.remove(LOCK);
                    }
                    None => {}
                }
            }
            read
        }

        fn posted(&mut self, body: &Value, dated: bool) -> Response {
            let name = body["name"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_uppercase();
            if name == LOCK && self.lock_refusals > 0 {
                self.lock_refusals -= 1;
                return answer(409, &json!({ "message": "Already exists" }), dated);
            }
            if self.variables.contains_key(&name) {
                return answer(409, &json!({ "message": "Already exists" }), dated);
            }
            if let Some(status) = self.full.filter(|_| self.variables.len() >= 500) {
                return answer(status, &json!({ "message": "too many variables" }), dated);
            }
            let mut value = body["value"].as_str().unwrap_or_default().to_owned();
            if name == LOCK && self.stolen {
                value = OTHER_RUN.to_owned();
            }
            let befalls = if name == LOCK {
                None
            } else {
                self.on_write.take()
            };
            self.variables
                .insert(name, (value, Some(RECENT.to_owned())));
            match befalls {
                Some(OnWrite::Stolen) => {
                    if let Some(lock) = self.variables.get_mut(LOCK) {
                        lock.0 = OTHER_RUN.to_owned();
                    }
                }
                Some(OnWrite::Unreadable) => self.fail = Some((format!("/{LOCK}"), 500)),
                None => {}
            }
            answer(201, &Value::Null, dated)
        }
    }

    impl Http for GitHub {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            assert_eq!(
                request
                    .headers
                    .iter()
                    .find(|(name, _)| name == "Authorization")
                    .map(|(_, value)| value.redacted()),
                Some("Bearer [REDACTED:HERALD_STATE_TOKEN]".to_owned())
            );
            if self.model.lock().unwrap().silent == Some(request.method) {
                return Err(herald_testing::late());
            }
            let url = request.url.expose().to_string();
            let path = url.strip_prefix(PREFIX).unwrap_or(&url).to_owned();
            let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
            Ok(self
                .model
                .lock()
                .unwrap()
                .answer(request.method, &path, &body))
        }
    }

    struct Shared(std::sync::Arc<GitHub>);

    impl Http for Shared {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            self.0.send(request).await
        }
    }

    fn writer() -> Writer<'static> {
        Writer::Token(Secret::named("HERALD_STATE_TOKEN", "t"))
    }

    fn store(model: Model) -> RepoVariablesStore<'static, GitHub> {
        RepoVariables::new("o/r", None).store(
            GitHub {
                model: Mutex::new(model),
            },
            THIS_RUN,
            writer(),
        )
    }

    /// A store over `model`, and the model, to change or read while the
    /// store runs.
    fn shared(model: Model) -> (std::sync::Arc<GitHub>, RepoVariablesStore<'static, Shared>) {
        let github = std::sync::Arc::new(GitHub {
            model: Mutex::new(model),
        });
        let store = RepoVariables::new("o/r", None).store(
            Shared(std::sync::Arc::clone(&github)),
            THIS_RUN,
            writer(),
        );
        (github, store)
    }

    /// Who holds the lock in `github`, where anyone does.
    fn holder(github: &GitHub) -> Option<String> {
        github
            .model
            .lock()
            .unwrap()
            .variables
            .get(LOCK)
            .map(|(value, _)| value.clone())
    }

    fn key() -> Key {
        Key::derive(&RouteId::new("r"), &Identity::new("i"))
    }

    fn locked(created: Option<&str>) -> Model {
        let mut model = Model::default();
        model.variables.insert(
            LOCK.to_owned(),
            ("held".to_owned(), created.map(ToOwned::to_owned)),
        );
        model
    }

    #[test]
    fn the_store_passes_the_conformance_suite_releasing_every_lock_it_takes() {
        let store = store(Model::default());
        assert_eq!(pollster::block_on(store_conformance(&store)), Ok(()));
        assert!(herald_ports::Store::writes_one_at_a_time(&store));
    }

    #[test]
    fn an_earlier_path_is_read_where_a_variable_can_be_named_for_it_and_holds_none_elsewhere() {
        let store = store(Model::default());
        let records = store.records();
        let path = |letters: usize| "p".repeat(letters);
        pollster::block_on(async {
            let most = path(635);
            assert_eq!(records.write(&most, b"{}", None).await, Ok(Wrote::Written));
            assert!(records.read_earlier(&most).await.unwrap().is_some());
            assert!(records.read(&path(636)).await.is_err());
            assert_eq!(records.read_earlier(&path(636)).await, Ok(None));
        });
    }

    #[test]
    fn every_page_of_variables_is_read_and_others_variables_are_left_alone() {
        let mut model = Model::default();
        model
            .variables
            .insert("DEPLOY_TARGET".to_owned(), ("prod".to_owned(), None));
        let store = store(model);
        for subscriber in 0..35 {
            let subscription = Subscription {
                destination: DestinationName::new("slack"),
                project: "p".to_owned(),
                subscriber: subscriber.to_string(),
                inbox: None,
                pending: None,
            };
            pollster::block_on(store.subscribe(&subscription)).unwrap();
        }
        let subscribers =
            pollster::block_on(store.subscribers(&DestinationName::new("slack"), "p")).unwrap();
        assert_eq!(subscribers.len(), 35);
    }

    #[test]
    fn a_lock_is_taken_as_abandoned_by_the_lease_and_patience_it_is_given() {
        let entry = Entry::new(key());
        let locking = |model| {
            RepoVariables::new("o/r", None)
                .locked(
                    LockLease::new(jiff::SignedDuration::from_mins(4)).unwrap(),
                    LockPatience::new(1).unwrap(),
                )
                .store(
                    GitHub {
                        model: Mutex::new(model),
                    },
                    THIS_RUN,
                    writer(),
                )
        };
        assert_eq!(
            pollster::block_on(
                locking(locked(Some("2026-11-01T11:55:00Z"))).put_entry(&entry, None)
            ),
            Ok(Written::Written(herald_ports::Version(1)))
        );
        assert_eq!(
            pollster::block_on(locking(locked(None)).put_entry(&entry, None)),
            Ok(Written::Written(herald_ports::Version(1)))
        );
    }

    #[test]
    fn a_lock_another_run_holds_stops_a_write_and_an_abandoned_one_is_taken() {
        let entry = Entry::new(key());
        let held = store(locked(Some("2026-11-01T11:55:00Z")));
        assert_eq!(
            pollster::block_on(held.put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        let lapsing = store(locked(Some("2026-11-01T11:50:00Z")));
        assert_eq!(
            pollster::block_on(lapsing.put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        let abandoned = store(locked(Some("2026-11-01T11:40:00Z")));
        assert_eq!(
            pollster::block_on(abandoned.put_entry(&entry, None)),
            Ok(Written::Written(herald_ports::Version(1)))
        );
        let mut undated = locked(Some("2026-11-01T11:40:00Z"));
        undated.undated = true;
        assert_eq!(
            pollster::block_on(store(undated).put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        assert_eq!(
            pollster::block_on(store(locked(None)).put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        let released = store(Model {
            lock_refusals: 1,
            ..Model::default()
        });
        assert_eq!(
            pollster::block_on(released.put_entry(&entry, None)),
            Ok(Written::Written(herald_ports::Version(1)))
        );
        let raced = store(Model {
            lock_refusals: 2,
            ..Model::default()
        });
        assert_eq!(
            pollster::block_on(raced.records().write("pins/r.json", b"one", None)),
            Ok(Wrote::Conflict)
        );
    }

    #[test]
    fn an_abandoned_lock_is_deleted_only_while_it_is_still_the_one_found() {
        let entry = Entry::new(key());
        let replaced = store(Model {
            on_read: Some(OnRead::Replaced),
            ..locked(Some("2026-11-01T11:40:00Z"))
        });
        assert_eq!(
            pollster::block_on(replaced.put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        let released = store(Model {
            on_read: Some(OnRead::Released),
            ..locked(Some("2026-11-01T11:40:00Z"))
        });
        assert_eq!(
            pollster::block_on(released.put_entry(&entry, None)),
            Ok(Written::Written(herald_ports::Version(1)))
        );
    }

    #[test]
    fn a_lock_that_changes_between_looks_is_never_taken_as_abandoned() {
        let entry = Entry::new(key());
        let mut undated = locked(None);
        undated.undated = true;
        let (github, store) = shared(undated);
        for look in 0..30 {
            assert_eq!(
                pollster::block_on(store.put_entry(&entry, None)),
                Ok(Written::Conflict),
                "{look}"
            );
            if let Some(lock) = github.model.lock().unwrap().variables.get_mut(LOCK) {
                lock.0 = format!("held-{look}");
            }
        }
    }

    #[test]
    fn a_lock_with_no_time_to_judge_it_by_is_taken_once_found_unchanged_often_enough() {
        let entry = Entry::new(key());
        let store = store(locked(None));
        assert_eq!(
            pollster::block_on(store.put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        let written = (0..10)
            .map(|_| pollster::block_on(store.put_entry(&entry, None)))
            .position(|written| written == Ok(Written::Written(herald_ports::Version(1))));
        assert!(written.is_some());
    }

    #[test]
    fn a_lock_taken_from_this_run_while_it_writes_is_left_and_one_unread_stops_the_write() {
        let entry = Entry::new(key());
        let stolen = store(Model {
            on_write: Some(OnWrite::Stolen),
            ..Model::default()
        });
        assert_eq!(
            pollster::block_on(stolen.put_entry(&entry, None)),
            Ok(Written::Written(herald_ports::Version(1)))
        );
        let later = Entry::new(Key::derive(&RouteId::new("r"), &Identity::new("later")));
        assert_eq!(
            pollster::block_on(stolen.put_entry(&later, None)),
            Ok(Written::Conflict)
        );
        let unread = store(Model {
            on_write: Some(OnWrite::Unreadable),
            ..Model::default()
        })
        .with(herald_testing::tried_once());
        assert!(matches!(
            pollster::block_on(unread.put_entry(&entry, None)),
            Err(StoreError::Unavailable { .. })
        ));
    }

    #[test]
    fn a_lock_is_released_only_where_it_is_still_this_run_s() {
        let entry = Entry::new(key());
        let (github, store) = shared(Model {
            stolen: true,
            ..Model::default()
        });
        assert_eq!(
            pollster::block_on(store.put_entry(&entry, None)),
            Ok(Written::Conflict)
        );
        assert_eq!(holder(&github).as_deref(), Some(OTHER_RUN));
    }

    #[test]
    fn a_write_or_removal_naming_a_record_since_replaced_changes_nothing() {
        let store = store(Model::default());
        let records = store.records();
        assert_eq!(
            pollster::block_on(records.remove("pins/r.json", "x")),
            Ok(Wrote::Written)
        );
        assert_eq!(
            pollster::block_on(records.write("pins/r.json", b"one", None)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            pollster::block_on(records.write("pins/r.json", b"two", None)),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            pollster::block_on(records.remove("pins/r.json", "two")),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            pollster::block_on(records.write("pins/r.json", b"two", Some("one"))),
            Ok(Wrote::Written)
        );
    }

    /// A store over a model that keeps `one` at `pins/r.json`, the model,
    /// and the name of the variable it is kept in.
    fn keeping() -> (
        std::sync::Arc<GitHub>,
        RepoVariablesStore<'static, Shared>,
        String,
    ) {
        let (github, store) = shared(Model::default());
        assert_eq!(
            pollster::block_on(store.records().write("pins/r.json", b"one", None)),
            Ok(Wrote::Written)
        );
        let kept = github
            .model
            .lock()
            .unwrap()
            .variables
            .keys()
            .next()
            .cloned();
        (github, store, kept.unwrap())
    }

    #[test]
    fn a_record_removed_while_it_is_written_again_is_another_run_s_change() {
        let (github, store, kept) = keeping();
        github.model.lock().unwrap().gone = Some(kept);
        assert_eq!(
            pollster::block_on(store.records().write("pins/r.json", b"two", Some("one"))),
            Ok(Wrote::Conflict)
        );
        assert_eq!(holder(&github), None);
    }

    #[test]
    fn a_record_another_run_removes_first_is_removed() {
        let (github, store, kept) = keeping();
        github.model.lock().unwrap().gone = Some(kept);
        assert_eq!(
            pollster::block_on(store.records().remove("pins/r.json", "one")),
            Ok(Wrote::Written)
        );
    }

    #[test]
    fn a_change_github_refuses_is_neither_made_nor_another_run_s() {
        for (method, value) in [("PATCH", Some(&b"two"[..])), ("DELETE", None)] {
            let (github, store, _) = keeping();
            github.model.lock().unwrap().fail = Some((method.to_owned(), 500));
            let records = store.records();
            let changed = match value {
                Some(value) => pollster::block_on(records.write("pins/r.json", value, Some("one"))),
                None => pollster::block_on(records.remove("pins/r.json", "one")),
            };
            assert_eq!(
                changed,
                Err(StoreError::Unavailable {
                    reason: "GitHub answered 500".to_owned()
                }),
                "{method}"
            );
        }
    }

    #[test]
    fn a_listing_that_never_ends_names_no_records() {
        let mut model = Model {
            endless: true,
            ..Model::default()
        };
        model
            .variables
            .insert("DEPLOY_TARGET".to_owned(), ("prod".to_owned(), None));
        assert_eq!(
            pollster::block_on(store(model).records().list("pins")),
            Err(StoreError::Unavailable {
                reason: "GitHub listed more variables than a repository keeps, so not every record was read".to_owned()
            })
        );
    }

    #[test]
    fn a_variable_shown_without_its_value_and_a_repository_that_is_none_are_told() {
        struct Answering(u16, &'static str, &'static [(&'static str, &'static str)]);

        impl Http for Answering {
            async fn send(&self, _: Request) -> Result<Response, HttpError> {
                Ok(Response::new(
                    self.0,
                    lunarlight_http::Headers::received(self.2.iter().copied()),
                    self.1.as_bytes().to_vec(),
                ))
            }
        }

        let read = |repository: &str, github: Answering| {
            let store = RepoVariables::new(repository, None).store(github, THIS_RUN, writer());
            pollster::block_on(store.records().read("pins/r.json")).unwrap_err()
        };
        assert!(matches!(
            read("o/r", Answering(200, r#"{"name":"HERALD_A"}"#, &[])),
            StoreError::Corrupt { reason } if reason == "HERALD_A: it is shown without its value"
        ));
        assert_eq!(
            read("o/r", Answering(403, "{}", &[("Retry-After", "60")])),
            StoreError::Unavailable {
                reason: "GitHub answered 403: its rate limit was reached".to_owned()
            }
        );
        assert!(matches!(
            read("o", Answering(200, "{}", &[])),
            StoreError::Unavailable { reason } if reason.contains("names nothing the forge has")
        ));
        let missing =
            RepoVariables::new("o/r", None).store(Answering(404, "{}", &[]), THIS_RUN, writer());
        assert_eq!(
            pollster::block_on(missing.records().list("pins")),
            Err(StoreError::Unavailable {
                reason: "GitHub answered 404".to_owned()
            })
        );
    }

    fn failing(at: &str, status: u16) -> RepoVariablesStore<'static, GitHub> {
        store(Model {
            fail: Some((at.to_owned(), status)),
            ..Model::default()
        })
    }

    #[test]
    fn what_github_refuses_or_garbles_says_so() {
        let entry = Entry::new(key());
        assert_eq!(
            pollster::block_on(failing("POST", 403).put_entry(&entry, None)),
            Err(StoreError::Unavailable {
                reason: "GitHub answered 403: the token cannot write the repository's variables; give the store a token with the Variables permission, or its App Variables: write on the repository".to_owned()
            })
        );
        assert_eq!(
            pollster::block_on(failing("GET", 500).entry(&key())),
            Err(StoreError::Unavailable {
                reason: "GitHub answered 500".to_owned()
            })
        );
        assert!(matches!(
            pollster::block_on(failing("GET", 200).entry(&key())),
            Err(StoreError::Corrupt { .. })
        ));
        assert!(matches!(
            pollster::block_on(failing("GET", 200).every_schedule()),
            Err(StoreError::Corrupt { .. })
        ));
        assert!(matches!(
            pollster::block_on(failing("GET", 502).every_schedule()),
            Err(StoreError::Unavailable { .. })
        ));
        assert!(matches!(
            pollster::block_on(failing("PATCH", 500).put_pinned(&RouteId::new("r"), "1")),
            Ok(())
        ));
        let pinned = failing("PATCH", 500);
        pollster::block_on(pinned.put_pinned(&RouteId::new("r"), "1")).unwrap();
        assert!(matches!(
            pollster::block_on(pinned.put_pinned(&RouteId::new("r"), "2")),
            Err(StoreError::Unavailable { .. })
        ));
        let unlocking = failing(&format!("/{LOCK}"), 500);
        assert!(matches!(
            pollster::block_on(unlocking.put_entry(&entry, None)),
            Err(StoreError::Unavailable { .. })
        ));
    }

    #[test]
    fn a_refused_create_of_a_variable_that_exists_is_no_other_run_s_write_unless_it_is_a_conflict()
    {
        let mut held = locked(Some("2026-11-01T11:55:00Z"));
        held.fail = Some(("POST".to_owned(), 403));
        assert!(matches!(
            pollster::block_on(store(held).put_entry(&Entry::new(key()), None)),
            Err(StoreError::Unavailable { .. })
        ));
    }

    #[test]
    fn a_repository_holding_as_many_variables_as_github_keeps_refuses_a_record_and_says_why() {
        for status in [409, 422] {
            let variables = (0..500)
                .map(|at| (format!("V{at}"), ("v".to_owned(), None)))
                .collect();
            let full = store(Model {
                variables,
                full: Some(status),
                ..Model::default()
            });
            assert_eq!(
                pollster::block_on(full.put_entry(&Entry::new(key()), None)),
                Err(StoreError::Refused {
                    reason: "the repository holds 500 variables, the most GitHub keeps in one, and each record herald keeps is one; lower [store] keep_ledger and the other keeps, or keep herald's records in a store that holds more".to_owned()
                })
            );
        }
    }

    struct Unreachable;

    impl Http for Unreachable {
        async fn send(&self, _: Request) -> Result<Response, HttpError> {
            Err(herald_testing::late())
        }
    }

    #[test]
    fn an_unreachable_github_is_an_unavailable_store() {
        let variables = RepoVariables::new("o/r", Some("https://ghe.example/api/v3/"));
        assert_eq!(variables.api(), "https://ghe.example/api/v3");
        assert_eq!(
            pollster::block_on(
                variables
                    .store(Unreachable, THIS_RUN, writer())
                    .entry(&key())
            ),
            Err(StoreError::Unavailable {
                reason: "https://elsewhere.example did not answer in time: no answer is scripted"
                    .to_owned()
            })
        );
    }

    #[test]
    fn a_write_github_never_answers_is_not_said_to_be_another_run_s() {
        let store = store(Model {
            silent: Some(Method::Post),
            ..Model::default()
        });
        assert_eq!(
            pollster::block_on(store.records().write("pins/r.json", b"one", None)),
            Err(StoreError::Unavailable {
                reason: "https://elsewhere.example did not answer in time: no answer is scripted"
                    .to_owned()
            })
        );
    }

    #[test]
    fn a_minted_writer_is_asked_as_the_store_writes_and_its_refusal_leaves_the_store_unavailable() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let asked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&asked);
        let minted = Writer::Minted(Arc::new(
            move || -> Boxed<'static, Result<Secret<String>, String>> {
                counted.fetch_add(1, Ordering::SeqCst);
                Box::pin(std::future::ready(Ok(Secret::named(
                    "HERALD_STATE_TOKEN",
                    "minted",
                ))))
            },
        ));
        assert_eq!(format!("{minted:?}"), "Minted");
        assert!(format!("{:?}", writer()).starts_with("Token("));
        let store = RepoVariables::new("o/r", None).store(GitHub::default(), THIS_RUN, minted);
        assert!(pollster::block_on(store.entry(&key())).is_ok());
        assert!(asked.load(Ordering::SeqCst) >= 1);
        let refused = Writer::Minted(Arc::new(
            || -> Boxed<'static, Result<Secret<String>, String>> {
                Box::pin(std::future::ready(Err(
                    "the GitHub App variables minted no token".to_owned(),
                )))
            },
        ));
        let store = RepoVariables::new("o/r", None).store(GitHub::default(), THIS_RUN, refused);
        assert_eq!(
            pollster::block_on(store.entry(&key())),
            Err(StoreError::Unavailable {
                reason: "the GitHub App variables minted no token".to_owned()
            })
        );
    }
}
