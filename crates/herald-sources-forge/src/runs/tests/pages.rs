use std::num::NonZeroUsize;

use lunarlight_http::Headers;

use super::*;

const SINCE: &str = "2026-11-17T08:00:00Z";

const READ: &str = "2026-11-17T07:59:59Z";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn run_at(id: u64, updated: &str) -> Value {
    let mut run = workflow_run(id, "completed", Some("success"), 1);
    run["updated_at"] = json!(updated);
    run
}

fn linked(status: u16, body: &Value, next: &str) -> Response {
    Response {
        most: usize::MAX,
        headers: Headers::received(vec![("Link".to_owned(), format!("<{next}>; rel=\"next\""))]),
        ..answer(status, body, None)
    }
}

fn marked() -> Cursor {
    Cursor {
        reached: BTreeMap::from([("run".to_owned(), at(SINCE))]),
        ..Cursor::default()
    }
}

fn polled_in(
    (forge, pages): (Forge, Option<usize>),
    http: &ScriptedHttp,
    cursor: Option<&Cursor>,
) -> Result<Found, Unpolled> {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        page: NonZeroUsize::new(2),
        pages: pages.and_then(NonZeroUsize::new),
        ..SourceOptions::default()
    };
    let origin = Origin::new(forge, &options, "o/r");
    let choice = RunChoice::default();
    let asking = Asking {
        origin: &origin,
        token: None,
        choice: &choice,
    };
    let http = http as &dyn DynHttp;
    let asked = pollster::block_on(asking.asked(&http, cursor))?;
    asking.read(&asked, &repository())
}

fn identities(found: &Found) -> Vec<&str> {
    found
        .events
        .iter()
        .map(|event| event.identity().as_str())
        .collect()
}

fn urls(http: &ScriptedHttp) -> Vec<String> {
    http.asked().into_iter().map(|(url, _)| url).collect()
}

const FIRST: &str = "https://api.github.com/repos/o/r/actions/runs?per_page=2&status=completed";

const SECOND: &str =
    "https://api.github.com/repos/o/r/actions/runs?per_page=2&status=completed&page=2";

#[test]
fn a_poll_reads_github_s_runs_back_by_their_link_until_a_page_holds_a_run_it_had_read() {
    let http = ScriptedHttp::new(vec![
        linked(
            200,
            &json!({"workflow_runs": [run_at(9, "2026-11-17T10:00:00Z"), run_at(8, "2026-11-17T09:30:00Z")]}),
            SECOND,
        ),
        answer(
            200,
            &json!({"workflow_runs": [run_at(7, "2026-11-17T09:00:00Z"), run_at(6, READ)]}),
            None,
        ),
    ]);
    let found = polled_in((Forge::GitHub, None), &http, Some(&marked())).unwrap();
    assert_eq!(urls(&http), [FIRST, SECOND]);
    assert_eq!(
        identities(&found),
        [
            "github.com/7/run/9/1",
            "github.com/7/run/8/1",
            "github.com/7/run/7/1",
            "github.com/7/run/6/1"
        ]
    );
    assert_eq!(found.reached["run"], at("2026-11-17T10:00:00Z"));
    assert!(!found.cut);
}

#[test]
fn a_run_at_the_newest_the_poll_before_read_reads_on_and_is_announced_once() {
    let http = ScriptedHttp::new(vec![
        linked(
            200,
            &json!({"workflow_runs": [run_at(9, "2026-11-17T09:00:00Z"), run_at(8, SINCE)]}),
            SECOND,
        ),
        answer(
            200,
            &json!({"workflow_runs": [run_at(7, SINCE), run_at(6, READ)]}),
            None,
        ),
    ]);
    let found = polled_in((Forge::GitHub, None), &http, Some(&marked())).unwrap();
    assert_eq!(urls(&http), [FIRST, SECOND]);
    let read = |ids: &[&str]| Cursor {
        seen: ids.iter().map(|id| Identity::new(*id)).collect(),
        ..marked()
    };
    let announced = |cursor: &Cursor| -> Vec<String> {
        herald_core::fresh(
            Some(cursor),
            found.events.clone(),
            (0, &std::collections::BTreeSet::new()),
        )
        .iter()
        .map(|event| event.identity().as_str().to_owned())
        .collect()
    };
    assert_eq!(
        announced(&read(&["github.com/7/run/8/1", "github.com/7/run/6/1"])),
        ["github.com/7/run/9/1", "github.com/7/run/7/1"]
    );
    assert_eq!(
        announced(&read(&[
            "github.com/7/run/9/1",
            "github.com/7/run/8/1",
            "github.com/7/run/7/1",
            "github.com/7/run/6/1"
        ])),
        Vec::<String>::new()
    );
}

#[test]
fn a_poll_reads_gitlab_s_pipelines_back_by_page_number_where_no_link_is_named() {
    let pipeline = |id: u64, updated: &str| {
        json!({
            "id": id, "status": "failed", "web_url": format!("https://gitlab.com/o/r/-/pipelines/{id}"),
            "updated_at": updated
        })
    };
    let http = ScriptedHttp::new(vec![
        answer(
            200,
            &json!([
                pipeline(32, "2026-11-17T10:00:00Z"),
                pipeline(31, "2026-11-17T09:00:00Z")
            ]),
            None,
        ),
        answer(200, &json!([pipeline(30, SINCE)]), None),
    ]);
    let found = polled_in((Forge::GitLab, None), &http, Some(&marked())).unwrap();
    let asked = urls(&http);
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1], format!("{}&page=2", asked[0]));
    assert_eq!(
        identities(&found),
        [
            "github.com/7/run/32/failure",
            "github.com/7/run/31/failure",
            "github.com/7/run/30/failure"
        ]
    );
    assert_eq!(found.reached["run"], at("2026-11-17T10:00:00Z"));
    assert!(!found.cut);
}

#[test]
fn a_poll_stops_reading_runs_back_at_its_most_pages_and_is_cut() {
    let http = ScriptedHttp::new(vec![linked(
        200,
        &json!({"workflow_runs": [run_at(9, "2026-11-17T10:00:00Z"), run_at(8, "2026-11-17T09:30:00Z")]}),
        SECOND,
    )]);
    let found = polled_in((Forge::GitHub, Some(1)), &http, Some(&marked())).unwrap();
    assert_eq!(urls(&http), [FIRST]);
    assert_eq!(identities(&found).len(), 2);
    assert_eq!(found.reached["run"], at("2026-11-17T10:00:00Z"));
    assert!(found.cut);
}

#[test]
fn a_poll_of_runs_without_a_marker_reads_the_first_page_alone_and_marks_it() {
    let http = ScriptedHttp::new(vec![linked(
        200,
        &json!({"workflow_runs": [run_at(9, "2026-11-17T10:00:00Z"), run_at(8, "2026-11-17T09:30:00Z")]}),
        SECOND,
    )]);
    let found = polled_in((Forge::GitHub, None), &http, None).unwrap();
    assert_eq!(urls(&http), [FIRST]);
    assert_eq!(found.reached["run"], at("2026-11-17T10:00:00Z"));
    assert!(!found.cut);
    let quiet = ScriptedHttp::new(vec![answer(304, &Value::Null, None)]);
    let found = polled_in((Forge::GitHub, None), &quiet, Some(&marked())).unwrap();
    assert_eq!(found.reached["run"], at(SINCE));
    assert_eq!(found.events, []);
}

#[test]
fn runs_merged_into_a_poll_carry_their_cut_and_keep_how_far_each_listing_reached() {
    let cut = Found {
        cut: true,
        ..Found::default()
    };
    assert!(merged(Polled::default(), cut).cut);
    let cursor = Cursor {
        reached: BTreeMap::from([("release".to_owned(), at(SINCE))]),
        ..Cursor::default()
    };
    let kept = merged_into(None, (true, Found::default()), Some(&cursor)).unwrap();
    assert_eq!(kept.reached, cursor.reached);
}
