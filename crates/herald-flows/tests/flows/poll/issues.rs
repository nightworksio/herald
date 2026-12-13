use super::*;

/// The source `gate` announcing its repository's issues alone, through a
/// route posting each with its title.
const ISSUED: &str = r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
signals = ["issue"]
[[routes]]
id = "issues"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "t"
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;

const ISSUES: &str = "/repos/nightworksio/php-mutation-gate/issues?state=all&sort=updated&direction=desc&per_page=30";

fn issued() -> Config {
    herald_config::load(
        "herald.toml",
        ISSUED,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// The repository's one issue, number 4, listed in `state`, last changed
/// at `updated` and closed at `closed`.
fn listing(state: &str, updated: &str, closed: &str) -> String {
    serde_json::json!([{
        "number": 4, "title": "Crash on start", "state": state,
        "html_url": "https://github.com/nightworksio/php-mutation-gate/issues/4",
        "user": { "login": "ann", "type": "User" },
        "created_at": "2026-11-18T08:00:00Z", "updated_at": updated, "closed_at": closed,
    }])
    .to_string()
}

/// What a poll of `config` announced, by identity, its issue listing
/// asked for the issues changed since `since` where it is given and
/// answered with `body`, and the first `posts` posts it sends answered.
fn announced_of(
    config: &Config,
    store: &Failing,
    (body, since): (&str, Option<&str>),
    posts: usize,
) -> Vec<String> {
    let listed = since.map_or_else(
        || ISSUES.to_owned(),
        |since| format!("{ISSUES}&since={since}"),
    );
    let mut answers = vec![(listed.as_str(), 200, body), REPOSITORY];
    answers.extend(std::iter::repeat_n(POSTED, posts));
    let Sweep::Polled { announced, .. } = swept(config, store, &Script::answering(&answers)) else {
        panic!("the source was not polled");
    };
    announced
        .iter()
        .map(|fresh| fresh.event.identity().as_str().to_owned())
        .collect()
}

#[test]
fn a_poll_announces_an_issue_reopened_after_it_listed_it_closed_and_each_reopening_again() {
    let store = healthy();
    let config = issued();
    let closed = listing("closed", "2026-11-18T11:00:00Z", "2026-11-18T11:00:00Z");
    assert_eq!(
        announced_of(&config, &store, (&closed, None), 0),
        Vec::<String>::new()
    );
    assert_eq!(
        cursor(&store).unwrap().ids["issue"],
        ["4:closed"],
        "the first poll keeps the state it listed the issue in"
    );
    let reopened = listing("open", "2026-11-18T12:00:00Z", "2026-11-18T11:00:00Z");
    assert_eq!(
        announced_of(
            &config,
            &store,
            (&reopened, Some("2026-11-18T11:00:00Z")),
            1
        ),
        ["github.com/1/issue/4/reopened/1795003200"]
    );
    let commented = listing("open", "2026-11-18T13:00:00Z", "2026-11-18T11:00:00Z");
    assert_eq!(
        announced_of(
            &config,
            &store,
            (&commented, Some("2026-11-18T12:00:00Z")),
            0
        ),
        Vec::<String>::new()
    );
    let again = listing("closed", "2026-11-18T14:00:00Z", "2026-11-18T14:00:00Z");
    assert_eq!(
        announced_of(&config, &store, (&again, Some("2026-11-18T13:00:00Z")), 1),
        ["github.com/1/issue/4/closed/1795010400"]
    );
    let twice = listing("open", "2026-11-18T15:00:00Z", "2026-11-18T14:00:00Z");
    assert_eq!(
        announced_of(&config, &store, (&twice, Some("2026-11-18T14:00:00Z")), 1),
        ["github.com/1/issue/4/reopened/1795014000"]
    );
    assert_eq!(cursor(&store).unwrap().ids["issue"], ["4:open"]);
}
