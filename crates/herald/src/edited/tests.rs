use super::*;

#[test]
fn a_text_that_is_no_toml_is_refused_as_lunarlight_says() {
    assert_eq!(
        read("[a").unwrap_err(),
        Toml::read("[a", Limits::default()).unwrap_err().to_string()
    );
}

#[test]
fn a_value_that_is_no_table_is_not_edited_as_one() {
    let file = read("a = 1\n[b]\nc = 2\n").unwrap();
    assert!(untabled(&file, &["a"]));
    assert!(!untabled(&file, &["b"]) && !untabled(&file, &["d"]));
    assert_eq!(
        tabled(&file, &["a"]).unwrap_err(),
        "a is not written as a table; edit it by hand"
    );
}

#[test]
fn tables_lists_and_secrets_are_written_as_herald_writes_them() {
    let mut file = read("").unwrap();
    put(
        &mut file,
        &["destinations", "chat"],
        &table([("kind", text("slack")), ("webhook", secret("HOOK"))]),
    )
    .unwrap();
    put(
        &mut file,
        &["destinations", "chat", "ids"],
        &listed(["a", "b"]),
    )
    .unwrap();
    assert_eq!(
        file.text(),
        "[destinations.chat]\nkind = \"slack\"\nwebhook = { secret = \"HOOK\" }\nids = [\"a\", \"b\"]\n"
    );
}

#[test]
fn a_value_is_read_through_tables_as_text_and_a_list_as_its_names() {
    let file = read("[a]\nb = \"c\"\nn = 3\nyes = true\nl = [\"x\", 2, \"y\"]\n").unwrap();
    let a = file.get(&["a"]);
    let a = a.as_ref();
    assert_eq!(was(a, &["b"]), Some("c".to_owned()));
    assert_eq!(was(a, &["n"]), Some("3".to_owned()));
    assert_eq!(was(a, &["yes"]), None);
    assert_eq!(was(a, &["b", "deeper"]), None);
    assert_eq!(was(a, &["absent"]), None);
    assert_eq!(at(None, &["b"]), None);
    assert_eq!(was_listed(a, &["l"]), ["x", "y"]);
    assert_eq!(was_listed(a, &["b"]), Vec::<String>::new());
}
