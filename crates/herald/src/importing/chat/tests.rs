use super::*;
use crate::importing::mapped::Chat;

fn place() -> Place {
    Place {
        chat: Chat::Slack,
        bot: Some("C1".to_owned()),
        secret: None,
        key: "bot".to_owned(),
    }
}

fn pasted(lines: &[&str]) -> Result<Imported, String> {
    let lines = lines
        .iter()
        .map(|line| (*line).to_owned())
        .collect::<Vec<_>>();
    imported(&lines, &place(), Some("https://ghe.example/api/v3"))
}

fn told(imported: &Imported) -> Vec<String> {
    imported.told.iter().map(ToString::to_string).collect()
}

#[test]
fn pasted_commands_leave_each_subscription_with_its_defaults_features_label_and_workflow_filters() {
    let imported = pasted(&[
        "/github subscribe o/r",
        "  /github subscribe o/r reviews workflows:{name:\"CI\",\"Deploy\" event:\"push\" branch:\"main\" actor:\"bot\"} +label:\"good first issue\"",
        "",
        "/github unsubscribe o/r commits",
        "/github subscribe acme",
        "/github subscribe https://github.com/o/x/ releases",
        "/github unsubscribe o/x",
        "/github unsubscribe o/none",
    ])
    .unwrap();
    assert_eq!(
        told(&imported),
        [
            "/github subscribe o/r: issues: mapped",
            "/github subscribe o/r: pulls: mapped",
            "/github subscribe o/r: releases: mapped",
            "/github subscribe o/r: deployments: no equivalent: herald announces no deployments",
            "/github subscribe o/r: reviews: no equivalent: herald announces no reviews",
            "/github subscribe o/r: workflows: mapped partly: a run's actor has no equivalent, so runs by others than bot are announced too",
            "/github subscribe o/r: +label:\"good first issue\": mapped",
            "/github subscribe acme: issues: mapped",
            "/github subscribe acme: pulls: mapped",
            "/github subscribe acme: commits: no equivalent: herald announces no commits",
            "/github subscribe acme: releases: mapped",
            "/github subscribe acme: deployments: no equivalent: herald announces no deployments",
        ]
    );
    let [repository, owner] = imported.feeds.as_slice() else {
        panic!("two feeds: {:?}", imported.feeds);
    };
    assert_eq!(repository.target.repository.as_deref(), Some("o/r"));
    assert_eq!(
        repository.target.api.as_deref(),
        Some("https://ghe.example/api/v3")
    );
    assert_eq!(
        repository.wants.signals,
        [
            Signal::Release,
            Signal::Run,
            Signal::PullRequest,
            Signal::Issue
        ]
        .into_iter()
        .collect()
    );
    assert_eq!(repository.wants.labels, ["good first issue"]);
    assert_eq!(repository.wants.runs.workflows, ["CI", "Deploy"]);
    assert_eq!(repository.wants.runs.triggers, ["push"]);
    assert_eq!(repository.wants.runs.branches, ["main"]);
    assert_eq!(owner.target.owner.as_deref(), Some("acme"));
    assert_eq!(owner.target.repository, None);
    assert_eq!(owner.place, place());
}

#[test]
fn branches_and_discussions_have_no_equivalent_and_workflows_filtered_by_no_actor_map_whole() {
    let imported = pasted(&[
        "/github subscribe o/r branches discussions workflows:{name:\"CI\" event:\"push\" branch:\"main\"}",
        "/github unsubscribe o/r issues pulls commits releases deployments",
    ])
    .unwrap();
    assert_eq!(
        told(&imported),
        [
            "/github subscribe o/r: branches: no equivalent: herald announces no branches",
            "/github subscribe o/r: discussions: no equivalent: herald announces no discussions",
            "/github subscribe o/r: workflows: mapped",
        ]
    );
    let runs = &imported.feeds[0].wants.runs;
    assert_eq!(
        (&runs.workflows, &runs.triggers, &runs.branches),
        (
            &vec!["CI".to_owned()],
            &vec!["push".to_owned()],
            &vec!["main".to_owned()]
        )
    );
}

#[test]
fn braces_and_spaces_inside_quotes_stay_in_their_word() {
    let imported = pasted(&[
        "/github subscribe o/r +label:\"a{b\" workflows:{name:\"c} d\" branch:\"main\"}",
        "/github unsubscribe o/r commits releases deployments",
    ])
    .unwrap();
    assert_eq!(imported.feeds[0].wants.labels, ["a{b"]);
    assert_eq!(imported.feeds[0].wants.runs.workflows, ["c} d"]);
    assert_eq!(imported.feeds[0].wants.runs.branches, ["main"]);
}

#[test]
fn a_label_narrows_pull_requests_alone_where_issues_are_unsubscribed() {
    let imported = pasted(&[
        "/github subscribe o/r pulls +label:\"bug\"",
        "/github unsubscribe o/r issues commits releases deployments",
    ])
    .unwrap();
    assert_eq!(
        told(&imported).last().unwrap(),
        "/github subscribe o/r: +label:\"bug\": mapped"
    );
    assert_eq!(imported.feeds[0].wants.labels, ["bug"]);
}

#[test]
fn a_label_is_dropped_by_its_unsubscribe_and_workflows_unfiltered_take_runs_of_pull_requests() {
    let imported = pasted(&[
        "/github subscribe o/r workflows +label:\"bug\"",
        "/github subscribe o/r comments",
        "/github unsubscribe o/r issues pulls commits releases deployments +label:\"bug\"",
    ])
    .unwrap();
    assert_eq!(
        told(&imported),
        [
            "/github subscribe o/r: comments: no equivalent: herald announces no comments",
            format!("/github subscribe o/r: workflows: mapped partly: {WORKFLOW_DEFAULT}").as_str(),
        ]
    );
    assert_eq!(imported.feeds[0].wants.runs.triggers, ["pull_request"]);
    assert_eq!(imported.feeds[0].wants.labels, Vec::<String>::new());
    let commits = pasted(&[
        "/github subscribe o/r +label:\"bug\"",
        "/github unsubscribe o/r issues pulls releases workflows",
    ])
    .unwrap();
    assert_eq!(commits.feeds, Vec::new());
    assert_eq!(
        told(&commits).last().unwrap(),
        "/github subscribe o/r: +label:\"bug\": no equivalent: it narrows comments and reviews alone here, which herald does not announce"
    );
}

#[test]
fn a_command_that_cannot_be_read_refuses_the_whole_paste() {
    assert_eq!(
        pasted(&["/github subscribe o/r", "/gitlab subscribe o/r"]).unwrap_err(),
        "\"/gitlab subscribe o/r\" is not read: it is not /github subscribe or unsubscribe with a repository; nothing was written"
    );
    for (line, why) in [
        (
            "/github list",
            "it is not /github subscribe or unsubscribe with a repository",
        ),
        (
            "/github subscribes o/r",
            "it is neither subscribe nor unsubscribe",
        ),
        ("/github subscribe o/r/x/y", "it names no owner/repo"),
        (
            "/github subscribe o/r stars",
            "\"stars\" is no feature of the app",
        ),
        (
            "/github subscribe o/r +label:bug",
            "its label is not quoted",
        ),
        (
            "/github subscribe o/r workflows:{who:\"me\"}",
            "\"who\" is not a workflow filter",
        ),
        (
            "/github subscribe o/r workflows:{name}",
            "\"name\" is not a workflow filter",
        ),
        (
            "/github subscribe o/r workflows:main",
            "\"workflows:main\" is not workflows:{…}",
        ),
        (
            "subscribe o/r",
            "it is not /github subscribe or unsubscribe with a repository",
        ),
    ] {
        let refused = pasted(&["/github subscribe o/r", line]).unwrap_err();
        assert_eq!(
            refused,
            format!("\"{line}\" is not read: {why}; nothing was written")
        );
    }
}

#[test]
fn a_listing_is_read_as_far_as_it_can_be_and_each_line_it_cannot_is_told() {
    let imported = pasted(&[
        "Subscribed to the following repositories:",
        "o/r: issues, pulls, workflows",
        "  releases label:\"bug\"",
        "  deployments",
        "https://github.com/o/x (commits)",
        "a line of nothing",
    ])
    .unwrap();
    assert_eq!(
        told(&imported),
        [
            "the channel: \"Subscribed to the following repositories:\": not read",
            "the channel: \"a line of nothing\": not read",
            "/github subscribe o/r: issues: mapped",
            "/github subscribe o/r: pulls: mapped",
            "/github subscribe o/r: releases: mapped",
            "/github subscribe o/r: deployments: no equivalent: herald announces no deployments",
            format!("/github subscribe o/r: workflows: mapped partly: {WORKFLOW_DEFAULT}").as_str(),
            "/github subscribe o/r: +label:\"bug\": mapped",
            "/github subscribe o/x: commits: no equivalent: herald announces no commits",
        ]
    );
    assert_eq!(imported.feeds.len(), 1);
    let unread = pasted(&["nothing here"]).unwrap();
    assert_eq!(unread.feeds, Vec::new());
    assert_eq!(
        pasted(&["", "  "]).unwrap_err(),
        "nothing pasted names a subscription; paste the /github subscribe commands, or the output of /github subscribe list features"
    );
}

#[test]
fn words_keep_quotes_and_braces_whole_and_targets_take_paths_and_urls() {
    assert_eq!(
        words("a \"b c\" {d \"e f\"} g"),
        ["a", "\"b c\"", "{d \"e f\"}", "g"]
    );
    assert_eq!(target_of("o/r").as_deref(), Some("o/r"));
    assert_eq!(target_of("acme").as_deref(), Some("acme"));
    assert_eq!(target_of("https://ghe.example/o/r").as_deref(), Some("o/r"));
    assert_eq!(target_of("https://ghe.example"), None);
    assert_eq!(target_of("o/r$"), None);
    assert_eq!(target_of("o//r"), None);
}
