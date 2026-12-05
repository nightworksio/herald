use serde_json::json;

use super::*;

fn project(api_version: &str, versions: &[&str], files: &serde_json::Value) -> Vec<u8> {
    json!({
        "meta": {"api-version": api_version, "_last-serial": 7},
        "name": "python-dateutil",
        "versions": versions,
        "files": files,
    })
    .to_string()
    .into_bytes()
}

fn file(filename: &str, uploaded: &str, yanked: &serde_json::Value) -> serde_json::Value {
    json!({
        "filename": filename,
        "url": format!("https://files.example/{filename}"),
        "hashes": {"sha256": "00"},
        "upload-time": uploaded,
        "yanked": yanked,
        "size": 1,
    })
}

fn versions(body: &[u8]) -> Result<Vec<(String, String)>, SourceError> {
    found(&API, API.limit, body).map(|found| {
        found
            .into_iter()
            .map(|found| (found.version, found.published.to_string()))
            .collect()
    })
}

#[test]
fn a_project_s_name_is_normalised_and_checked_as_pep_503_and_508_write_it() {
    assert_eq!(normalized("Python_Dateutil"), "python-dateutil");
    assert_eq!(normalized("zope.interface"), "zope-interface");
    assert_eq!(normalized("a-_.b"), "a-b");
    assert_eq!(path("Foo.Bar"), "/foo-bar/");
    assert_eq!(
        page("Foo_Bar", "1.0rc1"),
        "https://pypi.org/project/foo-bar/1.0rc1/"
    );
    for name in ["boto3", "python-dateutil", "zope.interface", "A_1"] {
        assert!(writes(name), "{name}");
    }
    for name in ["-boto", "boto_", "a/b", "a b", ""] {
        assert!(!writes(name), "{name}");
    }
}

#[test]
fn each_version_is_published_when_its_first_file_not_yanked_was_uploaded() {
    let files = json!([
        file(
            "python-dateutil-2.8.2.tar.gz",
            "2021-07-08T10:00:00.000000Z",
            &json!(false)
        ),
        file(
            "python_dateutil-2.8.2-py2.py3-none-any.whl",
            "2021-07-08T09:00:00.123456Z",
            &json!(false)
        ),
        file(
            "python-dateutil-2.8.1.tar.gz",
            "2019-11-03T10:00:00Z",
            &json!(true)
        ),
        file(
            "python-dateutil-2.8.0.tar.gz",
            "2019-02-05T10:00:00Z",
            &json!("broken")
        ),
        file(
            "python-dateutil-2.9.0rc1.tar.gz",
            "2024-02-29T10:00:00Z",
            &json!(false)
        ),
        file(
            "python-dateutil-2.8.2.tar.gz.asc",
            "2021-07-08T10:00:00Z",
            &json!(false)
        ),
    ]);
    assert_eq!(
        versions(&project(
            "1.1",
            &["2.8.0", "2.8.1", "2.8.2", "2.9.0rc1", "3.0"],
            &files
        )),
        Ok(vec![
            ("2.8.2".to_owned(), "2021-07-08T09:00:00.123456Z".to_owned()),
            ("2.9.0rc1".to_owned(), "2024-02-29T10:00:00Z".to_owned()),
        ])
    );
}

#[test]
fn a_file_is_of_the_longest_version_its_name_holds_after_a_hyphen() {
    let named: BTreeMap<String, &str> = [("1.0", "1.0"), ("1.0.1", "1.0.1"), ("2.0rc1", "2.0RC1")]
        .into_iter()
        .map(|(lower, version)| (lower.to_owned(), version))
        .collect();
    assert_eq!(version_of("pkg-1.0.1.tar.gz", &named), Some("1.0.1"));
    assert_eq!(version_of("pkg-1.0.zip", &named), Some("1.0"));
    assert_eq!(version_of("pkg-1.0-py3-none-any.whl", &named), Some("1.0"));
    assert_eq!(version_of("Pkg-2.0RC1.tar.gz", &named), Some("2.0RC1"));
    assert_eq!(version_of("pkg-1.0-py2.7.egg", &named), Some("1.0"));
    assert_eq!(version_of("pkg-3.0.tar.gz", &named), None);
    assert_eq!(version_of("pkg-1.0.tar.gz.asc", &named), None);
}

#[test]
fn an_index_older_than_simple_api_1_1_or_without_upload_times_is_unreadable() {
    let files = json!([file(
        "pkg-1.0.tar.gz",
        "2026-01-01T00:00:00Z",
        &json!(false)
    )]);
    for api_version in ["1.0", "2.0", "1", "one"] {
        assert_eq!(
            versions(&project(api_version, &["1.0"], &files)),
            Err(SourceError::Unreadable {
                what: API.versions,
                reason: format!(
                    "it is Simple API {api_version}, and herald reads 1.1 or a later 1.x, which names a project's versions and each file's upload time (PEP 700)"
                ),
            }),
            "{api_version}"
        );
    }
    assert!(versions(&project("1.4", &["1.0"], &files)).is_ok());
    let without = json!({
        "meta": {"api-version": "1.1"},
        "versions": ["1.0"],
        "files": [{"filename": "pkg-1.0.tar.gz", "url": "u", "hashes": {}}],
    })
    .to_string();
    assert_eq!(
        versions(without.as_bytes()),
        Err(SourceError::Unreadable {
            what: API.versions,
            reason: "it gives pkg-1.0.tar.gz no upload-time, which herald reads as when its version was published (PEP 700)".to_owned(),
        })
    );
    let unversioned = json!({"meta": {"api-version": "1.1"}, "files": []}).to_string();
    assert!(versions(unversioned.as_bytes()).is_err());
}
