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
        r#"{"exchanges": [{"request": {"method": "POST", "url": "https://discord.com/api/v10/channels/1/messages?wait=true"}}, {"request": {"method": "POST", "url": "«secret:WEBHOOK»"}}, {"request": {"url": "https://x.example/"}}]}"#,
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
            "a.reference.json POST «secret:WEBHOOK»",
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
