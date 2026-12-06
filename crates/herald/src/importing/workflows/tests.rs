use std::fmt::Write as _;

use super::*;

fn target() -> Target {
    Target {
        forge: "github",
        repository: Some("o/r".to_owned()),
        owner: None,
        api: None,
    }
}

fn read(files: &[(&str, &str)]) -> Imported {
    let files = files
        .iter()
        .map(|(name, text)| ((*name).to_owned(), Ok((*text).to_owned())))
        .collect::<Vec<_>>();
    imported(&files, &target())
}

fn told(imported: &Imported) -> Vec<String> {
    imported.told.iter().map(ToString::to_string).collect()
}

const RELEASED: &str = r#"
name: release
on:
  release:
    types: [published]
  push:
    tags: ["v*"]
  workflow_dispatch:
  merge_group:
env:
  DISCORD_WEBHOOK: ${{ secrets.DISCORD_RELEASES }}
jobs:
  announce:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v6
      - run: echo hi
      - uses: actions/checkout@v6
      - uses: Ilshidur/action-discord@0.4.0
      - uses: slackapi/slack-github-action@v2
        if: success()
        with:
          method: chat.postMessage
          token: ${{ secrets.SLACK_BOT_TOKEN }}
          channel: C0123
      - uses: aliencube/microsoft-teams-actions/sub@v1
        with:
          webhook_uri: ${{ vars.TEAMS }}
      - uses: sarisia/actions-status-discord@v1
        with:
          username: herald
"#;

#[test]
fn each_known_announcing_step_keeps_its_secret_s_name_and_takes_what_its_workflow_runs_on() {
    let imported = read(&[("release.yml", RELEASED)]);
    assert_eq!(
        told(&imported),
        [
            "release.yml: on release: mapped",
            "release.yml: on push: mapped",
            format!("release.yml: on workflow_dispatch: no equivalent: {STARTED}").as_str(),
            "release.yml: on merge_group: not read",
            format!("release.yml: actions/checkout@v6: no equivalent: {UNKNOWN}").as_str(),
            "release.yml job announce step 4: Ilshidur/action-discord@0.4.0: mapped",
            "release.yml job announce step 5: slackapi/slack-github-action@v2: mapped partly: its if: condition is not read",
            "release.yml job announce step 6: aliencube/microsoft-teams-actions/sub@v1: mapped partly: its webhook_uri is not read from a secret, so the destination names one of its own; store the value there",
            "release.yml job announce step 7: sarisia/actions-status-discord@v1: mapped",
        ]
    );
    let [discord, slack, teams, sarisia] = imported.feeds.as_slice() else {
        panic!("four feeds: {:?}", imported.feeds);
    };
    assert_eq!(sarisia.place, discord.place);
    assert_eq!(discord.place.chat, Chat::Discord);
    assert_eq!(discord.place.secret.as_deref(), Some("DISCORD_RELEASES"));
    assert_eq!(discord.place.key, "DISCORD_RELEASES");
    assert_eq!(
        discord.wants.signals,
        [Signal::Release, Signal::Tag].into_iter().collect()
    );
    assert_eq!(slack.place.bot.as_deref(), Some("C0123"));
    assert_eq!(slack.place.secret.as_deref(), Some("SLACK_BOT_TOKEN"));
    assert_eq!(slack.place.key, "bot slack");
    assert_eq!(teams.place.secret, None);
    assert_eq!(teams.place.key, "release.yml job announce step 6");
    assert_eq!(teams.target, target());
}

#[test]
fn triggers_map_by_their_filters_and_a_workflow_with_nothing_mapped_writes_no_step() {
    let imported = read(&[
        (
            "a.yaml",
            "on: [pull_request, issues, deployment, deployment_status, registry_package, schedule]\njobs:\n  j:\n    if: always()\n    steps:\n      - uses: tsickert/discord-webhook@v7\n        with:\n          webhook-url: ${{ secrets.HOOK }}\n",
        ),
        (
            "b.yml",
            "on:\n  push:\n    branches: [main]\n  workflow_run:\n    workflows: CI\n    branches: [main]\njobs:\n  j:\n    steps:\n      - uses: rtCamp/action-slack-notify@v2\n        env:\n          SLACK_WEBHOOK: ${{ secrets.SLACK }}\n",
        ),
        (
            "c.yml",
            "on: push\njobs:\n  j:\n    steps:\n      - uses: skitionek/notify-microsoft-teams@master\n        with:\n          webhook_url: ${{ secrets.TEAMS }}\n",
        ),
        (
            "d.yml",
            "on: schedule\njobs:\n  j:\n    steps:\n      - uses: appleboy/discord-action@v1\n        with:\n          webhook_id: ${{ secrets.ID }}\n",
        ),
        (
            "e.yml",
            "on: pull_request_target\njobs:\n  j:\n    steps:\n      - uses: sarisia/actions-status-discord@v1\n        with:\n          username: herald\n      - uses: slackapi/slack-github-action@v2\n        with:\n          token: ${{ secrets.T }}\n",
        ),
    ]);
    assert_eq!(
        told(&imported),
        [
            "a.yaml: on pull_request: mapped",
            "a.yaml: on issues: mapped",
            "a.yaml: on deployment: mapped",
            "a.yaml: on deployment_status: mapped",
            "a.yaml: on registry_package: mapped",
            format!("a.yaml: on schedule: no equivalent: {STARTED}").as_str(),
            "a.yaml job j step 1: tsickert/discord-webhook@v7: mapped partly: its if: condition is not read",
            "b.yml: on push: no equivalent: herald announces no pushes",
            "b.yml: on workflow_run: mapped",
            "b.yml job j step 1: rtCamp/action-slack-notify@v2: mapped",
            "c.yml: on push: mapped partly: a tag's push is announced; a branch's push has no equivalent",
            "c.yml job j step 1: skitionek/notify-microsoft-teams@master: mapped",
            format!("d.yml: on schedule: no equivalent: {STARTED}").as_str(),
            "d.yml job j step 1: appleboy/discord-action@v1: no equivalent: nothing its workflow runs on has an equivalent",
            "e.yml: on pull_request_target: mapped",
            "e.yml job j step 1: sarisia/actions-status-discord@v1: no equivalent: it names neither a webhook nor a bot token with a channel's id",
            "e.yml job j step 2: slackapi/slack-github-action@v2: no equivalent: it names neither a webhook nor a bot token with a channel's id",
        ]
    );
    assert!(
        imported.feeds[0]
            .wants
            .signals
            .contains(&Signal::Deployment)
    );
    assert_eq!(imported.feeds[1].wants.runs.workflows, ["CI"]);
    assert_eq!(imported.feeds[1].wants.runs.branches, ["main"]);
    assert_eq!(
        imported.feeds[2].wants.signals,
        [Signal::Tag].into_iter().collect()
    );
}

#[test]
fn a_file_that_is_not_yaml_or_is_empty_is_told_unread() {
    let imported = read(&[
        ("bad.yml", "on: [unclosed\n"),
        ("empty.yml", ""),
        ("odd.yml", "true: push\njobs: 1\n"),
    ]);
    let told = told(&imported);
    assert!(
        told[0].starts_with("bad.yml: the file, which is not YAML ("),
        "{told:?}"
    );
    assert!(told[0].ends_with("): not read"), "{told:?}");
    assert_eq!(told[1], "empty.yml: the file, which is empty: not read");
    assert_eq!(
        told[2],
        "odd.yml: on push: mapped partly: a tag's push is announced; a branch's push has no equivalent"
    );
    assert_eq!(told.len(), 3);
    assert_eq!(imported.feeds, Vec::new());
}

#[test]
fn a_secret_is_read_from_its_expression_alone_and_an_announcer_by_its_owner_and_name() {
    let secret = |text: &str| secret_of(&Yaml::String(text.to_owned()));
    assert_eq!(secret("${{ secrets.A_1 }}").as_deref(), Some("A_1"));
    assert_eq!(secret("${{secrets.B}}").as_deref(), Some("B"));
    assert_eq!(secret("${{ secrets.A-1 }}"), None);
    assert_eq!(secret("${{ vars.A }}"), None);
    assert_eq!(secret("https://hooks.slack.com/x"), None);
    assert_eq!(secret_of(&Yaml::Integer(1)), None);
    assert_eq!(
        announcer("SlackAPI/slack-github-action@abc"),
        Some(Chat::Slack)
    );
    assert_eq!(announcer("slackapi/slack-github-action-fork@v1"), None);
    assert_eq!(strings(Some(&Yaml::Integer(1))), Vec::<String>::new());
    assert_eq!(triggers(Some(&Yaml::Integer(1))).len(), 0);
}

/// A workflow holding `values` values once its alias is expanded.
fn holding(values: usize) -> String {
    let inner = vec!["x"; 99].join(",");
    let mut items = vec!["*a"; (values - 105) / 100];
    items.resize(items.len() + (values - 105) % 100, "y");
    format!("on: release\nx: [&a [{inner}], {}]\n", items.join(","))
}

/// A workflow whose alias, naming a list `levels` deep, is used `under`
/// lists deep.
fn nesting(levels: usize, under: usize) -> String {
    format!(
        "a: &a {}{}\nb: {}*a{}\n",
        "[".repeat(levels),
        "]".repeat(levels),
        "[".repeat(under),
        "]".repeat(under)
    )
}

const ANCHORED: &str = r"
on: release
jobs:
  announce:
    runs-on: ubuntu-latest
    steps:
      - &discord
        uses: Ilshidur/action-discord@0.4.0
        env:
          DISCORD_WEBHOOK: ${{ secrets.DISCORD_RELEASES }}
  again:
    runs-on: ubuntu-latest
    steps:
      - *discord
";

const EXPANDED: &str = r"
on: release
jobs:
  announce:
    runs-on: ubuntu-latest
    steps:
      - uses: Ilshidur/action-discord@0.4.0
        env:
          DISCORD_WEBHOOK: ${{ secrets.DISCORD_RELEASES }}
  again:
    runs-on: ubuntu-latest
    steps:
      - uses: Ilshidur/action-discord@0.4.0
        env:
          DISCORD_WEBHOOK: ${{ secrets.DISCORD_RELEASES }}
";

#[test]
fn an_alias_is_read_as_the_node_it_names() {
    let anchored = read(&[("release.yml", ANCHORED)]);
    let expanded = read(&[("release.yml", EXPANDED)]);
    assert_eq!(anchored.feeds.len(), 2);
    assert!(
        anchored
            .feeds
            .iter()
            .all(|feed| feed.place.secret.as_deref() == Some("DISCORD_RELEASES"))
    );
    assert_eq!(anchored.feeds, expanded.feeds);
    assert_eq!(told(&anchored), told(&expanded));
}

/// Lists `n0` to `n{depth}`, `n0` of `width` values and each next one of
/// `width` aliases of the one before.
fn chain(width: usize, depth: usize) -> String {
    let mut text = format!("n0: &n0 [{}]\n", vec!["x"; width].join(","));
    for level in 1..=depth {
        let aliases = vec![format!("*n{}", level - 1); width].join(",");
        writeln!(text, "n{level}: &n{level} [{aliases}]").unwrap();
    }
    text
}

/// The values of `yaml` as loaded, keys included.
fn spread(yaml: &Yaml) -> usize {
    1 + match yaml {
        Yaml::Array(items) => items.iter().map(spread).sum(),
        Yaml::Hash(table) => table
            .iter()
            .map(|(key, value)| spread(key) + spread(value))
            .sum(),
        _ => 0,
    }
}

/// The scan of `text`'s events.
fn scanned(text: &str) -> Scanned {
    let mut scanned = Scanned::default();
    Parser::new_from_str(text).load(&mut scanned, true).unwrap();
    scanned
}

#[test]
fn an_alias_bomb_is_counted_from_its_events_and_refused_before_it_loads() {
    let small = chain(10, 2);
    let loaded = YamlLoader::load_from_str(&small).unwrap();
    assert_eq!(spread(&loaded[0]), 1 + (1 + 11) + (1 + 111) + (1 + 1111));
    assert_eq!(scanned(&small).values, spread(&loaded[0]));
    assert_eq!(refused(&small), None);

    let bomb = chain(10, 20);
    assert!(10_usize.checked_pow(20).is_none());
    let started = std::time::Instant::now();
    let scan = scanned(&bomb);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(
        scan.refused.as_deref(),
        Some("which holds more than 100000 values once its aliases are expanded")
    );
    assert!(scan.values <= MOST_VALUES + 11_111);
    assert_eq!(scan.open.len(), 2);
    assert_eq!(scan.anchors.len(), 5);
    assert_eq!(refused(&bomb), scan.refused);
}

#[test]
fn a_file_holding_too_many_values_or_nesting_too_deep_is_told_and_not_loaded() {
    let mut bomb = String::from(
        "a: &a [\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\"]\n",
    );
    for level in 1..=9_u8 {
        let alias = char::from(b'a' + level - 1);
        let name = char::from(b'a' + level);
        writeln!(
            bomb,
            "{name}: &{name} [*{alias},*{alias},*{alias},*{alias},*{alias},*{alias},*{alias},*{alias},*{alias}]"
        )
        .unwrap();
    }
    let started = std::time::Instant::now();
    let imported = read(&[
        ("bomb.yml", &bomb),
        ("many.yml", &holding(MOST_VALUES + 1)),
        ("held.yml", &holding(MOST_VALUES)),
        ("deep.yml", &format!("{}{}", "[".repeat(65), "]".repeat(65))),
        (
            "shallow.yml",
            &format!("on: release\nx: {}{}\n", "[".repeat(63), "]".repeat(63)),
        ),
        ("aliased-deep.yml", &nesting(60, 4)),
        ("aliased-shallow.yml", &nesting(60, 3)),
        ("flat-deep.yml", &nesting(1, 63)),
        ("flat-shallow.yml", &nesting(1, 62)),
    ]);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    let told = told(&imported);
    let values = "holds more than 100000 values once its aliases are expanded";
    let levels = "nests deeper than 64 levels once its aliases are expanded";
    for (name, why) in [
        ("bomb.yml", values),
        ("many.yml", values),
        ("deep.yml", levels),
        ("aliased-deep.yml", levels),
        ("flat-deep.yml", levels),
    ] {
        let line = format!("{name}: the file, which {why}: not read");
        assert!(told.contains(&line), "{line} in {told:?}");
    }
    for name in [
        "held.yml",
        "shallow.yml",
        "aliased-shallow.yml",
        "flat-shallow.yml",
    ] {
        assert!(
            !told
                .iter()
                .any(|line| line.starts_with(&format!("{name}: the file"))),
            "{name} in {told:?}"
        );
    }
}
