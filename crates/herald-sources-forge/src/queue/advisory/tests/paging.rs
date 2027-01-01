//! An advisory listing's next pages: each followed only under the forge's
//! API and within the most a listing reads.

use super::*;

#[test]
fn a_listing_stops_at_the_most_and_at_a_page_off_its_api_saying_more_were_open() {
    let (found, asked) = read(
        &queued(Forge::GitHub),
        vec![answer(
            200,
            &json!([dependabot(1, None), dependabot(2, None)]),
        )],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1)),
        ),
    );
    assert_eq!(found.open.len(), 1);
    assert!(found.more);
    assert_eq!(asked.len(), 1);
    let (exact, asked) = read(
        &queued(Forge::GitHub),
        vec![paged(
            &json!([dependabot(1, None)]),
            "https://api.github.com/repos/o/r/code-scanning/alerts?page=2",
        )],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1)),
        ),
    );
    assert!(exact.more);
    assert_eq!(asked.len(), 1);
    let (elsewhere, asked) = read(
        &queued(Forge::GitHub),
        vec![
            paged(
                &json!([dependabot(1, None)]),
                "https://elsewhere.example/repos/o/r/code-scanning/alerts?page=2",
            ),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 10)),
        ),
    );
    assert!(elsewhere.more);
    assert!(
        asked
            .iter()
            .all(|(url, _)| url.starts_with("https://api.github.com/"))
    );
    assert_eq!(elsewhere.open.len(), 1);
    let (unseen, _) = read(
        &queued(Forge::GitHub),
        vec![
            answer(404, &json!({})),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 10)),
        ),
    );
    assert_eq!(
        unseen.unread[0].reason,
        format!("GitHub's code scanning alerts: {GITHUB_UNSEEN}")
    );
}

#[test]
fn a_repository_s_listing_that_fills_its_most_with_a_page_left_stops_saying_more() {
    let alerts: Vec<Value> = (1..=150).map(|number| dependabot(number, None)).collect();
    let (found, asked) = read(
        &queued(Forge::GitHub),
        vec![
            paged(
                &json!(alerts),
                "https://api.github.com/repos/o/r/dependabot/alerts?page=2",
            ),
            answer(200, &json!([dependabot(151, None)])),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 150)),
        ),
    );
    assert_eq!((found.open.len(), found.more), (150, true));
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_listing_reads_no_more_pages_than_its_most_can_fill() {
    let (capped, asked) = read(
        &queued(Forge::GitHub),
        vec![
            paged(
                &json!([dependabot(1, None)]),
                "https://api.github.com/repos/o/r/code-scanning/alerts?page=2",
            ),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 100)),
        ),
    );
    assert!(capped.more);
    assert_eq!(asked.len(), 3);
    let (gitlab, asked) = read(
        &queued(Forge::GitLab),
        vec![answer(
            200,
            &vulnerabilities("project", &[vulnerability(1, "DETECTED", None)], Some("c1")),
        )],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 100)),
        ),
    );
    assert!(gitlab.more);
    assert_eq!(asked.len(), 1);
    let (exact, _) = read(
        &queued(Forge::GitLab),
        vec![answer(
            200,
            &vulnerabilities("project", &[vulnerability(1, "DETECTED", None)], None),
        )],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1)),
        ),
    );
    assert_eq!(exact.open.len(), 1);
    assert!(!exact.more);
}

#[test]
fn a_next_page_on_a_host_that_only_begins_like_the_api_is_never_asked() {
    let (found, asked) = read(
        &queued(Forge::GitHub),
        vec![
            paged(
                &json!([dependabot(1, None)]),
                "https://api.github.com.evil.example/repos/o/r/code-scanning/alerts?page=2",
            ),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1000)),
        ),
    );
    assert!(found.more);
    assert_eq!(asked.len(), 3);
    assert!(
        asked.iter().all(|(url, _)| !url.contains("evil.example")),
        "{asked:?}"
    );
}

#[test]
fn a_next_page_at_the_forge_but_outside_its_api_is_not_asked() {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://forge.example/api/v3".to_owned()),
        ..SourceOptions::default()
    };
    let enterprise = Queued {
        origin: Origin::new(Forge::GitHub, &options, "o/r"),
        ..queued(Forge::GitHub)
    };
    let (outside, asked) = read(
        &enterprise,
        vec![
            paged(&json!([dependabot(1, None)]), "/web/o/r/alerts?page=2"),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 300)),
        ),
    );
    assert!(outside.more);
    assert_eq!(outside.open.len(), 1);
    assert!(
        asked
            .iter()
            .all(|(url, _)| url.starts_with("https://forge.example/api/v3/")),
        "{asked:?}"
    );
}

#[test]
fn a_full_page_that_names_no_link_ends_the_listing() {
    let alerts: Vec<Value> = (1..=100).map(|number| dependabot(number, None)).collect();
    let (found, asked) = read(
        &queued(Forge::GitHub),
        vec![
            answer(200, &json!([])),
            answer(200, &json!(alerts)),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1000)),
        ),
    );
    assert_eq!((found.open.len(), found.more), (100, false));
    assert_eq!(asked.len(), 3);
}

#[test]
fn a_later_page_the_forge_refuses_names_the_listing_unread() {
    let (found, asked) = read(
        &queued(Forge::GitHub),
        vec![
            paged(
                &json!([dependabot(1, None)]),
                "https://api.github.com/repos/o/r/code-scanning/alerts?page=2",
            ),
            answer(404, &json!({})),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
        (
            Asked::default(),
            &[],
            advising(AdvisoriesFrom::Owner, (20, 1000)),
        ),
    );
    assert_eq!(found.open, []);
    assert_eq!(
        found.unread[0].reason,
        format!("GitHub's code scanning alerts: {GITHUB_UNSEEN}")
    );
    assert_eq!(asked.len(), 4);
}
