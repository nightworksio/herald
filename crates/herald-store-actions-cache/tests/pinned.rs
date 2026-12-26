//! What the Actions-cache store asks of the cache service and keeps there,
//! byte for byte, so each release of herald reads what another wrote.

#[cfg(test)]
mod pinned {
    use std::sync::Arc;

    use herald_core::itself::USER_AGENT;
    use herald_ports::{Asking as _, Outbound};
    use herald_records::{RecordBackend, Wrote};
    use herald_store_actions_cache::{ActionsCache, ActionsCacheStore};
    use herald_testing::ScriptedHttp;
    use lunarlight_http::{Headers, Http, HttpError, Request, Response};
    use lunarlight_secret::Secret;

    /// The run's token for the service, in these tests alone.
    const TOKEN: &str = "runtime-token";
    /// The query a signed address grants its blob by, in these tests alone.
    const SIGNATURE: &str = "sv=2025-01-05&sig=s3cr3t%2B";
    /// The document of the generation 1, whose one record holds `one`.
    const FIRST: &str = r#"{"number":1,"records":{"pins/r.json":{"written":1,"bytes":"b25l"}}}"#;
    /// The document of the generation 2, a second record written after
    /// [`FIRST`].
    const SECOND: &str = r#"{"number":2,"records":{"notes/n.json":{"written":2,"bytes":"dHdv"},"pins/r.json":{"written":1,"bytes":"b25l"}}}"#;

    #[derive(Clone)]
    struct Wire(Arc<ScriptedHttp>);

    impl Http for Wire {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            self.0.send(request)
        }
    }

    fn wire(answers: &[&str]) -> Wire {
        let answers = answers
            .iter()
            .map(|body| Response::new(200, Headers::new(), body.as_bytes().to_vec()))
            .collect();
        Wire(Arc::new(ScriptedHttp::new(answers)))
    }

    fn store(service: &Wire, blobs: &Wire) -> ActionsCacheStore<'static, Wire> {
        let blobs = blobs.clone();
        ActionsCache::new(
            "https://results.example/",
            Secret::named("ACTIONS_RUNTIME_TOKEN", TOKEN),
            None,
        )
        .unwrap()
        .store(
            service.clone(),
            Box::new(move |origin| {
                assert_eq!(origin, "https://blobs.example");
                Ok(blobs.clone())
            }),
        )
    }

    /// Each request `wire` took, as HTTP writes it, its secrets exposed.
    fn sent(wire: &Wire) -> Vec<String> {
        wire.0
            .requests()
            .iter()
            .map(|request| {
                let headers = request
                    .headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {}\n", value.expose().as_str()))
                    .collect::<Vec<_>>()
                    .concat();
                format!(
                    "{} {}\n{headers}\n{}",
                    request.method,
                    request.url.expose().as_str(),
                    String::from_utf8_lossy(&request.body)
                )
            })
            .collect()
    }

    fn called(method: &str, body: &str) -> String {
        format!(
            "POST https://results.example/twirp/github.actions.results.api.v1.CacheService/{method}\n\
             Content-Type: application/json\n\
             Accept: application/json\n\
             Authorization: Bearer {TOKEN}\n\
             User-Agent: {USER_AGENT}\n\
             \n{body}"
        )
    }

    fn looked_up() -> String {
        called(
            "GetCacheEntryDownloadURL",
            r#"{"key":"herald-state-","restore_keys":["herald-state-"],"version":"514567f3aac3eee4eded2f7416de16186bc488fbfc99341324de7a200c712123"}"#,
        )
    }

    #[test]
    fn a_first_write_asks_for_the_newest_generation_and_saves_the_first() {
        let upload =
            format!(r#"{{"ok":true,"signed_upload_url":"https://blobs.example/1?{SIGNATURE}"}}"#);
        let service = wire(&[r#"{"ok":false}"#, &upload, r#"{"ok":true,"entry_id":"7"}"#]);
        let blobs = wire(&[""]);
        let store = store(&service, &blobs);
        assert_eq!(
            pollster::block_on(store.records().write("pins/r.json", b"one", None)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            sent(&service),
            [
                looked_up(),
                called(
                    "CreateCacheEntry",
                    r#"{"key":"herald-state-00000000000000000001","version":"514567f3aac3eee4eded2f7416de16186bc488fbfc99341324de7a200c712123"}"#
                ),
                called(
                    "FinalizeCacheEntryUpload",
                    r#"{"key":"herald-state-00000000000000000001","size_bytes":"67","version":"514567f3aac3eee4eded2f7416de16186bc488fbfc99341324de7a200c712123"}"#
                ),
            ]
        );
        assert_eq!(
            sent(&blobs),
            [format!(
                "PUT https://blobs.example/1?{SIGNATURE}\n\
                 x-ms-blob-type: BlockBlob\n\
                 Content-Type: application/octet-stream\n\
                 \n{FIRST}"
            )]
        );
    }

    #[test]
    fn a_generation_a_release_wrote_is_read_and_the_next_is_written_after_it() {
        let found = format!(
            r#"{{"ok":true,"signed_download_url":"https://blobs.example/1?{SIGNATURE}","matched_key":"herald-state-00000000000000000001"}}"#
        );
        let upload =
            format!(r#"{{"ok":true,"signed_upload_url":"https://blobs.example/2?{SIGNATURE}"}}"#);
        let service = wire(&[&found, &upload, r#"{"ok":true,"entry_id":"8"}"#]);
        let blobs = wire(&[FIRST, ""]);
        let store = store(&service, &blobs);
        let records = store.records();
        assert_eq!(
            pollster::block_on(records.read("pins/r.json"))
                .unwrap()
                .map(|blob| (blob.token, blob.bytes)),
            Some(("1".to_owned(), b"one".to_vec()))
        );
        assert_eq!(
            pollster::block_on(records.write("notes/n.json", b"two", None)),
            Ok(Wrote::Written)
        );
        assert_eq!(sent(&service).first(), Some(&looked_up()));
        assert_eq!(
            sent(&blobs),
            [
                format!("GET https://blobs.example/1?{SIGNATURE}\n\n"),
                format!(
                    "PUT https://blobs.example/2?{SIGNATURE}\n\
                     x-ms-blob-type: BlockBlob\n\
                     Content-Type: application/octet-stream\n\
                     \n{SECOND}"
                ),
            ]
        );
    }

    #[test]
    fn each_request_is_sent_once_unless_it_is_a_download_and_reads_as_much_as_the_config_says() {
        let found = r#"{"ok":true,"signed_download_url":"https://blobs.example/1","matched_key":"herald-state-00000000000000000001"}"#;
        let service = wire(&[
            found,
            r#"{"ok":true,"signed_upload_url":"https://blobs.example/2"}"#,
            r#"{"ok":true,"entry_id":"8"}"#,
        ]);
        let blobs = wire(&[FIRST, ""]);
        pollster::block_on(
            store(&service, &blobs)
                .records()
                .write("notes/n.json", b"two", None),
        )
        .unwrap();
        let repeated =
            |wire: &Wire| -> Vec<bool> { wire.0.requests().iter().map(Request::repeats).collect() };
        assert_eq!(repeated(&service), [false, false, false]);
        assert_eq!(repeated(&blobs), [true, false]);
        for body in [1024, Outbound::BODY, Outbound::BODY_MOST] {
            for request in [service.0.requests(), blobs.0.requests()].concat() {
                assert_eq!(request.within(body).reads(), body);
            }
        }
    }

    /// Every way herald shows `request`: as a dry run, a log and a `Debug`
    /// print show it.
    fn shown(request: &Request) -> String {
        format!("{request}\n{request:?}\n{}", request.shown())
    }

    #[test]
    fn no_request_error_or_debug_print_shows_the_token_or_a_signed_url() {
        let found = format!(
            r#"{{"ok":true,"signed_download_url":"https://blobs.example/1?{SIGNATURE}","matched_key":"herald-state-00000000000000000001"}}"#
        );
        let upload =
            format!(r#"{{"ok":true,"signed_upload_url":"https://blobs.example/2?{SIGNATURE}"}}"#);
        let service = wire(&[&found, &upload, r#"{"ok":true,"entry_id":"8"}"#]);
        let blobs = wire(&[FIRST, ""]);
        let kept = store(&service, &blobs);
        pollster::block_on(kept.records().write("notes/n.json", b"two", None)).unwrap();
        let mut seen: Vec<String> = [service.0.requests(), blobs.0.requests()]
            .concat()
            .iter()
            .map(shown)
            .collect();
        assert!(
            seen.iter()
                .any(|shown| shown.contains("GET [REDACTED:the Actions cache's signed URL]"))
        );
        seen.push(format!("{:?}", kept.records()));
        let unanswered = store(&wire(&[&found]), &wire(&[]));
        let late = pollster::block_on(unanswered.records().read("pins/r.json")).unwrap_err();
        assert_eq!(
            late.to_string(),
            "the store could not be reached: [REDACTED] did not answer in time: no answer is scripted"
        );
        let garbled = found.replace("herald-state-", "");
        for answer in [
            found.replace("https://", "http://"),
            found.replace("https://", "https://bot@"),
            garbled,
            found.replace(r#""ok":true"#, r#""ok":"yes""#),
        ] {
            let refused = store(&wire(&[&answer]), &wire(&[]));
            let error = pollster::block_on(refused.records().read("pins/r.json")).unwrap_err();
            seen.push(format!("{error}\n{error:?}"));
        }
        for shown in seen {
            for secret in [TOKEN, SIGNATURE, "s3cr3t", "blobs.example/"] {
                assert!(!shown.contains(secret), "{shown}");
            }
        }
    }

    #[test]
    fn an_answer_that_says_it_is_no_json_is_not_read() {
        let page = Wire(Arc::new(ScriptedHttp::new(vec![Response::new(
            200,
            Headers::received([("Content-Type", "text/html")]),
            br#"{"ok":false}"#.to_vec(),
        )])));
        assert_eq!(
            pollster::block_on(store(&page, &wire(&[])).records().read("pins/r.json"))
                .unwrap_err()
                .to_string(),
            "a record in the store could not be read: the Actions cache's answer: it is not the JSON its method answers"
        );
    }

    #[test]
    fn a_refusal_that_repeats_the_token_is_told_by_its_status_alone() {
        let refused = Wire(Arc::new(ScriptedHttp::new(vec![Response::new(
            401,
            Headers::new(),
            format!(r#"{{"code":"unauthenticated","msg":"bad token {TOKEN}"}}"#).into_bytes(),
        )])));
        assert_eq!(
            pollster::block_on(store(&refused, &wire(&[])).records().read("pins/r.json"))
                .unwrap_err()
                .to_string(),
            "the store could not be reached: the Actions cache answered 401"
        );
    }
}
