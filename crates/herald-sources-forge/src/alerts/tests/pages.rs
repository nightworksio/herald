use std::num::NonZeroUsize;

use lunarlight_http::Headers;

use super::*;

const SINCE: &str = "2026-11-18T09:00:00Z";

const READ: &str = "2026-11-18T08:59:59Z";

const NEWEST: &str = "2026-11-18T10:00:00Z";

fn marked(name: &str) -> Cursor {
    Cursor {
        reached: BTreeMap::from([(name.to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    }
}

fn identities(found: &Found) -> Vec<&str> {
    found
        .events
        .iter()
        .map(|event| event.identity().as_str())
        .collect()
}

fn updated(number: u64, at: &str) -> Value {
    let mut alert = listed_alert(number, "open");
    alert["updated_at"] = json!(at);
    alert
}

fn detected(number: u64, at: &str) -> Value {
    let mut node = gitlab_alerts::node("DETECTED", number);
    node["detectedAt"] = json!(at);
    node
}

fn vulnerabilities(nodes: &[Value], after: Option<&str>) -> Value {
    json!({ "data": { "project": { "vulnerabilities": {
        "nodes": nodes,
        "pageInfo": { "hasNextPage": after.is_some(), "endCursor": after },
    } } } })
}

fn on_gitlab(pages: Option<usize>) -> (Origin, AlertChoice) {
    let options = SourceOptions {
        repository: Some("group/web".to_owned()),
        pages: pages.and_then(NonZeroUsize::new),
        ..SourceOptions::default()
    };
    (
        Origin::new(Forge::GitLab, &options, "group/web"),
        options.alert_choice(Forge::GitLab),
    )
}

#[test]
fn a_poll_reads_github_s_alerts_back_by_their_link_until_a_page_holds_one_it_had_read() {
    let (origin, _) = asking(Forge::GitHub, "o/r");
    let choice = SourceOptions {
        alerts: Some(crate::Alerts {
            tools: Some(vec![Tool::DependencyScanning]),
            ..crate::Alerts::default()
        }),
        ..SourceOptions::default()
    }
    .alert_choice(Forge::GitHub);
    let first = "https://api.github.com/repos/o/r/dependabot/alerts?sort=updated&direction=desc&per_page=30";
    let second = format!("{first}&page=2");
    let http = ScriptedHttp::new(vec![
        Response {
            most: usize::MAX,
            headers: Headers::received(vec![(
                "Link".to_owned(),
                format!("<{second}>; rel=\"next\""),
            )]),
            ..answer(200, &json!([updated(2, NEWEST)]), None)
        },
        answer(200, &json!([updated(1, SINCE)]), None),
    ]);
    let cursor = marked("alert/dependabot");
    let (_, found) = polled((&origin, &choice), &http, Some(&cursor)).unwrap();
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(asked, [first.to_owned(), second]);
    assert_eq!(
        identities(&found),
        [
            "github.com/7/alert/dependency-scanning/2/created",
            "github.com/7/alert/dependency-scanning/1/created"
        ]
    );
    assert_eq!(found.reached["alert/dependabot"].to_string(), NEWEST);
    assert!(!found.cut);
}

#[test]
fn a_poll_reads_gitlab_s_vulnerabilities_back_after_each_page_s_end_until_one_it_had_read() {
    let (origin, choice) = on_gitlab(None);
    let http = ScriptedHttp::new(vec![
        answer(
            200,
            &vulnerabilities(&[detected(4, NEWEST)], Some("c1")),
            None,
        ),
        answer(
            200,
            &vulnerabilities(&[detected(5, READ)], Some("c2")),
            None,
        ),
    ]);
    let cursor = marked("alert/vulnerabilities");
    let (_, found) = polled((&origin, &choice), &http, Some(&cursor)).unwrap();
    let bodies = http.bodies();
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["variables"]["after"], Value::Null);
    assert_eq!(bodies[1]["variables"]["after"], json!("c1"));
    assert_eq!(
        identities(&found),
        [
            "github.com/7/alert/dependency-scanning/4/created",
            "github.com/7/alert/dependency-scanning/5/created"
        ]
    );
    assert_eq!(found.reached["alert/vulnerabilities"].to_string(), NEWEST);
    assert!(!found.cut);
}

#[test]
fn a_poll_stops_reading_vulnerabilities_back_at_its_most_pages_and_is_cut() {
    let (origin, choice) = on_gitlab(Some(1));
    let http = ScriptedHttp::new(vec![answer(
        200,
        &vulnerabilities(&[detected(4, NEWEST)], Some("c1")),
        None,
    )]);
    let cursor = marked("alert/vulnerabilities");
    let (_, found) = polled((&origin, &choice), &http, Some(&cursor)).unwrap();
    assert_eq!(http.asked().len(), 1);
    assert_eq!(found.events.len(), 1);
    assert!(found.cut);
    let ended = ScriptedHttp::new(vec![answer(
        200,
        &vulnerabilities(&[detected(4, NEWEST)], None),
        None,
    )]);
    let (_, found) = polled((&origin, &choice), &ended, Some(&cursor)).unwrap();
    assert_eq!(ended.asked().len(), 1);
    assert!(!found.cut);
}

#[test]
fn a_full_page_of_github_s_alerts_with_no_link_is_read_back_by_its_number() {
    let (origin, _) = asking(Forge::GitHub, "o/r");
    let choice = SourceOptions {
        alerts: Some(crate::Alerts {
            tools: Some(vec![Tool::DependencyScanning]),
            ..crate::Alerts::default()
        }),
        ..SourceOptions::default()
    }
    .alert_choice(Forge::GitHub);
    let first = "https://api.github.com/repos/o/r/dependabot/alerts?sort=updated&direction=desc&per_page=30";
    let full: Vec<Value> = (2..32).map(|number| updated(number, NEWEST)).collect();
    let http = ScriptedHttp::new(vec![
        answer(200, &json!(full), None),
        answer(200, &json!([updated(1, SINCE)]), None),
    ]);
    let cursor = marked("alert/dependabot");
    let (_, found) = polled((&origin, &choice), &http, Some(&cursor)).unwrap();
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(asked, [first.to_owned(), format!("{first}&page=2")]);
    assert!(!found.cut);
}

#[test]
fn a_vulnerabilities_page_past_the_parse_limit_names_no_page_after_it() {
    let page = vulnerabilities(&[], Some("c1")).to_string();
    assert_eq!(
        super::super::gitlab::after(page.len(), page.as_bytes()),
        Some("c1".to_owned())
    );
    assert_eq!(
        super::super::gitlab::after(page.len() - 1, page.as_bytes()),
        None
    );
}
