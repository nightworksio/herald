use serde_json::{Value, json};

use super::*;
use crate::importing::tests::{CANARY, Fake, ended, reached};

const GITHUB: &str = "https://api.github.com";
const GITLAB: &str = "https://gitlab.com/api/v4";
const FORGEJO: &str = "https://codeberg.org/api/v1";

/// What reading the hooks of `scope` on `forge` at `api` did, holding URLs
/// where `holding`.
fn read_at(
    fake: &Fake,
    (forge, api): (Forge, &str),
    scope: Scope<'_>,
    holding: bool,
) -> Result<(Imported, Vec<Held>), String> {
    let token = Secret::new("READ", "read-value");
    let reading = Reading {
        forge,
        api,
        written_api: None,
        scope,
        token: &token,
        holding,
    };
    let scrubber = herald_config::Log::default().scrubber();
    reached(fake, |connect| ended(read(connect, &reading, &scrubber)))
}

/// Each item told, a line each.
fn told(imported: &Imported) -> Vec<String> {
    imported.told.iter().map(ToString::to_string).collect()
}

/// The forge answering the first page at `listing` with `hooks`.
fn listing(listing: &str, hooks: Value) -> Fake {
    Fake::answering(&[(&format!("GET {listing}"), 200, hooks)])
}

#[test]
fn what_herald_posts_to_is_read_from_each_chat_host() {
    for (url, expected) in [
        (format!("{CANARY}/github"), CANARY.to_owned()),
        (format!("{CANARY}/slack?wait=true"), CANARY.to_owned()),
        (
            "https://canary.discord.com/api/webhooks/2/x#a".to_owned(),
            "https://canary.discord.com/api/webhooks/2/x".to_owned(),
        ),
        (
            "https://hooks.slack.com/services/T/B/x".to_owned(),
            "https://hooks.slack.com/services/T/B/x".to_owned(),
        ),
        (
            "https://hooks.slack-gov.com/services/T/B/x".to_owned(),
            "https://hooks.slack-gov.com/services/T/B/x".to_owned(),
        ),
        (
            "https://prod.westeurope.logic.azure.com/workflows/1?sig=s".to_owned(),
            "https://prod.westeurope.logic.azure.com/workflows/1?sig=s".to_owned(),
        ),
        (
            "https://default.environment.api.powerplatform.com/x?sig=s".to_owned(),
            "https://default.environment.api.powerplatform.com/x?sig=s".to_owned(),
        ),
    ] {
        assert_eq!(posted(&url), Ok(expected), "{url}");
    }
    assert_eq!(
        posted("https://o.webhook.office.com/webhookb2/x"),
        Err("it is an Office 365 connector's URL, and herald posts through a Workflows webhook; make one for the channel and store its URL".to_owned())
    );
    assert_eq!(
        posted("https://discord.com/channels/1"),
        Err("discord.com is no chat herald posts to".to_owned())
    );
    assert_eq!(
        posted("not a url"),
        Err("no host is no chat herald posts to".to_owned())
    );
}

#[test]
fn github_hooks_are_read_page_by_page_and_each_event_told() {
    let first: Vec<Value> = (1..=50)
        .map(|id| json!({"id": id, "active": true, "events": ["fork"], "config": {"url": CANARY}}))
        .collect();
    let fake = Fake::answering(&[
        (
            &format!("GET {GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
            200,
            Value::Array(first),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/hooks?per_page=50&page=2"),
            200,
            json!([{"id": 51, "active": true, "events": ["*", "check_run", "workflow_run", "deployment", "pull_request_review", "discussion", "gollum", "star", "team", "workflow_job", "delete", "code_scanning_alert", "milestone", "package", "issues", "pull_request", "create", "commit_comment"], "config": {"url": CANARY}}]),
        ),
    ]);
    let (imported, held) = read_at(
        &fake,
        (Forge::GitHub, GITHUB),
        Scope::Repository("o/r"),
        false,
    )
    .unwrap();
    assert!(held.is_empty());
    let told = told(&imported);
    assert_eq!(told.len(), 68);
    assert_eq!(
        told[0],
        "hook 1 of o/r: fork: no equivalent: herald announces no forks"
    );
    assert_eq!(
        told[50..],
        [
            format!("hook 51 of o/r: *: mapped partly: {EVERY}"),
            "hook 51 of o/r: check_run: mapped".to_owned(),
            "hook 51 of o/r: workflow_run: mapped".to_owned(),
            "hook 51 of o/r: deployment: no equivalent: herald announces no deployments".to_owned(),
            format!("hook 51 of o/r: pull_request_review: no equivalent: {REVIEWS}"),
            "hook 51 of o/r: discussion: no equivalent: herald announces no discussions".to_owned(),
            "hook 51 of o/r: gollum: no equivalent: herald announces no wiki pages".to_owned(),
            "hook 51 of o/r: star: no equivalent: herald announces no stars".to_owned(),
            format!("hook 51 of o/r: team: no equivalent: {MEMBERS}"),
            "hook 51 of o/r: workflow_job: no equivalent: herald announces a run, not its jobs"
                .to_owned(),
            "hook 51 of o/r: delete: no equivalent: herald announces no deleted branch or tag"
                .to_owned(),
            "hook 51 of o/r: code_scanning_alert: mapped".to_owned(),
            "hook 51 of o/r: milestone: mapped".to_owned(),
            "hook 51 of o/r: package: mapped".to_owned(),
            "hook 51 of o/r: issues: mapped".to_owned(),
            "hook 51 of o/r: pull_request: mapped".to_owned(),
            format!("hook 51 of o/r: create: mapped partly: {TAG_PART}"),
            format!("hook 51 of o/r: commit_comment: no equivalent: {COMMENTS}"),
        ]
    );
    let [feed] = imported.feeds.as_slice() else {
        panic!("one feed");
    };
    assert_eq!(feed.origin, "hook 51 of o/r");
    assert_eq!(feed.place.chat, Chat::Discord);
    assert_eq!(feed.wants.signals, Signal::ALL.into_iter().collect());
    assert_eq!(feed.wants.runs.from, ["actions", "checks"]);
    assert_eq!(feed.target.repository.as_deref(), Some("o/r"));
}

#[test]
fn a_run_read_from_actions_alone_names_no_source_of_runs() {
    let fake = listing(
        &format!("{GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
        json!([{"id": 1, "active": true, "events": ["workflow_run", "workflow_run"], "config": {"url": CANARY}}]),
    );
    let (imported, _) = read_at(
        &fake,
        (Forge::GitHub, GITHUB),
        Scope::Repository("o/r"),
        false,
    )
    .unwrap();
    assert_eq!(imported.feeds[0].wants.runs.from, Vec::<String>::new());
    assert_eq!(
        imported.feeds[0].wants.signals,
        [Signal::Run].into_iter().collect()
    );
}

#[test]
fn a_run_reads_from_actions_beside_checks_and_another_signal_does_not() {
    for (events, from) in [
        (["workflow_run", "check_run"], vec!["actions", "checks"]),
        (["release", "check_run"], vec!["checks"]),
    ] {
        let fake = listing(
            &format!("{GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
            json!([{"id": 1, "active": true, "events": events, "config": {"url": CANARY}}]),
        );
        let (imported, _) = read_at(
            &fake,
            (Forge::GitHub, GITHUB),
            Scope::Repository("o/r"),
            false,
        )
        .unwrap();
        assert_eq!(imported.feeds[0].wants.runs.from, from, "{events:?}");
    }
}

#[test]
fn a_hook_that_is_off_or_posts_elsewhere_is_told_and_not_written() {
    let fake = listing(
        &format!("{GITHUB}/orgs/o/hooks?per_page=50&page=1"),
        json!([
            {"id": 1, "active": false, "events": ["release"], "config": {"url": CANARY}},
            {"id": 2, "active": true, "events": ["release"], "config": {"url": "https://ci.example/hook"}},
            {"id": 3, "active": true, "events": ["release"]},
            {"id": 4, "events": ["release"], "config": {"url": "https://ci.example/hook"}},
        ]),
    );
    let (imported, _) = read_at(&fake, (Forge::GitHub, GITHUB), Scope::Owner("o"), true).unwrap();
    assert_eq!(
        told(&imported),
        [
            "hook 1 of the owner o: discord.com: no equivalent: it is not active",
            "hook 2 of the owner o: ci.example: no equivalent: it posts to no chat herald posts to",
            "hook 3 of the owner o: no host: no equivalent: it posts to no chat herald posts to",
            "hook 4 of the owner o: ci.example: no equivalent: it posts to no chat herald posts to",
        ]
    );
    assert_eq!(imported.feeds, Vec::new());
}

#[test]
fn a_repository_hook_is_held_by_its_id_and_an_organization_hook_as_unstorable() {
    let hook = json!([{"id": 7, "active": true, "events": ["release"], "config": {"url": CANARY}}]);
    let fake = listing(
        &format!("{GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
        hook.clone(),
    );
    let (_, held) = read_at(
        &fake,
        (Forge::GitHub, GITHUB),
        Scope::Repository("o/r"),
        true,
    )
    .unwrap();
    assert!(
        matches!(held.as_slice(), [Held { key, origin, holding: Holding::GithubHook(7) }] if key == "hook 7 of o/r" && origin == "hook 7 of o/r")
    );
    let fake = listing(&format!("{GITHUB}/orgs/o/hooks?per_page=50&page=1"), hook);
    let (_, held) = read_at(&fake, (Forge::GitHub, GITHUB), Scope::Owner("o"), true).unwrap();
    assert!(
        matches!(held.as_slice(), [Held { holding: Holding::Unstorable(why), .. }] if why == "an organization's hook is stored into no repository's secrets")
    );
}

#[test]
fn a_listing_that_fails_says_why_and_names_what_the_forge_documents() {
    let url = format!("{GITHUB}/repos/o/r/hooks?per_page=50&page=1");
    let refused = Fake::answering(&[(&format!("GET {url}"), 403, json!({}))]);
    assert_eq!(
        read_at(
            &refused,
            (Forge::GitHub, GITHUB),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err(),
        format!(
            "the hooks were refused with 403: {}",
            crate::importing::permits::reading(Forge::GitHub)
        )
    );
    let unreadable = Fake::answering(&[(&format!("GET {url}"), 200, json!({"not": "a list"}))]);
    assert!(
        read_at(
            &unreadable,
            (Forge::GitHub, GITHUB),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err()
        .starts_with("the hooks could not be read: ")
    );
    let silent = Fake::default();
    assert!(
        read_at(
            &silent,
            (Forge::GitHub, GITHUB),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err()
        .starts_with("the hooks could not be read: ")
    );
    assert_eq!(
        read_at(
            &silent,
            (Forge::GitHub, "https://unreachable.example"),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err(),
        "https://unreachable.example cannot be reached"
    );
    let full: Vec<Value> = (1..=50).map(|id| json!({"id": id})).collect();
    let endless = Fake::default();
    for page in 1..=20 {
        endless.answer(
            &format!("GET {FORGEJO}/repos/o/r/hooks?limit=50&page={page}"),
            200,
            &full
                .iter()
                .map(|hook| json!({"id": hook["id"], "type": "gitea"}))
                .collect::<Value>(),
        );
    }
    assert_eq!(
        read_at(
            &endless,
            (Forge::Forgejo, FORGEJO),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err(),
        "the hooks list more than 1000; import a narrower scope"
    );
    assert_eq!(endless.seen().len(), 20);
}

#[test]
fn gitlab_hooks_and_integrations_are_read_flag_by_flag() {
    let fake = Fake::answering(&[
        (
            &format!("GET {GITLAB}/projects/g%2Fp/hooks?per_page=50&page=1"),
            200,
            json!([
                {"id": 1, "url": CANARY, "releases_events": true, "tag_push_events": true, "confidential_issues_events": true, "pipeline_events": true, "push_events": true, "note_events": true, "job_events": true, "wiki_page_events": true, "deployment_events": true, "feature_flag_events": true, "alert_events": true, "emoji_events": true, "member_events": true, "commit_events": true, "confidential_note_events": true, "vulnerability_events": true, "milestone_events": true, "issues_events": true, "merge_requests_events": true},
                {"id": 2, "url": "https://discord.com/api/webhooks/2/x", "url_variables": [{"key": "a"}], "releases_events": true},
                {"url": "https://o.webhook.office.com/webhookb2/x", "releases_events": true},
                {"id": 4, "url": CANARY, "push_events": true},
                {"id": 5, "url": CANARY, "active": false, "releases_events": true},
            ]),
        ),
        (
            &format!("GET {GITLAB}/projects/g%2Fp/integrations?per_page=50&page=1"),
            200,
            json!([
                {"id": 6, "slug": "discord", "active": true, "releases_events": true},
                {"id": 7, "slug": "microsoft-teams", "active": false, "releases_events": true},
                {"id": 8, "slug": "jira", "active": true},
            ]),
        ),
    ]);
    let (imported, held) = read_at(
        &fake,
        (Forge::GitLab, GITLAB),
        Scope::Repository("g/p"),
        true,
    )
    .unwrap();
    let told = told(&imported);
    assert_eq!(
        told[..3],
        [
            "hook 1 of g/p: releases: mapped",
            "hook 1 of g/p: tag push: mapped",
            "hook 1 of g/p: merge requests: mapped",
        ]
    );
    assert!(told.contains(&"hook 1 of g/p: alert: no equivalent: herald announces security alerts, not GitLab's incident alerts".to_owned()));
    assert!(told.contains(&format!("hook 4 of g/p: push: no equivalent: {PUSHES}")));
    assert!(
        told.contains(&"hook 5 of g/p: discord.com: no equivalent: it is not active".to_owned())
    );
    assert!(
        told.contains(
            &"integration microsoft-teams of g/p: microsoft-teams: no equivalent: it is not active"
                .to_owned()
        )
    );
    assert!(
        told.contains(
            &"integration jira of g/p: jira: no equivalent: it posts to no chat herald posts to"
                .to_owned()
        )
    );
    assert_eq!(told.len(), 26);
    let origins: Vec<&str> = imported
        .feeds
        .iter()
        .map(|feed| feed.origin.as_str())
        .collect();
    assert_eq!(
        origins,
        [
            "hook 1 of g/p",
            "hook 2 of g/p",
            "hook 0 of g/p",
            "integration discord of g/p"
        ]
    );
    assert!(imported.feeds[0].wants.confidential);
    assert_eq!(imported.feeds[0].wants.runs.from, Vec::<String>::new());
    assert_eq!(imported.feeds[2].place.chat, Chat::Teams);
    assert!(!imported.feeds[2].wants.confidential);
    let holdings: Vec<String> = held
        .iter()
        .map(|held| match &held.holding {
            Holding::Url(url) => format!("url {}", url.expose()),
            Holding::Unstorable(why) => why.clone(),
            Holding::GithubHook(id) => format!("hook {id}"),
        })
        .collect();
    assert_eq!(
        holdings,
        [
            format!("url {CANARY}"),
            "its URL holds masked variables, so the one GitLab shows for discord.com is not what it posts to".to_owned(),
            "it is an Office 365 connector's URL, and herald posts through a Workflows webhook; make one for the channel and store its URL".to_owned(),
            "GitLab's documentation does not say an integration's settings are read back with its webhook".to_owned(),
        ]
    );
}

#[test]
fn a_gitlab_group_s_hooks_are_read_by_its_escaped_path() {
    let fake = listing(
        &format!("{GITLAB}/groups/g%2Fs/hooks?per_page=50&page=1"),
        json!([{"id": 1, "url": "https://hooks.slack-gov.com/services/x", "issues_events": true}]),
    );
    let (imported, held) =
        read_at(&fake, (Forge::GitLab, GITLAB), Scope::Owner("g/s"), false).unwrap();
    assert!(held.is_empty());
    assert_eq!(imported.feeds[0].place.chat, Chat::SlackGov);
    assert_eq!(imported.feeds[0].target.owner.as_deref(), Some("g/s"));
    assert_eq!(imported.feeds[0].target.repository, None);
}

#[test]
fn forgejo_hooks_are_read_by_type_and_each_ended_run_told() {
    let fake = listing(
        &format!("{FORGEJO}/repos/o/r/hooks?limit=50&page=1"),
        json!([
            {"id": 1, "type": "discord", "active": true, "url": CANARY, "events": ["action_run_failure", "workflow_run_success", "workflow_run_cancelled", "workflow_run_skipped", "workflow_job_queued", "pull_request_label", "schedule", "workflow_run_running", "wiki", "repository", "pull_request_review_approved", "issue_comment", "fork", "delete", "package", "release", "push", "issues", "pull_request", "something_new"]},
            {"id": 2, "type": "matrix", "active": true, "events": ["release"], "metadata": {"homeserver_url": "https://matrix.example", "room_id": "!r:example"}},
            {"id": 3, "type": "matrix", "active": true, "events": ["release"]},
            {"id": 4, "type": "matrix", "active": false, "events": ["release"]},
            {"id": 5, "type": "msteams", "active": true, "events": ["release"], "config": {"url": "https://o.webhook.office.com/webhookb2/x"}},
            {"id": 6, "type": "gitea", "active": true, "events": ["release"]},
        ]),
    );
    let (imported, held) = read_at(
        &fake,
        (Forge::Forgejo, FORGEJO),
        Scope::Repository("o/r"),
        true,
    )
    .unwrap();
    let told = told(&imported);
    assert_eq!(
        told[4..9],
        [
            "hook 1 of o/r: workflow_job_queued: no equivalent: herald announces a run, not its jobs",
            "hook 1 of o/r: pull_request_label: no equivalent: herald announces what an issue or pull request did, not its assignees, labels, milestone, pushes or review requests",
            "hook 1 of o/r: schedule: no equivalent: herald announces a run once it ends, not what started it",
            "hook 1 of o/r: workflow_run_running: no equivalent: herald announces a run once it ends",
            "hook 1 of o/r: wiki: no equivalent: herald announces no wiki pages",
        ]
    );
    assert!(told.contains(&"hook 1 of o/r: something_new: not read".to_owned()));
    for line in [
        format!("hook 1 of o/r: push: mapped partly: {TAG_PART}"),
        "hook 1 of o/r: delete: no equivalent: herald announces no deleted branch or tag"
            .to_owned(),
        format!("hook 1 of o/r: issue_comment: no equivalent: {COMMENTS}"),
        "hook 1 of o/r: issues: mapped".to_owned(),
        "hook 1 of o/r: pull_request: mapped".to_owned(),
        "hook 1 of o/r: package: mapped".to_owned(),
        "hook 1 of o/r: fork: no equivalent: herald announces no forks".to_owned(),
        format!("hook 1 of o/r: pull_request_review_approved: no equivalent: {REVIEWS}"),
    ] {
        assert!(told.contains(&line), "{line} in {told:?}");
    }
    assert!(told.contains(&"hook 1 of o/r: repository: no equivalent: herald announces no repository's creation or deletion".to_owned()));
    assert!(told.contains(&"hook 3 of o/r: matrix: not read".to_owned()));
    assert!(told.contains(&"hook 4 of o/r: matrix: no equivalent: it is not active".to_owned()));
    assert!(told.contains(
        &"hook 6 of o/r: gitea: no equivalent: it posts to no chat herald posts to".to_owned()
    ));
    assert_eq!(
        imported.feeds[0].wants.runs.conclusions,
        ["failure", "success", "cancelled", "skipped"]
    );
    assert_eq!(imported.feeds[1].wants.runs.from, Vec::<String>::new());
    let (_, unheld) = read_at(
        &fake,
        (Forge::Forgejo, FORGEJO),
        Scope::Repository("o/r"),
        false,
    )
    .unwrap();
    assert!(unheld.is_empty());
    assert_eq!(
        imported.feeds[1].place.chat,
        Chat::Matrix("https://matrix.example".to_owned())
    );
    assert_eq!(imported.feeds[1].place.bot.as_deref(), Some("!r:example"));
    let holdings: Vec<String> = held
        .iter()
        .map(|held| match &held.holding {
            Holding::Url(url) => format!("url {}", url.expose()),
            Holding::Unstorable(why) => why.clone(),
            Holding::GithubHook(id) => format!("hook {id}"),
        })
        .collect();
    assert_eq!(
        holdings,
        [
            format!("url {CANARY}"),
            "a Matrix bot's access token is not read; Forgejo sends it in a header herald drops unread".to_owned(),
            "it is an Office 365 connector's URL, and herald posts through a Workflows webhook; make one for the channel and store its URL".to_owned(),
        ]
    );
}

#[test]
fn a_forgejo_organization_s_hook_is_held_as_unstorable() {
    let fake = listing(
        &format!("{FORGEJO}/orgs/o/hooks?limit=50&page=1"),
        json!([{"id": 1, "type": "slack", "active": true, "events": ["release"], "config": {"url": "https://hooks.slack.com/services/x"}}]),
    );
    let (imported, held) =
        read_at(&fake, (Forge::Forgejo, FORGEJO), Scope::Owner("o"), true).unwrap();
    assert_eq!(imported.feeds[0].origin, "hook 1 of the owner o");
    assert!(
        matches!(held.as_slice(), [Held { holding: Holding::Unstorable(why), .. }] if why == "an organization's hook is stored into no repository's secrets")
    );
}

#[test]
fn each_forge_s_refusal_names_what_it_documents_its_hooks_need() {
    let misshapen = listing(
        &format!("{GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
        json!([{"id": "seven"}]),
    );
    assert!(
        read_at(
            &misshapen,
            (Forge::GitHub, GITHUB),
            Scope::Repository("o/r"),
            false
        )
        .unwrap_err()
        .starts_with("the hooks could not be read: ")
    );
    for (forge, documented) in [
        (
            Forge::GitHub,
            "GitHub documents the Webhooks permission (read)",
        ),
        (
            Forge::GitLab,
            "GitLab documents the Maintainer or Owner role",
        ),
        (
            Forge::Forgejo,
            "Forgejo's documentation names no role or scope for hooks",
        ),
    ] {
        assert!(crate::importing::permits::reading(forge).starts_with(documented));
    }
    for (forge, base, url, scope) in [
        (
            Forge::GitLab,
            GITLAB,
            format!("{GITLAB}/projects/g%2Fp/hooks?per_page=50&page=1"),
            Scope::Repository("g/p"),
        ),
        (
            Forge::Forgejo,
            FORGEJO,
            format!("{FORGEJO}/repos/o/r/hooks?limit=50&page=1"),
            Scope::Repository("o/r"),
        ),
    ] {
        let refused = Fake::answering(&[(&format!("GET {url}"), 401, json!({}))]);
        assert_eq!(
            read_at(&refused, (forge, base), scope, false).unwrap_err(),
            format!(
                "the hooks were refused with 401: {}",
                crate::importing::permits::reading(forge)
            )
        );
    }
}
