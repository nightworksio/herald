use super::*;
use crate::Forge;

fn read(text: &str) -> Result<SourceOptions, toml::de::Error> {
    toml::from_str(&format!("repository = \"a/b\"\n{text}"))
}

#[test]
fn a_repository_answered_as_not_found_fails_the_poll_unless_the_source_waits_for_it() {
    let unsaid = read("").unwrap();
    assert_eq!(unsaid.missing(), Missing::Fail);
    assert_eq!(read("missing = \"fail\"").unwrap().missing(), Missing::Fail);
    let waits = read("missing = \"wait\"").unwrap();
    assert_eq!(waits.missing(), Missing::Wait);
    for forge in Forge::ALL {
        assert_eq!(waits.check(forge), Ok(()));
    }
    let unknown = read("missing = \"later\"").unwrap_err().to_string();
    assert!(unknown.contains("unknown variant"), "{unknown}");
}

#[test]
fn an_owner_source_takes_no_missing() {
    let owner = SourceOptions {
        owner: Some("lemonfiber".to_owned()),
        missing: Some(Missing::Wait),
        ..SourceOptions::default()
    };
    assert_eq!(owner.check(Forge::GitHub), Err(OWNED_MISSING.to_owned()));
    assert_eq!(
        SourceOptions {
            missing: None,
            ..owner
        }
        .check(Forge::GitHub),
        Ok(())
    );
}
