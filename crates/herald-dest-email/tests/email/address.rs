use herald_dest_email::{Addresses, unparsed};
use lunarlight_mail::{
    Address, Kind, MOST_ADDRESS, MOST_LABEL, MOST_LOCAL, MOST_NAME, Mailbox, MessageId,
};

fn address(text: &str) -> Address {
    Address::parse(text).expect("an address")
}

fn spec(text: &str) -> Result<Address, Kind> {
    Address::parse(text).map_err(|error| error.reason())
}

fn spec_utf8(text: &str) -> Result<Address, Kind> {
    Address::parse_utf8(text).map_err(|error| error.reason())
}

fn mailbox(text: &str) -> Result<Mailbox, Kind> {
    Mailbox::parse(text).map_err(|error| error.reason())
}

fn named(name: Option<&str>, address: Address) -> Result<Mailbox, Kind> {
    Mailbox::new(name, address).map_err(|error| error.reason())
}

/// The mailbox the config reads from the JSON `text`.
fn configured(text: &str) -> Result<Mailbox, serde_json::Error> {
    serde_json::from_str::<Addresses>(text).map(|mut read| read.0.remove(0))
}

#[test]
fn a_mailbox_is_written_as_an_address_alone_or_with_its_name_quoted_or_not() {
    let plain = mailbox("herald@example.org").expect("an address");
    assert_eq!(plain.name(), None);
    assert_eq!(plain.address().local(), "herald");
    assert_eq!(plain.address().domain(), "example.org");
    assert_eq!(plain.address().to_string(), "herald@example.org");

    for text in [
        "Release notes <notes@example.org>",
        "  \"Release notes\"  <notes@example.org>  ",
        "\"  Release notes \" <notes@example.org>",
    ] {
        let named = mailbox(text).expect("a named address");
        assert_eq!(named.name(), Some("Release notes"), "{text}");
        assert_eq!(named.address(), &address("notes@example.org"));
    }
    for text in [
        "<notes@example.org>",
        " \"\" <notes@example.org>",
        "   <notes@example.org>",
    ] {
        assert_eq!(mailbox(text).expect("an address").name(), None, "{text}");
    }
    let unicode = mailbox("Zoë's bot ✨ <z@example.org>").expect("a named address");
    assert_eq!(unicode.name(), Some("Zoë's bot ✨"));
    assert_eq!(
        named(Some("   "), address("a@example.org"))
            .expect("no name")
            .name(),
        None
    );
}

#[test]
fn every_atom_character_and_the_longest_parts_are_taken() {
    let atoms = "!#$%&'*+-/=?^_`{|}~.Az09";
    assert_eq!(address(&format!("{atoms}@a-1.example")).local(), atoms);
    let local = "l".repeat(MOST_LOCAL);
    let label = "d".repeat(MOST_LABEL);
    assert_eq!(address(&format!("{local}@{label}")).local(), local);
    let last = "e".repeat(MOST_ADDRESS - MOST_LOCAL - 1 - 2 * (MOST_LABEL + 1));
    let longest = format!("{local}@{label}.{label}.{last}");
    assert_eq!(longest.len(), MOST_ADDRESS);
    assert_eq!(address(&longest).to_string(), longest);
    assert_eq!(address("a@localhost").domain(), "localhost");
}

#[test]
fn an_address_is_refused_for_what_it_holds_and_the_reason_repeats_none_of_it() {
    let cases: &[(&str, Kind)] = &[
        ("", Kind::Empty),
        ("no-at-sign", Kind::Unaddressed),
        ("a@b@example.org", Kind::BadLocal),
        (".a@example.org", Kind::BadLocal),
        ("a.@example.org", Kind::BadLocal),
        ("a..b@example.org", Kind::BadLocal),
        ("@example.org", Kind::BadLocal),
        ("\"quoted\"@example.org", Kind::BadLocal),
        ("a b@example.org", Kind::BadLocal),
        ("jö@example.org", Kind::BadLocal),
        ("a@", Kind::BadDomain),
        ("a@-example.org", Kind::BadDomain),
        ("a@example-.org", Kind::BadDomain),
        ("a@example..org", Kind::BadDomain),
        ("a@example.org.", Kind::BadDomain),
        ("a@exa_mple.org", Kind::BadDomain),
        ("a@[192.0.2.1]", Kind::BadDomain),
        ("a@exämple.org", Kind::BadDomain),
        ("a@example.org\r\n", Kind::BadDomain),
        ("a@example.org\r\nBcc: victim@example.org", Kind::BadLocal),
    ];
    for &(text, why) in cases {
        assert_eq!(spec(text), Err(why), "{text:?}");
    }
    let local = format!("{}@example.org", "l".repeat(MOST_LOCAL + 1));
    assert_eq!(spec(&local), Err(Kind::BadLocal));
    let wide = format!("a@{}.org", "d".repeat(MOST_LABEL + 1));
    assert_eq!(spec(&wide), Err(Kind::BadDomain));
    let label = "d".repeat(MOST_LABEL);
    let long = format!(
        "a@{label}.{label}.{label}.{}",
        "d".repeat(MOST_ADDRESS - 2 - 3 * (MOST_LABEL + 1) + 1)
    );
    assert_eq!(long.len(), MOST_ADDRESS + 1);
    assert_eq!(spec(&long), Err(Kind::TooLong));
}

#[test]
fn a_mailbox_is_refused_for_a_control_character_stray_brackets_or_a_name_it_cannot_show() {
    let cases: &[(&str, Kind)] = &[
        ("", Kind::Empty),
        ("   ", Kind::Empty),
        ("a@example.org\r\n", Kind::Control),
        ("Name\n <a@example.org>", Kind::Control),
        ("a@example.org\u{85}", Kind::Control),
        ("Name <a@example.org> after", Kind::Unaddressed),
        ("Name a@example.org", Kind::Unaddressed),
        ("a@example.org>", Kind::Unaddressed),
        ("<a@example.org", Kind::Unaddressed),
        ("a@example.org, b@example.org", Kind::Unaddressed),
        ("Name <a b@example.org>", Kind::BadLocal),
        ("\"Na\"me\" <a@example.org>", Kind::BadName),
        ("Na\\me <a@example.org>", Kind::BadName),
        ("Na<me <a@example.org>", Kind::BadName),
        ("Na>me <a@example.org>", Kind::BadName),
        ("Line\u{2028}break <a@example.org>", Kind::BadName),
        ("Para\u{2029}graph <a@example.org>", Kind::BadName),
        ("\" <a@example.org>", Kind::BadName),
    ];
    for &(text, why) in cases {
        assert_eq!(mailbox(text), Err(why), "{text:?}");
    }
    let at = address("a@example.org");
    assert_eq!(
        named(Some("x\r\nBcc: v@example.org"), at.clone()),
        Err(Kind::BadName)
    );
    assert_eq!(named(Some("tab\there"), at.clone()), Err(Kind::BadName));
    let longest = "n".repeat(MOST_NAME);
    assert_eq!(
        named(Some(&longest), at.clone()).expect("a name").name(),
        Some(longest.as_str())
    );
    let longer = "n".repeat(MOST_NAME + 1);
    assert_eq!(named(Some(&longer), at), Err(Kind::BadName));
}

#[test]
fn a_reason_names_what_herald_takes_and_never_the_text() {
    let label = "d".repeat(MOST_LABEL);
    let reasons = [
        (Mailbox::parse(""), "is empty"),
        (
            Mailbox::parse("a@example.org\n"),
            "holds a control character, such as a line break",
        ),
        (
            Mailbox::parse("x"),
            "is no address: write it as local@domain or as Name <local@domain>",
        ),
        (
            Mailbox::parse(".a@example.org"),
            "has a local part herald does not write: letters, digits and !#$%&'*+-/=?^_`{|}~ in runs joined by single dots, at most 64 bytes",
        ),
        (
            Mailbox::parse("a@"),
            "has a domain herald does not write: labels of ASCII letters, digits and hyphens joined by single dots, each at most 63 bytes and starting and ending with a letter or digit; write an international domain in its xn-- form",
        ),
        (
            Mailbox::parse(&format!(
                "a@{label}.{label}.{label}.{}",
                "d".repeat(MOST_ADDRESS - 2 - 3 * (MOST_LABEL + 1) + 1)
            )),
            "is longer than the 254 bytes an address holds",
        ),
        (
            Mailbox::parse("\" <a@example.org>"),
            "has a display name herald does not write: at most 256 bytes, with no control character, line separator, quote, backslash, < or >",
        ),
    ];
    for (read, said) in reasons {
        assert_eq!(unparsed(&read.expect_err("refused")), said);
    }
    let typed = format!("{}-{}", "typed", 7 * 6);
    let refused = configured(&serde_json::json!(format!("{typed} <x>")).to_string());
    let error = refused.expect_err("refused").to_string();
    assert!(error.starts_with("the address is no address"), "{error}");
    assert!(!error.contains(&typed), "{error}");
}

#[test]
fn a_config_writes_a_mailbox_as_one_string_described_by_its_schema() {
    let read = configured("\"Bot <bot@example.org>\"").expect("a mailbox");
    assert_eq!(read, mailbox("Bot <bot@example.org>").expect("a mailbox"));
    let listed = serde_json::to_value(schemars::schema_for!(Addresses)).expect("a schema");
    let schema = &listed["$defs"]["Mailbox"];
    assert_eq!(schema["type"], "string");
    assert_eq!(schema["minLength"], 3);
    assert_eq!(
        schema["description"],
        "An address, written local@domain or Name <local@domain>."
    );
}

#[test]
fn an_address_is_the_same_mailbox_in_any_case_of_its_domain_alone() {
    let address = address("Herald@Example.org");
    assert!(address.same(&spec("Herald@example.ORG").expect("an address")));
    assert!(!address.same(&spec("herald@example.org").expect("an address")));
    assert!(!address.same(&spec("Herald@example.net").expect("an address")));
}

#[test]
fn an_address_beyond_ascii_is_taken_only_as_smtputf8_writes_one() {
    for text in [
        "jörg@example.org",
        "日本@example.org",
        "ß.Ω@example.org",
        "a@example.org",
    ] {
        let address = spec_utf8(text).unwrap();
        assert_eq!(address.to_string(), text);
        assert_eq!(address.is_ascii(), text.is_ascii(), "{text}");
        let refused = spec(text);
        assert_eq!(refused.is_ok(), text.is_ascii(), "{text}");
    }
    assert_eq!(
        Mailbox::parse_utf8("Jörg <jörg@example.org>")
            .unwrap()
            .address()
            .local(),
        "jörg"
    );
    assert_eq!(mailbox("jörg@example.org"), Err(Kind::BadLocal));
    let hiding = [
        '\u{00ad}',
        '\u{061c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200d}',
        '\u{200f}',
        '\u{202a}',
        '\u{202e}',
        '\u{2060}',
        '\u{2064}',
        '\u{2066}',
        '\u{206f}',
        '\u{feff}',
        '\u{fff9}',
        '\u{fffb}',
        '\u{e0000}',
        '\u{e0041}',
        '\u{e007f}',
        '\u{a0}',
        '\u{3000}',
        '\u{85}',
        '\u{2028}',
    ];
    for character in hiding {
        let text = format!("a{character}b@example.org");
        assert_eq!(spec_utf8(&text), Err(Kind::BadLocal), "{character:?}");
    }
    for kept in ['\u{1f}', '\u{2010}', '\u{2070}', '\u{fffc}', '\u{e0080}'] {
        let text = format!("a{kept}b@example.org");
        assert_eq!(spec_utf8(&text).is_ok(), !kept.is_control(), "{kept:?}");
    }
    assert_eq!(
        spec_utf8(&format!("{}@example.org", "é".repeat(32))).map(|a| a.is_ascii()),
        Ok(false)
    );
    assert_eq!(
        spec_utf8(&format!("{}a@example.org", "é".repeat(32))),
        Err(Kind::BadLocal),
        "a local part is at most 64 bytes, not characters"
    );
    assert_eq!(spec_utf8("a@exämple.org"), Err(Kind::BadDomain));
    assert_eq!(spec_utf8("jö..rg@example.org"), Err(Kind::BadLocal));
}

#[test]
fn the_config_reads_an_address_beyond_ascii_and_leaves_its_refusal_to_the_load() {
    let read = configured("\"Jörg <jörg@example.org>\"").unwrap();
    assert!(!read.address().is_ascii());
    let refused = configured("\"a\u{200b}b@example.org\"").unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("the address has a local part"),
        "{refused}"
    );
}

#[test]
fn an_error_no_address_gives_is_said_as_lunarlight_says_it() {
    let error = MessageId::new("", "example.org").unwrap_err();
    assert_eq!(unparsed(&error), error.to_string());
}
