use super::*;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test writes the fixtures it reads"
)]
fn every_request_a_fixture_records_is_found_with_its_path() {
    let dir = std::env::temp_dir().join(format!("herald-requested-{}", std::process::id()));
    let nested = dir.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(
        dir.join("a.reference.json"),
        r#"{"exchanges": [{"request": {"method": "POST", "url": "https://discord.com/api/v10/channels/1/messages?wait=true"}}, {"request": {"method": "POST", "url": "[REDACTED:WEBHOOK]"}}, {"request": {"url": "https://x.example/"}}]}"#,
    )
    .unwrap();
    std::fs::write(
        nested.join("b.json"),
        r#"[{"request": {"method": "GET", "url": "https://slack.com"}}, 1]"#,
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), "not a fixture").unwrap();
    let found = requested(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let said = found
        .iter()
        .map(|one| format!("{} {} {}", one.file, one.method, one.path))
        .collect::<Vec<_>>();
    assert_eq!(
        said,
        [
            "a.reference.json POST /api/v10/channels/1/messages",
            "a.reference.json POST [REDACTED:WEBHOOK]",
            "nested/b.json GET /",
        ]
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test writes the fixtures it reads"
)]
fn a_directory_that_is_missing_or_a_fixture_that_is_not_json_is_an_error() {
    let dir = std::env::temp_dir().join(format!("herald-unread-{}", std::process::id()));
    assert!(
        requested(&dir)
            .unwrap_err()
            .starts_with(&dir.display().to_string())
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.json"), "{").unwrap();
    let error = requested(&dir).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(error.starts_with("bad.json: "), "{error}");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test writes the code it reads"
)]
fn a_path_is_unwritten_where_a_literal_segment_is_in_no_code_file() {
    let dir = std::env::temp_dir().join(format!("herald-unwritten-{}", std::process::id()));
    let nested = dir.join("nested");
    let tests = dir.join("tests");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::write(
        dir.join("lib.rs"),
        "const A: &str = \"channels\";\n#[cfg(test)]\nmod tests {\n    \"inline\"\n}\n",
    )
    .unwrap();
    std::fs::write(nested.join("pins.rs"), r#"["pins", id]"#).unwrap();
    std::fs::write(
        nested.join("declared.rs"),
        "    call(Method::Get, \"/declared/only\"),\n        path: \"/declared/also\",\n",
    )
    .unwrap();
    std::fs::write(nested.join("tests.rs"), r#""threads""#).unwrap();
    std::fs::write(tests.join("more.rs"), r#""crosspost""#).unwrap();
    std::fs::write(dir.join("notes.txt"), "archived").unwrap();
    let missing = unwritten(
        [
            "/channels/{}/pins/*",
            "/channels/{}/threads",
            "/channels/crosspost",
            "/channels/archived",
            "/channels/inline",
            "[REDACTED:WEBHOOK]",
            "/",
            "/declared/{}",
            "/only",
            "/also",
        ],
        &[&dir],
    );
    let beside = unwritten(
        ["/channels/crosspost", "/channels/archived"],
        &[&dir, &tests],
    );
    let unread = unwritten(["/x"], &[&dir, &dir.join("gone")]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        missing.unwrap(),
        [
            "/channels/{}/threads",
            "/channels/crosspost",
            "/channels/archived",
            "/channels/inline",
            "/declared/{}",
            "/only",
            "/also"
        ]
    );
    assert_eq!(beside.unwrap(), ["/channels/archived"]);
    assert!(
        unread
            .unwrap_err()
            .ends_with("gone: No such file or directory (os error 2)")
    );
}

#[test]
fn a_path_is_read_without_its_origin_or_query() {
    assert_eq!(path_of("https://x.example/a/b?c=d"), "/a/b");
    assert_eq!(path_of("https://x.example"), "/");
    assert_eq!(path_of("[REDACTED:W]"), "[REDACTED:W]");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test writes the files it reads"
)]
fn a_file_that_is_not_text_is_an_error() {
    let dir = std::env::temp_dir().join(format!("herald-binary-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.json"), [0xff, 0xfe]).unwrap();
    std::fs::write(dir.join("b.rs"), [0xff, 0xfe]).unwrap();
    let fixtures = requested(&dir).unwrap_err();
    let code = unwritten(["/x"], &[&dir]).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(fixtures.starts_with("a.json: "), "{fixtures}");
    assert!(code.contains("b.rs: "), "{code}");
}

#[test]
fn a_call_is_undeclared_where_the_declaration_does_not_name_it() {
    let called = [("GET", "/a".to_owned()), ("POST", "/b".to_owned())];
    assert_eq!(
        undeclared(&called, |method, path| method == "GET" && path == "/a"),
        ["POST /b"]
    );
}
