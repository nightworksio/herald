use super::*;

fn table() -> toml::Table {
    toml::from_str(
        r#"
domain = "slack-gov.com"
pin = "markers"
crosspost = false
limit = 3
subscribe = { role = "1" }
kinds = ["release"]
interactions = { via = "socket" }
"#,
    )
    .unwrap()
}

#[test]
fn a_key_reads_as_its_text_its_toml_a_list_or_a_table() {
    let table = table();
    let text = |value: &str| Some(Setting::Text(value.to_owned()));
    assert_eq!(read(&table, "pin"), text("markers"));
    assert_eq!(read(&table, "crosspost"), text("false"));
    assert_eq!(read(&table, "limit"), text("3"));
    assert_eq!(read(&table, "subscribe"), Some(Setting::Table));
    assert_eq!(
        read(&table, "kinds"),
        Some(Setting::List(vec!["release".to_owned()]))
    );
    assert_eq!(read(&table, "interactions.via"), text("socket"));
    assert_eq!(read(&table, "interactions.app"), None);
    assert_eq!(read(&table, "pin.lookup"), None);
    assert_eq!(read(&table, "thread"), None);
    let mixed: toml::Table =
        toml::from_str("most = [3, \"all\", true, 1.5, 1979-05-27, [1], { a = 1 }]").unwrap();
    assert_eq!(
        read(&mixed, "most"),
        Some(Setting::List(
            ["3", "all", "true", "1.5", "1979-05-27", "", ""]
                .map(str::to_owned)
                .to_vec()
        ))
    );
    let members: toml::Table = toml::from_str(
        "[repositories.a]\nsignals = [\"run\"]\n[repositories.b]\nsignals = [\"tag\", \"run\"]\nareas = \"codeowners\"\n[repositories.c]\nareas = { docs = [\"docs/**\"] }\n[repositories.d]\n",
    )
    .unwrap();
    let list = |items: &[&str]| {
        Some(Setting::List(
            items.iter().map(|item| (*item).to_owned()).collect(),
        ))
    };
    assert_eq!(
        read(&members, "repositories.*.signals"),
        list(&["run", "tag", "run"])
    );
    assert_eq!(
        read(&members, "repositories.*.areas"),
        list(&["codeowners"])
    );
    assert_eq!(
        read(&members, "repositories.*.areas.docs"),
        list(&["docs/**"])
    );
    assert_eq!(read(&members, "repositories.*.topics"), None);
    assert_eq!(read(&members, "repositories.a.*"), list(&["run"]));
    assert_eq!(read(&members, "*.b.areas"), list(&["codeowners"]));
    assert_eq!(read(&members, "signals.*"), None);
    assert_eq!(read(&members, "repositories.*.signals.*"), None);
    let tables_only: toml::Table =
        toml::from_str("[repositories.c]\nareas = { docs = [] }\n").unwrap();
    assert_eq!(read(&tables_only, "repositories.*.areas"), list(&[]));
    assert_eq!(text_of(&table, "pin").as_deref(), Some("markers"));
    assert_eq!(text_of(&table, "kinds"), None);
    assert_eq!(text_of(&table, "subscribe"), None);
    assert_eq!(text_of(&table, "thread"), None);
}

#[test]
fn each_table_reaching_it_reads_as_the_page_writes_it() {
    assert_eq!(By::Route("news".to_owned()).to_string(), "route `news`");
    assert_eq!(By::View("queue".to_owned()).to_string(), "view `queue`");
    assert_eq!(By::Rule("flaky".to_owned()).to_string(), "rule `flaky`");
    assert_eq!(
        By::MergeQueue("main".to_owned()).to_string(),
        "merge queue `main`"
    );
}

#[test]
fn an_origin_names_each_key_as_the_table_sets_it_else_its_default() {
    let table = table();
    assert_eq!(
        written("https://hooks.{domain=slack.com}", &table),
        "https://hooks.slack-gov.com"
    );
    assert_eq!(
        written("https://{server=mastodon.social}/api", &table),
        "https://mastodon.social/api"
    );
    assert_eq!(
        written("{homeserver}/_matrix", &table),
        "{homeserver}/_matrix"
    );
    assert_eq!(written("https://{domain", &table), "https://{domain");
    assert_eq!(written("https://x.example", &table), "https://x.example");
}

#[test]
fn a_default_names_the_keys_nested_in_it_and_a_set_url_shows_no_user_query_or_fragment() {
    let table: toml::Table = toml::from_str(
        r#"
region = "eu-west-1"
api = "https://bot:pass@forge.example:8443/api/v4/?q=1#top"
homeserver = "https://matrix.example/"
host = "smtp.example"
"#,
    )
    .unwrap();
    let ses = "{endpoint=https://email.{region}.amazonaws.com}, `email-fips` where `fips`";
    assert_eq!(
        written(ses, &table),
        "https://email.eu-west-1.amazonaws.com, `email-fips` where `fips`"
    );
    assert_eq!(
        written(ses, &toml::Table::new()),
        "https://email.{region}.amazonaws.com, `email-fips` where `fips`"
    );
    assert_eq!(written("{a={b}{c}}-{region}", &table), "{b}{c}-eu-west-1");
    assert_eq!(
        written("{api}", &table),
        "https://forge.example:8443/api/v4"
    );
    assert_eq!(
        written("{homeserver}/_matrix", &table),
        "https://matrix.example/_matrix"
    );
    assert_eq!(written("{host}:{port=587}", &table), "smtp.example:587");
}

#[test]
fn a_permit_is_needed_surely_where_any_table_decides_it_else_where_it_depends() {
    use herald_kinds::{Job, Permit, When};
    const DEPENDS: When = When::Depends("an organization");
    const VIEWED: When = When::Any(&[When::Set("pin"), When::All(&[When::Set("view"), DEPENDS])]);
    let permit = |when| Permit {
        feature: "f",
        platform_permission: &[],
        why: "w",
        documented: &[],
        when,
        job: Job::Apart,
        calls: &[],
    };
    let empty = toml::Table::new();
    let pinned: toml::Table = toml::from_str("pin = \"markers\"").unwrap();
    let viewing = |name: &str| Reach {
        by: By::View(name.to_owned()),
        read: Box::new(|key: &str| (key == "view").then_some(Setting::Table)),
        within: None,
    };
    let reaches = [viewing("a"), viewing("b")];
    let alone = need(permit(DEPENDS), &empty, &[]).unwrap();
    assert_eq!((alone.by, alone.depends), (vec![], vec!["an organization"]));
    let depending = need(permit(VIEWED), &empty, &reaches).unwrap();
    assert_eq!(
        (depending.by, depending.depends),
        (
            vec![By::View("a".to_owned()), By::View("b".to_owned())],
            vec!["an organization"]
        )
    );
    let sure = need(permit(VIEWED), &pinned, &reaches).unwrap();
    assert_eq!((sure.by, sure.depends), (vec![], vec![]));
    let routed = Reach {
        by: By::Route("r".to_owned()),
        read: Box::new(|key: &str| (key == "pin").then(|| Setting::Text("x".to_owned()))),
        within: None,
    };
    let mixed = need(permit(VIEWED), &empty, &[viewing("a"), routed]).unwrap();
    assert_eq!(
        (mixed.by, mixed.depends),
        (vec![By::Route("r".to_owned())], vec![])
    );
    assert!(need(permit(When::Set("pin")), &empty, &reaches).is_none());
    let ruling = |name: &str, view: &str, rule_key: bool| Reach {
        by: By::Rule(name.to_owned()),
        read: Box::new(move |key: &str| {
            (key == "view" || rule_key && key == "pin").then_some(Setting::Table)
        }),
        within: Some(By::View(view.to_owned())),
    };
    let ruled = need(
        permit(VIEWED),
        &empty,
        &[
            viewing("a"),
            ruling("same", "a", false),
            ruling("own", "a", true),
            ruling("other", "z", false),
        ],
    )
    .unwrap();
    assert_eq!(ruled.by, [By::Rule("own".to_owned())]);
    let twice = need(permit(When::All(&[DEPENDS, DEPENDS])), &empty, &[]).unwrap();
    assert_eq!(twice.depends, ["an organization"]);
}

#[test]
fn each_key_naming_a_secret_is_a_credential_by_its_dotted_path() {
    let table: toml::Table = toml::from_str(
        r#"
kind = "gitlab"
token = { secret = "READ" }
api = "https://forge.example"
write = { token = { secret = "WRITE" }, apply = true }
approve_bot = { token = { secret = 3 } }
"#,
    )
    .unwrap();
    assert_eq!(credentials(&table, ""), ["token", "write.token"]);
}

#[test]
fn a_rule_s_reach_sets_its_rule_and_its_view_and_reads_both() {
    let tables = Tables {
        views: toml::from_str("[board]\nsources = [\"app\"]\nconflicts = true\n").unwrap(),
        rules: toml::from_str("[flaky]\nview = \"board\"\nflaky = { rerun = true }\n").unwrap(),
        ..Tables::default()
    };
    let source = toml::Table::new();
    let reaches = watched(&tables, "app", &source);
    let rule = reaches
        .iter()
        .find(|reach| reach.by == By::Rule("flaky".to_owned()))
        .unwrap();
    for key in ["rule", "view"] {
        assert_eq!((rule.read)(key), Some(Setting::Table), "{key}");
    }
    assert_eq!(
        (rule.read)("view.conflicts"),
        Some(Setting::Text("true".to_owned()))
    );
    assert_eq!((rule.read)("rule.flaky"), Some(Setting::Table));
    assert_eq!((rule.read)("token"), None);
}
