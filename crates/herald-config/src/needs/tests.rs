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
fn a_key_reads_as_its_text_its_toml_or_true_for_a_table_or_a_list() {
    let table = table();
    assert_eq!(read(&table, "pin").as_deref(), Some("markers"));
    assert_eq!(read(&table, "crosspost").as_deref(), Some("false"));
    assert_eq!(read(&table, "limit").as_deref(), Some("3"));
    assert_eq!(read(&table, "subscribe").as_deref(), Some("true"));
    assert_eq!(read(&table, "kinds").as_deref(), Some("true"));
    assert_eq!(read(&table, "interactions.via").as_deref(), Some("socket"));
    assert_eq!(read(&table, "interactions.app"), None);
    assert_eq!(read(&table, "pin.lookup"), None);
    assert_eq!(read(&table, "thread"), None);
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
