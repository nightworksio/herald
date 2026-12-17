use super::*;

fn target(repository: &str) -> Target {
    Target {
        forge: "github",
        repository: Some(repository.to_owned()),
        owner: None,
        api: None,
    }
}

fn webhook(chat: Chat, key: &str) -> Place {
    Place {
        chat,
        bot: None,
        secret: None,
        key: key.to_owned(),
    }
}

fn wants(signals: &[Signal]) -> Wants {
    Wants {
        signals: signals.iter().copied().collect(),
        ..Wants::default()
    }
}

fn feed(origin: &str, target: Target, place: Place, wants: Wants) -> Feed {
    Feed {
        origin: origin.to_owned(),
        target,
        place,
        wants,
    }
}

fn written_into(text: &str, feeds: Vec<Feed>, bots: Bots<'_>) -> (String, Vec<Needed>) {
    let mut document = crate::edited::read(text).unwrap();
    let imported = Imported {
        told: Vec::new(),
        feeds,
    };
    let needed = written(&mut document, &imported, bots).unwrap();
    (document.text().to_owned(), needed)
}

#[test]
fn each_item_is_told_as_mapped_partly_unmapped_or_unread() {
    let told = |verdict| Told::of("hook 1 of o/r", "push", verdict).to_string();
    assert_eq!(told(Verdict::Mapped), "hook 1 of o/r: push: mapped");
    assert_eq!(
        told(Verdict::Partly("tags alone".to_owned())),
        "hook 1 of o/r: push: mapped partly: tags alone"
    );
    assert_eq!(
        told(Verdict::Unmapped("none".to_owned())),
        "hook 1 of o/r: push: no equivalent: none"
    );
    assert_eq!(told(Verdict::Unread), "hook 1 of o/r: push: not read");
    let mut imported = Imported::default();
    imported.tell(Told::of("a", "b", Verdict::Mapped));
    assert_eq!(imported.told.len(), 1);
    assert_eq!(
        secret_name("slack-gov-2", "WEBHOOK"),
        "HERALD_SLACK_GOV_2_WEBHOOK"
    );
}

#[test]
fn each_secret_name_an_import_writes_is_one_the_scrubber_leaves() {
    for (name, written) in [
        ("2fa-alerts", "HERALD_2_FA_ALERTS_WEBHOOK"),
        ("s3a", "HERALD_S3_A_WEBHOOK"),
        ("ops--team", "HERALD_OPS_TEAM_WEBHOOK"),
        (
            "infrastructurealerts",
            "HERALD_INFRASTRUCTUREA_LERTS_WEBHOOK",
        ),
        ("", "HERALD_WEBHOOK"),
    ] {
        assert_eq!(secret_name(name, "WEBHOOK"), written, "{name}");
        assert!(
            lunarlight_redact::reference::is_reference(written),
            "{written}"
        );
    }
    for (long, length) in [
        ("word-".repeat(20), lunarlight_redact::reference::MOST_BYTES),
        (format!("words-{}", "word-".repeat(20)), 60),
    ] {
        let named = secret_name(&long, "WEBHOOK");
        assert_eq!(
            (
                lunarlight_redact::reference::is_reference(&named),
                named.ends_with("_WORD_WEBHOOK"),
                named.len()
            ),
            (true, true, length)
        );
    }
}

#[test]
fn a_webhook_s_releases_adopt_the_shipped_preset_and_confidential_issues_go_to_a_private_route() {
    let (text, needed) = written_into(
        "version = 1\n",
        vec![
            feed(
                "hook 1 of o/cli",
                target("o/cli"),
                webhook(Chat::Discord, "hook 1"),
                wants(&[Signal::Release, Signal::Tag]),
            ),
            feed(
                "hook 2 of o/cli",
                target("o/cli"),
                webhook(Chat::Discord, "hook 2"),
                Wants {
                    confidential: true,
                    ..wants(&[Signal::Issue, Signal::PullRequest])
                },
            ),
            feed(
                "hook 3 of o/cli",
                target("o/cli"),
                webhook(Chat::Discord, "hook 1"),
                wants(&[Signal::Release]),
            ),
        ],
        Bots::default(),
    );
    assert_eq!(
        text,
        r#"version = 1

[destinations.discord]
kind = "discord"
webhook = { secret = "HERALD_DISCORD_WEBHOOK" }

[destinations.discord-2]
kind = "discord"
webhook = { secret = "HERALD_DISCORD_2_WEBHOOK" }

[sources.cli]
kind = "github"
repository = "o/cli"
signals = ["release", "tag"]

[sources.cli-2]
kind = "github"
repository = "o/cli"
signals = ["pull-request", "issue"]
issues = { confidential = true }

# imported from hook 1 of o/cli, hook 3 of o/cli
[presets.discord-releases]
use = "herald:announce-releases"
destination = "discord"
sources = ["cli"]

# imported from hook 2 of o/cli
[[routes]]
id = "discord-2-issue"
sources = ["cli-2"]
kinds = ["issue"]
destination = "discord-2"
template = "herald:issue"
private = true

# imported from hook 2 of o/cli
[[routes]]
id = "discord-2-pull-request"
sources = ["cli-2"]
kinds = ["pull-request"]
destination = "discord-2"
template = "herald:pull-request"
"#
    );
    assert_eq!(
        needed,
        [
            Needed {
                secret: "HERALD_DISCORD_WEBHOOK".to_owned(),
                place: "hook 1".to_owned(),
                webhook: true
            },
            Needed {
                secret: "HERALD_DISCORD_2_WEBHOOK".to_owned(),
                place: "hook 2".to_owned(),
                webhook: true
            },
        ]
    );
}

/// What the bots' import writes, each part found in the config.
const BOT_PARTS: [&str; 16] = [
    "[destinations.slack-2]\nkind = \"slack\"\ntoken = { secret = \"HERALD_SLACK_2_TOKEN\" }\n",
    "[destinations.slack-3]\nkind = \"slack\"\ndomain = \"slack-gov.com\"\nwebhook = { secret = \"HERALD_SLACK_3_WEBHOOK\" }\n",
    "[destinations.teams]\nkind = \"teams\"\napp_id = \"app\"\ntenant = \"contoso.onmicrosoft.com\"\napp_password = { secret = \"HERALD_TEAMS_APP_PASSWORD\" }\n",
    "[destinations.matrix]\nkind = \"matrix\"\nhomeserver = \"https://matrix.example\"\ntoken = { secret = \"HERALD_MATRIX_TOKEN\" }\n",
    "[destinations.slack-4]\nkind = \"slack\"\ndomain = \"slack-gov.com\"\ntoken = { secret = \"SLACK_BOT\" }\n",
    "[destinations.teams-2]\nkind = \"teams\"\nwebhook = { secret = \"TEAMS_URL\" }\n",
    "[sources.r]\nkind = \"github\"\nrepository = \"o/r\"\nsignals = [\"pull-request\", \"issue\"]\npulls = { labels = [\"bug\"] }\nissues = { labels = [\"bug\"] }\n",
    "[sources.sub]\nkind = \"gitlab\"\nowner = \"group/sub\"\napi = \"https://gitlab.example/api/v4\"\nsignals = [\"alert\"]\n",
    "[sources.r-2]\nkind = \"github\"\nrepository = \"o/r\"\nsignals = [\"release\", \"run\"]\nruns = { from = [\"actions\", \"checks\"], workflows = [\"ci\"], triggers = [\"push\"], branches = [\"main\"], conclusions = [\"failure\"] }\n",
    "id = \"slack-2-issue\"\nsources = [\"r\"]\nkinds = [\"issue\"]\ndestination = \"slack-2\"\ntemplate = \"herald:issue\"\nchannel = \"C1\"\n",
    "id = \"teams-run-2\"\nsources = [\"r-2\"]\nkinds = [\"run\"]\ndestination = \"teams\"\ntemplate = \"herald:run\"\nconversation = \"19:a@thread.tacv2\"\n",
    "id = \"matrix-milestone\"\nsources = [\"r-3\"]\nkinds = [\"milestone\"]\ndestination = \"matrix\"\ntemplate = \"herald:milestone\"\nroom = \"!room:matrix.example\"\n",
    "id = \"matrix-package-version\"\n",
    "[sources.r-3]\nkind = \"github\"\nrepository = \"o/r\"\nsignals = [\"release\", \"package\", \"milestone\"]\n",
    "id = \"slack-4-release\"\nsources = [\"r-3\"]\nkinds = [\"release\"]\ndestination = \"slack-4\"\ntemplate = \"herald:release\"\nchannel = \"C9\"\n",
    "[presets.teams-2-releases]\nuse = \"herald:announce-releases\"\ndestination = \"teams-2\"\nsources = [\"r-3\"]\n",
];

/// Each secret the bots' import names, and whether it holds a webhook.
const BOT_SECRETS: [(&str, bool); 6] = [
    ("HERALD_SLACK_2_TOKEN", false),
    ("HERALD_SLACK_3_WEBHOOK", true),
    ("HERALD_TEAMS_APP_PASSWORD", false),
    ("HERALD_MATRIX_TOKEN", false),
    ("SLACK_BOT", false),
    ("TEAMS_URL", true),
];

#[test]
fn bots_name_their_place_and_credential_and_filters_make_a_source_of_their_own() {
    let bot = |chat: Chat, place: &str| Place {
        chat,
        bot: Some(place.to_owned()),
        secret: None,
        key: "bot".to_owned(),
    };
    let owner = Target {
        forge: "gitlab",
        repository: None,
        owner: Some("group/sub".to_owned()),
        api: Some("https://gitlab.example/api/v4".to_owned()),
    };
    let labelled = Wants {
        labels: vec!["bug".to_owned()],
        ..wants(&[Signal::PullRequest, Signal::Issue])
    };
    let ran = Wants {
        runs: Runs {
            from: vec!["actions".to_owned(), "checks".to_owned()],
            workflows: vec!["ci".to_owned()],
            triggers: vec!["push".to_owned()],
            branches: vec!["main".to_owned()],
            conclusions: vec!["failure".to_owned()],
        },
        ..wants(&[Signal::Run, Signal::Release])
    };
    let (text, needed) = written_into(
        "version = 1\n\n[destinations.slack]\nkind = \"slack\"\n\n[[routes]]\nid = \"teams-run\"\n",
        vec![
            feed(
                "/github subscribe o/r",
                target("o/r"),
                bot(Chat::Slack, "C1"),
                labelled,
            ),
            feed(
                "hook 4 of the owner group/sub",
                owner,
                webhook(Chat::SlackGov, "hook 4"),
                wants(&[Signal::Alert]),
            ),
            feed(
                "step",
                target("o/r"),
                bot(Chat::Teams, "19:a@thread.tacv2"),
                ran,
            ),
            feed(
                "hook 5",
                target("o/r"),
                Place {
                    chat: Chat::Matrix("https://matrix.example".to_owned()),
                    bot: Some("!room:matrix.example".to_owned()),
                    secret: None,
                    key: "hook 5".to_owned(),
                },
                wants(&[Signal::Milestone, Signal::Package]),
            ),
            feed(
                "workflow",
                target("o/r"),
                Place {
                    chat: Chat::SlackGov,
                    bot: Some("C9".to_owned()),
                    secret: Some("SLACK_BOT".to_owned()),
                    key: "bot slack".to_owned(),
                },
                wants(&[Signal::Release]),
            ),
            feed(
                "workflow 2",
                target("o/r"),
                Place {
                    chat: Chat::Teams,
                    bot: None,
                    secret: Some("TEAMS_URL".to_owned()),
                    key: "TEAMS_URL".to_owned(),
                },
                wants(&[Signal::Release]),
            ),
        ],
        Bots {
            teams: Some(&TeamsBot {
                app_id: "app".to_owned(),
                tenant: "contoso.onmicrosoft.com".to_owned(),
            }),
        },
    );
    for part in BOT_PARTS {
        assert!(text.contains(part), "{part}\nnot in\n{text}");
    }
    assert_eq!(
        needed
            .iter()
            .map(|need| (need.secret.as_str(), need.webhook))
            .collect::<Vec<_>>(),
        BOT_SECRETS
    );
}

#[test]
fn a_teams_bot_without_an_app_id_and_tables_written_otherwise_are_left_to_the_operator() {
    let bot = Place {
        chat: Chat::Teams,
        bot: Some("19:a".to_owned()),
        secret: None,
        key: "bot".to_owned(),
    };
    let (text, _) = written_into(
        "",
        vec![feed("o", target("o/r"), bot.clone(), wants(&[Signal::Run]))],
        Bots::default(),
    );
    assert!(
        text.contains("[destinations.teams]\nkind = \"teams\"\napp_password"),
        "{text}"
    );
    for (config, refused) in [
        (
            "routes = 1\n",
            "routes is not written as [[routes]]; edit it by hand",
        ),
        (
            "destinations = 1\n",
            "destinations is not written as a table; edit it by hand",
        ),
        (
            "sources = 1\n",
            "sources is not written as a table; edit it by hand",
        ),
    ] {
        let mut document = crate::edited::read(config).unwrap();
        let imported = Imported {
            told: Vec::new(),
            feeds: vec![feed("o", target("o/r"), bot.clone(), wants(&[Signal::Run]))],
        };
        assert_eq!(
            written(&mut document, &imported, Bots::default()),
            Err(refused.to_owned())
        );
    }
    let mut document = crate::edited::read("presets = 1\n").unwrap();
    let imported = Imported {
        told: Vec::new(),
        feeds: vec![feed(
            "o",
            target("o/r"),
            webhook(Chat::Discord, "hook"),
            wants(&[Signal::Release]),
        )],
    };
    assert_eq!(
        written(&mut document, &imported, Bots::default()),
        Err("presets is not written as a table; edit it by hand".to_owned())
    );
}

#[test]
fn labels_on_pull_requests_alone_narrow_no_issues() {
    let (written, _) = written_into(
        "",
        vec![feed(
            "hook 1 of o/r",
            target("o/r"),
            webhook(Chat::Discord, "HERALD_DISCORD_WEBHOOK"),
            Wants {
                labels: vec!["bug".to_owned()],
                ..wants(&[Signal::PullRequest])
            },
        )],
        Bots::default(),
    );
    assert!(
        written.contains("signals = [\"pull-request\"]\npulls = { labels = [\"bug\"] }\n"),
        "{written}"
    );
    assert!(!written.contains("issues ="), "{written}");
}

#[test]
fn a_name_is_taken_by_a_route_s_id_and_a_table_s_name_alone() {
    let file = crate::edited::read(
        "[[routes]]\nid = \"r\"\ndestination = \"d\"\n\n[destinations.chat]\nkind = \"slack\"\n",
    )
    .unwrap();
    let mut naming = Naming::of(&file);
    assert_eq!(naming.free("r"), "r-2");
    assert_eq!(naming.free("d"), "d");
    assert_eq!(naming.free("chat"), "chat-2");
    assert_eq!(naming.free("slack"), "slack");
    assert_eq!(naming.free("0"), "0");
}
