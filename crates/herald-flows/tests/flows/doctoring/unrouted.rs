//! Each kind the config declares that no route takes is named, as an app's
//! event of it is announced nowhere.

use super::*;

/// The config the server serves, its route `deployed` taking `kinds`, where
/// any, its route `elsewhere` taking `deploy` alone, and declaring `deploy`
/// and the private `incident`.
fn declaring(kinds: Option<&str>) -> Config {
    let taking = kinds.map_or_else(String::new, |kinds| format!("kinds = {kinds}\n"));
    loaded(
        &crate::serving::config_text()
            .replace(
                "id = \"deployed\"\nsources = [\"ci\"]\n",
                &format!("id = \"deployed\"\nsources = [\"ci\"]\n{taking}"),
            )
            .replace(
                "id = \"elsewhere\"\nsources = [\"ci\"]\n",
                "id = \"elsewhere\"\nsources = [\"ci\"]\nkinds = [\"deploy\"]\n",
            )
            .replace(
                "[apps.ci]",
                "[kinds.deploy]\ndescription = \"A deploy.\"\n[kinds.incident]\ndescription = \"An incident.\"\nprivate = true\n[apps.ci]",
            ),
    )
}

/// What doctor notes of the kinds no route takes in `config`.
fn unrouted(config: &Config) -> Vec<String> {
    on(config, &server(), &Here::default())
        .notes
        .into_iter()
        .filter(|note| note.starts_with("No route takes "))
        .collect()
}

#[test]
fn a_declared_kind_no_route_takes_is_named_and_one_a_route_takes_is_not() {
    assert_eq!(
        unrouted(&declaring(Some("[\"deploy\"]"))),
        [
            "No route takes incident events, which [kinds.incident] declares, so an app's event of the kind is answered 422 and announced nowhere; give a route that takes it, or remove the kind."
        ]
    );
    assert_eq!(
        unrouted(&declaring(Some("[\"deploy\", \"incident\"]"))),
        Vec::<String>::new()
    );
    assert_eq!(unrouted(&declaring(None)), Vec::<String>::new());
    assert_eq!(unrouted(&served()), Vec::<String>::new());
}
