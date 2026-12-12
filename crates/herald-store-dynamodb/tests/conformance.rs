//! The DynamoDB store against a model of DynamoDB's API, through the
//! conformance suite every store passes, and through the answers a table
//! that is missing, refusing or changed underneath gives.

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
    use herald_ports::{Http, HttpError, RecordOptions, Request, Response, Secret, StoreError};
    use herald_records::{RecordBackend, Wrote};
    use herald_store_dynamodb::StoreOptions;
    use herald_store_dynamodb::{Credentials, Dynamodb, DynamodbStore};
    use herald_testing::{FakeClock, FakeSecrets, store_conformance};
    use serde_json::{Value, json};

    /// The most items the model answers a query with in one page.
    const PAGE: usize = 2;

    #[derive(Debug, Default)]
    struct Model {
        items: BTreeMap<(String, String), Value>,
        fail: Option<(String, u16, String)>,
        unsigned: u32,
    }

    #[derive(Debug, Default)]
    struct Table {
        model: Mutex<Model>,
    }

    fn reply(status: u16, body: &Value) -> Response {
        Response {
            status,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        }
    }

    fn failed(kind: &str) -> Response {
        reply(
            400,
            &json!({ "__type": format!("com.amazonaws.dynamodb.v20120810#{kind}"), "message": "no" }),
        )
    }

    fn text<'a>(body: &'a Value, pointer: &str) -> &'a str {
        body.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    fn key(body: &Value, at: &str) -> (String, String) {
        (
            text(body, &format!("/{at}/pk/S")).to_owned(),
            text(body, &format!("/{at}/sk/S")).to_owned(),
        )
    }

    fn holds(body: &Value, current: Option<&Value>) -> bool {
        match text(body, "/ConditionExpression") {
            "attribute_not_exists(#pk)" => current.is_none(),
            "#stamp = :stamp" => current.is_some_and(|item| {
                text(item, "/stamp/S") == text(body, "/ExpressionAttributeValues/:stamp/S")
            }),
            _ => false,
        }
    }

    impl Model {
        fn answer(&mut self, action: &str, body: &Value) -> Response {
            if let Some((failing, status, kind)) = &self.fail
                && failing == action
            {
                let mut answer = failed(kind);
                answer.status = *status;
                return answer;
            }
            match action {
                "GetItem" => match self.items.get(&key(body, "Key")) {
                    Some(item) => reply(200, &json!({ "Item": item })),
                    None => reply(200, &json!({})),
                },
                "Query" => {
                    assert_eq!(
                        text(body, "/KeyConditionExpression"),
                        "#pk = :pk AND begins_with(#sk, :sk)"
                    );
                    let partition = text(body, "/ExpressionAttributeValues/:pk/S");
                    let under = text(body, "/ExpressionAttributeValues/:sk/S");
                    let after = text(body, "/ExclusiveStartKey/sk/S");
                    let found: Vec<&Value> = self
                        .items
                        .iter()
                        .filter(|((pk, sk), _)| {
                            pk == partition && sk.starts_with(under) && sk.as_str() > after
                        })
                        .map(|(_, item)| item)
                        .collect();
                    let mut answer =
                        json!({ "Items": found.iter().take(PAGE).collect::<Vec<_>>() });
                    if found.len() > PAGE
                        && let (Some(last), Some(object)) =
                            (found.get(PAGE - 1), answer.as_object_mut())
                    {
                        object.insert(
                            "LastEvaluatedKey".to_owned(),
                            json!({ "pk": last.get("pk"), "sk": last.get("sk") }),
                        );
                    }
                    reply(200, &answer)
                }
                "PutItem" => {
                    let at = key(body, "Item");
                    if !holds(body, self.items.get(&at)) {
                        return failed("ConditionalCheckFailedException");
                    }
                    self.items
                        .insert(at, body.get("Item").cloned().unwrap_or_default());
                    reply(200, &json!({}))
                }
                "DeleteItem" => {
                    let at = key(body, "Key");
                    if !holds(body, self.items.get(&at)) {
                        return failed("ConditionalCheckFailedException");
                    }
                    self.items.remove(&at);
                    reply(200, &json!({}))
                }
                _ => failed("UnknownOperationException"),
            }
        }
    }

    impl Http for &Table {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            let header = |name: &str| {
                request
                    .headers
                    .iter()
                    .find(|(header, _)| header.eq_ignore_ascii_case(name))
                    .map(|(_, value)| value.expose())
                    .unwrap_or_default()
            };
            let mut model = self.model.lock().unwrap();
            if !header("Authorization").starts_with("AWS4-HMAC-SHA256 Credential=AKID/") {
                model.unsigned += 1;
            }
            assert_eq!(request.url.expose(), "http://localhost:8000/");
            let action = header("X-Amz-Target")
                .strip_prefix("DynamoDB_20120810.")
                .unwrap_or_default()
                .to_owned();
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(body.get("TableName"), Some(&json!("herald")));
            Ok(model.answer(&action, &body))
        }
    }

    fn table() -> Dynamodb {
        Dynamodb::new(
            "herald",
            "eu-west-1",
            Some("http://localhost:8000/"),
            Credentials {
                access_key_id: Secret::new("AWS_ACCESS_KEY_ID", "AKID"),
                secret_access_key: Secret::new("AWS_SECRET_ACCESS_KEY", "secret"),
                session_token: None,
            },
        )
    }

    fn clock() -> FakeClock {
        FakeClock::at("2026-11-05T23:00:00Z".parse().unwrap())
    }

    fn kept<H: Http>(http: H, nonce: &str) -> DynamodbStore<H, FakeClock> {
        table()
            .store(http, clock(), nonce.to_owned(), RecordOptions::default())
            .unwrap()
    }

    fn store(model: &Table) -> DynamodbStore<&Table, FakeClock> {
        kept(model, "run")
    }

    #[test]
    fn a_table_passes_the_conformance_suite_with_every_request_signed() {
        let model = Table::default();
        assert_eq!(
            pollster::block_on(store_conformance(&store(&model))),
            Ok(())
        );
        assert_eq!(model.model.lock().unwrap().unsigned, 0);
    }

    #[test]
    fn the_endpoint_is_the_region_s_own_or_the_one_named() {
        let own = Dynamodb::new(
            "herald",
            "eu-west-1",
            None,
            Credentials {
                access_key_id: Secret::new("A", "a"),
                secret_access_key: Secret::new("B", "b"),
                session_token: Some(Secret::new("C", "c")),
            },
        );
        assert_eq!(own.api(), "https://dynamodb.eu-west-1.amazonaws.com");
        assert_eq!(own.host(), "dynamodb.eu-west-1.amazonaws.com");
        assert_eq!(table().api(), "http://localhost:8000");
        assert_eq!(table().host(), "localhost:8000");
    }

    #[test]
    fn a_request_is_signed_for_the_host_the_client_reaches() {
        let named = |endpoint: &str| {
            Dynamodb::new(
                "herald",
                "eu-west-1",
                Some(endpoint),
                Credentials {
                    access_key_id: Secret::new("A", "a"),
                    secret_access_key: Secret::new("B", "b"),
                    session_token: None,
                },
            )
        };
        assert_eq!(
            named("https://bot@DynamoDB.Example:443/").host(),
            "dynamodb.example"
        );
        assert_eq!(named("http://[::1]:8000").host(), "[::1]:8000");
        assert_eq!(named("localhost:8000").host(), "");
    }

    #[test]
    fn a_record_is_an_item_in_lunarlight_s_layout_listed_page_by_page() {
        let model = Table::default();
        let kept = store(&model);
        let records = kept.records();
        for name in ["a", "b", "c", "d", "e"] {
            assert_eq!(
                pollster::block_on(records.write(&format!("ledger/{name}.json"), b"{}", None)),
                Ok(Wrote::Written)
            );
        }
        assert_eq!(pollster::block_on(records.list("ledger")).unwrap().len(), 5);
        let read = pollster::block_on(records.read("ledger/a.json"))
            .unwrap()
            .unwrap();
        assert_eq!(
            model
                .model
                .lock()
                .unwrap()
                .items
                .get(&("herald/".to_owned(), "/ledger/a.json/".to_owned())),
            Some(&json!({
                "pk": { "S": "herald/" },
                "sk": { "S": "/ledger/a.json/" },
                "value": { "B": STANDARD.encode(b"{}") },
                "stamp": { "S": read.token },
            }))
        );
        assert_eq!(
            pollster::block_on(records.write("ledger/a.json", b"[]", Some("0"))),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            pollster::block_on(records.remove("ledger/a.json", &read.token)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            pollster::block_on(records.write("ledger/a.json", b"{}", None)),
            Ok(Wrote::Written)
        );
        let remade = pollster::block_on(records.read("ledger/a.json"))
            .unwrap()
            .unwrap();
        assert_ne!(remade.token, read.token);
        assert_eq!(
            pollster::block_on(records.write("ledger/a.json", b"[1]", Some(&remade.token))),
            Ok(Wrote::Written)
        );
        assert_eq!(
            pollster::block_on(records.write("ledger/a.json", b"[2]", Some(&remade.token))),
            Ok(Wrote::Conflict)
        );
        assert_eq!(
            pollster::block_on(records.write("ledger/f.json", &[0xff], None)),
            Ok(Wrote::Written)
        );
    }

    #[test]
    fn each_versionstamp_is_the_run_s_nonce_and_a_count_no_two_stores_of_the_run_repeat() {
        let model = Table::default();
        let stamp = |nonce: &str, at: &str| {
            let records = kept(&model, nonce);
            let records = records.records();
            pollster::block_on(records.write(at, b"{}", None)).unwrap();
            pollster::block_on(records.read(at)).unwrap().unwrap().token
        };
        let first = stamp("run-a", "ledger/a.json");
        let again = stamp("run-a", "ledger/b.json");
        let other = stamp("run-b", "ledger/c.json");
        assert!(first.starts_with("run-a-"), "{first}");
        assert!(again.starts_with("run-a-"), "{again}");
        assert_ne!(first, again);
        assert!(other.starts_with("run-b-"), "{other}");
    }

    #[test]
    fn a_missing_table_a_refusal_and_a_foreign_item_are_each_said() {
        let model = Table::default();
        let kept = store(&model);
        let records = kept.records();
        model.model.lock().unwrap().fail = Some((
            "GetItem".to_owned(),
            400,
            "ResourceNotFoundException".to_owned(),
        ));
        assert_eq!(
            pollster::block_on(records.read("ledger/a.json")),
            Err(StoreError::Unavailable {
                reason: "the key-value store could not be reached: DynamoDB answered 400 ResourceNotFoundException".to_owned()
            })
        );
        model.model.lock().unwrap().fail =
            Some(("PutItem".to_owned(), 500, "InternalServerError".to_owned()));
        assert_eq!(
            pollster::block_on(records.write("ledger/a.json", b"{}", None)),
            Err(StoreError::Unavailable {
                reason: "the key-value store could not be reached: DynamoDB answered 500 InternalServerError".to_owned()
            })
        );
        model.model.lock().unwrap().fail = None;
        model.model.lock().unwrap().items.insert(
            ("herald/".to_owned(), "/ledger/x.json/".to_owned()),
            json!({ "pk": { "S": "herald/" }, "sk": { "S": "/ledger/x.json/" } }),
        );
        assert_eq!(
            pollster::block_on(records.read("ledger/x.json")),
            Err(StoreError::Unavailable {
                reason: "the key-value store could not be reached: the table holds an item that is not this store's".to_owned()
            })
        );
    }

    #[derive(Debug)]
    struct Unreachable;

    impl Http for Unreachable {
        async fn send(&self, _: Request) -> Result<Response, HttpError> {
            Err(HttpError::TimedOut)
        }
    }

    #[test]
    fn a_table_that_cannot_be_reached_is_unavailable() {
        let unreachable = kept(Unreachable, "seed");
        assert!(matches!(
            pollster::block_on(unreachable.records().read("ledger/a.json")),
            Err(StoreError::Unavailable { .. })
        ));
    }

    #[test]
    fn a_credential_or_a_region_lunarlight_cannot_sign_with_is_refused_before_the_store_is_made() {
        let expiring = Dynamodb::new(
            "herald",
            "eu-west-1",
            Some("http://localhost:8000/"),
            Credentials {
                access_key_id: Secret::new("AWS_ACCESS_KEY_ID", "AKID"),
                secret_access_key: Secret::new("AWS_SECRET_ACCESS_KEY", "secret"),
                session_token: Some(Secret::expiring(
                    "AWS_SESSION_TOKEN",
                    "t",
                    "2026-11-05T23:00:00Z".parse().unwrap(),
                )),
            },
        );
        let model = Table::default();
        assert!(
            expiring
                .store(&model, clock(), "seed".to_owned(), RecordOptions::default())
                .is_err()
        );
        let unsigned = Dynamodb::new(
            "herald",
            "eu west",
            Some("http://localhost:8000/"),
            Credentials {
                access_key_id: Secret::new("AWS_ACCESS_KEY_ID", "AKID"),
                secret_access_key: Secret::new("AWS_SECRET_ACCESS_KEY", "secret"),
                session_token: None,
            },
        );
        assert!(
            unsigned
                .store(&model, clock(), "seed".to_owned(), RecordOptions::default())
                .is_err()
        );
    }

    #[test]
    fn a_table_is_reached_in_the_region_given_or_set_with_the_credentials_named() {
        let credentials = || {
            FakeSecrets::default()
                .with("AWS_ACCESS_KEY_ID", "AKID")
                .with("AWS_SECRET_ACCESS_KEY", "secret")
        };
        let secrets = credentials();
        let given: StoreOptions = serde_json::from_str(r#"{"region": "eu-west-1"}"#).unwrap();
        let reached = pollster::block_on(Dynamodb::reached(&given, &secrets)).unwrap();
        assert_eq!(reached.api(), "https://dynamodb.eu-west-1.amazonaws.com");
        let set = credentials()
            .with("AWS_REGION", "us-east-2")
            .with("AWS_SESSION_TOKEN", "t");
        let reached =
            pollster::block_on(Dynamodb::reached(&StoreOptions::default(), &set)).unwrap();
        assert_eq!(reached.api(), "https://dynamodb.us-east-2.amazonaws.com");
        assert_eq!(
            pollster::block_on(Dynamodb::reached(&StoreOptions::default(), &secrets)).err(),
            Some("AWS_REGION is not set; give the dynamodb store a region".to_owned())
        );
        assert_eq!(
            pollster::block_on(Dynamodb::reached(&given, &FakeSecrets::default())).err(),
            Some(
                "AWS_ACCESS_KEY_ID is not set; the dynamodb store signs its requests with it"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_region_set_that_no_request_can_be_signed_for_is_refused() {
        let secrets = FakeSecrets::default()
            .with("AWS_ACCESS_KEY_ID", "AKID")
            .with("AWS_SECRET_ACCESS_KEY", "secret")
            .with("AWS_REGION", "eu west");
        assert_eq!(
            pollster::block_on(Dynamodb::reached(&StoreOptions::default(), &secrets)).err(),
            Some(
                "AWS_REGION is set, but it is no AWS region; write it with ASCII letters, digits and `-` alone, such as \"eu-west-1\""
                    .to_owned()
            )
        );
    }
}
