use std::num::NonZeroUsize;

use lunarlight_http::Headers;

use super::*;

const SINCE: &str = "2026-11-02T10:00:00Z";

const READ: &str = "2026-11-02T09:59:59Z";

const NEWEST: &str = "2026-11-03T10:00:00Z";

const RELEASES: &str = "https://forge.example/api/repos/o/r/releases?per_page=30";

const TAGS: &str = "https://forge.example/api/projects/o%2Fr/repository/tags?order_by=updated&sort=desc&per_page=30";

fn created(tag: &str, at: &str) -> Value {
    let mut listed = release(tag, at);
    listed["created_at"] = json!(at);
    listed
}

fn linked(body: &Value, next: &str) -> Response {
    Response {
        most: usize::MAX,
        headers: Headers::received(vec![("Link".to_owned(), format!("<{next}>; rel=\"next\""))]),
        ..answer(200, body, None)
    }
}

fn paging(pages: usize) -> Releases {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://forge.example/api".to_owned()),
        pages: NonZeroUsize::new(pages),
        ..SourceOptions::default()
    };
    Releases {
        origin: Origin::new(Forge::GitHub, &options, "o/r"),
        ..releases(
            Forge::GitHub,
            &[Signal::Release],
            (PrereleaseRule::Either, 0),
        )
    }
}

fn asked(http: &ScriptedHttp) -> Vec<String> {
    http.requests()
        .iter()
        .map(|asked| asked.url.expose().to_string())
        .collect()
}

fn tag(name: &str) -> Value {
    json!({"name": name, "message": "", "created_at": null, "commit": {"committed_date": NEWEST}})
}

#[test]
fn a_poll_reads_releases_back_by_their_link_until_a_page_holds_one_it_had_read() {
    let second = format!("{RELEASES}&page=2");
    let http = ScriptedHttp::new(vec![
        linked(&json!([created("v3", NEWEST)]), &second),
        answer(200, &json!([created("v2", SINCE)]), None),
        repository(Forge::GitHub),
    ]);
    let cursor = Cursor {
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let found = polled(&paging(4), &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(
        asked(&http),
        [
            RELEASES.to_owned(),
            second,
            "https://forge.example/api/repos/o/r".to_owned()
        ]
    );
    assert_eq!(
        identities(&found),
        [
            ("forge.example/7/v3", Some(Signal::Release)),
            ("forge.example/7/v2", Some(Signal::Release)),
        ]
    );
    assert_eq!(found.reached["release"].to_string(), NEWEST);
    assert!(!found.cut);
}

#[test]
fn a_poll_stops_reading_releases_back_at_its_most_pages_and_one_without_a_marker_reads_one_page() {
    let second = format!("{RELEASES}&page=2");
    let cursor = Cursor {
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let http = ScriptedHttp::new(vec![
        linked(&json!([created("v3", NEWEST)]), &second),
        repository(Forge::GitHub),
    ]);
    let found = polled(&paging(1), &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(asked(&http).len(), 2);
    assert_eq!(found.events.len(), 1);
    assert!(found.cut);
    let first = ScriptedHttp::new(vec![
        linked(&json!([created("v3", NEWEST)]), &second),
        repository(Forge::GitHub),
    ]);
    let found = polled(&paging(4), &first, None).unwrap().unwrap();
    assert_eq!(
        asked(&first),
        [
            RELEASES.to_owned(),
            "https://forge.example/api/repos/o/r".to_owned()
        ]
    );
    assert_eq!(found.reached["release"].to_string(), NEWEST);
    assert!(!found.cut);
    let quiet = ScriptedHttp::new(vec![unchanged()]);
    let kept = Cursor {
        etag: Some("r1".to_owned()),
        ..cursor
    };
    assert_eq!(polled(&paging(4), &quiet, Some(&kept)), Ok(None));
}

#[test]
fn a_poll_reads_tags_back_until_a_page_holds_a_tag_it_had_seen_where_it_kept_their_validators() {
    let second = format!("{TAGS}&page=2");
    let source = releases(Forge::GitLab, &[Signal::Tag], (PrereleaseRule::Tag, 0));
    let http = ScriptedHttp::new(vec![
        linked(&json!([tag("v3")]), &second),
        repository(Forge::GitLab),
        answer(200, &json!([tag("v2"), tag("v1")]), None),
    ]);
    let cursor = Cursor {
        signals: BTreeMap::from([(
            Signal::Tag,
            Validators {
                etag: Some("t1".to_owned()),
                last_modified: None,
            },
        )]),
        ..seen(&["forge.example/7/v1"])
    };
    let found = polled(&source, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(
        asked(&http),
        [
            TAGS.to_owned(),
            "https://forge.example/api/projects/o%2Fr".to_owned(),
            second.clone()
        ]
    );
    assert_eq!(
        identities(&found),
        [
            ("forge.example/7/v3", Some(Signal::Tag)),
            ("forge.example/7/v2", Some(Signal::Tag)),
        ]
    );
    assert!(!found.cut);
    let unkept = ScriptedHttp::new(vec![
        linked(&json!([tag("v3")]), &second),
        repository(Forge::GitLab),
    ]);
    let found = polled(&source, &unkept, Some(&seen(&["forge.example/7/v1"])))
        .unwrap()
        .unwrap();
    assert_eq!(unkept.asked().len(), 2);
    assert_eq!(
        identities(&found),
        [("forge.example/7/v3", Some(Signal::Tag))]
    );
}

fn one_a_page(forge: Forge, signals: &[Signal], rule: PrereleaseRule) -> Releases {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://forge.example/api".to_owned()),
        page: NonZeroUsize::new(1),
        ..SourceOptions::default()
    };
    Releases {
        origin: Origin::new(forge, &options, "o/r"),
        ..releases(forge, signals, (rule, 0))
    }
}

#[test]
fn a_full_page_of_releases_with_no_link_is_read_back_by_its_number() {
    let first = "https://forge.example/api/repos/o/r/releases?per_page=1";
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([created("v3", NEWEST)]), None),
        answer(200, &json!([created("v2", READ)]), None),
        repository(Forge::GitHub),
    ]);
    let cursor = Cursor {
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let source = one_a_page(Forge::GitHub, &[Signal::Release], PrereleaseRule::Either);
    let found = polled(&source, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(
        asked(&http),
        [
            first.to_owned(),
            format!("{first}&page=2"),
            "https://forge.example/api/repos/o/r".to_owned()
        ]
    );
    assert_eq!(found.reached["release"].to_string(), NEWEST);
    assert!(!found.cut);
}

#[test]
fn a_full_page_of_tags_with_no_link_is_read_back_by_its_number() {
    let first = "https://forge.example/api/projects/o%2Fr/repository/tags?order_by=updated&sort=desc&per_page=1";
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([tag("v3")]), None),
        repository(Forge::GitLab),
        answer(200, &json!([tag("v1")]), None),
    ]);
    let cursor = Cursor {
        signals: BTreeMap::from([(
            Signal::Tag,
            Validators {
                etag: Some("t1".to_owned()),
                last_modified: None,
            },
        )]),
        ..seen(&["forge.example/7/v1"])
    };
    let source = one_a_page(Forge::GitLab, &[Signal::Tag], PrereleaseRule::Tag);
    let found = polled(&source, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(
        asked(&http),
        [
            first.to_owned(),
            "https://forge.example/api/projects/o%2Fr".to_owned(),
            format!("{first}&page=2")
        ]
    );
    assert_eq!(
        identities(&found),
        [("forge.example/7/v3", Some(Signal::Tag))]
    );
    assert!(!found.cut);
}

#[test]
fn releases_answered_as_unchanged_keep_how_far_the_poll_before_reached() {
    let source = releases(
        Forge::GitLab,
        &[Signal::Release, Signal::Tag],
        (PrereleaseRule::Tag, 0),
    );
    let http = ScriptedHttp::new(vec![
        unchanged(),
        answer(200, &json!([tag("v3")]), None),
        repository(Forge::GitLab),
    ]);
    let cursor = Cursor {
        etag: Some("r1".to_owned()),
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let found = polled(&source, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(found.reached["release"].to_string(), SINCE);
    assert_eq!(found.etag.as_deref(), Some("r1"));
}

#[test]
fn tags_read_back_to_their_most_pages_cut_the_poll() {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://forge.example/api".to_owned()),
        pages: NonZeroUsize::new(1),
        ..SourceOptions::default()
    };
    let source = Releases {
        origin: Origin::new(Forge::GitLab, &options, "o/r"),
        ..releases(Forge::GitLab, &[Signal::Tag], (PrereleaseRule::Tag, 0))
    };
    let http = ScriptedHttp::new(vec![
        linked(&json!([tag("v3")]), &format!("{TAGS}&page=2")),
        repository(Forge::GitLab),
    ]);
    let cursor = Cursor {
        signals: BTreeMap::from([(
            Signal::Tag,
            Validators {
                etag: Some("t1".to_owned()),
                last_modified: None,
            },
        )]),
        ..seen(&["forge.example/7/v1"])
    };
    let found = polled(&source, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(http.asked().len(), 2);
    assert!(found.cut);
}

#[test]
fn a_release_of_an_older_commit_published_after_the_mark_is_read_back_and_announced() {
    let older = |tag: &str, published: &str| {
        let mut listed = release(tag, published);
        listed["created_at"] = json!("2026-10-01T00:00:00Z");
        listed
    };
    let second = format!("{RELEASES}&page=2");
    let third = format!("{RELEASES}&page=3");
    let http = ScriptedHttp::new(vec![
        linked(&json!([older("v4", NEWEST)]), &second),
        linked(&json!([older("v3", NEWEST)]), &third),
        answer(200, &json!([created("v2", READ)]), None),
        repository(Forge::GitHub),
    ]);
    let cursor = Cursor {
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let found = polled(&paging(4), &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(
        asked(&http),
        [
            RELEASES.to_owned(),
            second,
            third,
            "https://forge.example/api/repos/o/r".to_owned()
        ]
    );
    assert_eq!(
        identities(&found),
        [
            ("forge.example/7/v4", Some(Signal::Release)),
            ("forge.example/7/v3", Some(Signal::Release)),
            ("forge.example/7/v2", Some(Signal::Release)),
        ]
    );
    assert_eq!(found.reached["release"].to_string(), NEWEST);
    assert!(!found.cut);
}
