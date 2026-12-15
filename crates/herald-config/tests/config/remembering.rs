//! A source whose cursor remembers every identity it lists is refused where
//! the store keeps no cursor, or keeps records smaller than it may grow
//! (ADR-0042); one that remembers every identity a poll lists of items
//! told by identity alone is fitted to a small store's records (ADR-0128).

use herald_config::load;

fn text(store: &str, source: &str) -> String {
    format!(
        r#"version = 1

[store]
{store}

[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}

[sources.app]
kind = "oci"
registry = "https://registry.example"
{source}

[[routes]]
id = "releases"
sources = ["app"]
destination = "discord"
channel = "1566200000000000100"
template = "release"

[templates.release]
title = "{{{{ event.project }}}} {{{{ event.attributes.version }}}}"
body = "{{{{ event.body }}}}"
"#
    )
}

fn config(store: &str, source: &str) -> Result<(), String> {
    let text = text(store, source);
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map(|_| ())
    .map_err(|errors| errors.to_string())
}

const APP: &str = "repository = \"acme/app\"";

#[test]
fn a_store_keeping_records_of_any_size_keeps_an_oci_cursor() {
    assert_eq!(config("kind = \"sqlite\"", APP), Ok(()));
    assert_eq!(
        config(
            "kind = \"sqlite\"",
            "catalog = true\nmost_tags = 100000\nremembered = 100000"
        ),
        Ok(())
    );
}

#[test]
fn a_store_keeping_no_cursor_refuses_an_oci_source() {
    let refused = config("kind = \"markers\"", APP).unwrap_err();
    assert!(
            refused.contains("sources.app.most_tags: the markers store keeps no cursor, and this source remembers every identity it lists; give a store that keeps records, such as \"git-branch\""),
            "{refused}"
        );
}

#[test]
fn a_store_keeping_small_records_refuses_an_oci_source_whose_named_bound_outgrows_them() {
    let each = "registry.example/acme/app/".len() + 128 + 5;
    let fitting = (65_536 - 4_096) / each;
    let refused = config("kind = \"deno-kv\"", &format!("{APP}\nmost_tags = 10000")).unwrap_err();
    assert!(
            refused.contains(&format!(
                "sources.app.most_tags: the deno-kv store keeps at most 65536 bytes in a record, and this source's cursor may take {} remembering 10000 identities; make most_tags at most {fitting}, or give a store that keeps more",
                10_000 * each + 4_096
            )),
            "{refused}"
        );
    assert!(
        config(
            "kind = \"deno-kv\"",
            &format!("{APP}\nmost_tags = {fitting}")
        )
        .is_ok()
    );
    let remembered = config(
        "kind = \"deno-kv\"",
        &format!("{APP}\nmost_tags = 10\nremembered = {}", fitting + 1),
    )
    .unwrap_err();
    assert!(
        remembered.contains("sources.app.remembered: the deno-kv store keeps at most 65536 bytes"),
        "{remembered}"
    );
    let paged = config(
        "kind = \"deno-kv\"",
        &format!("{APP}\npage = {}", fitting + 1),
    )
    .unwrap_err();
    assert!(
            paged.contains(&format!("sources.app.most_tags: the deno-kv store keeps at most 65536 bytes in a record, and this source's cursor may take {} remembering 10000 identities", 10_000 * each + 4_096)),
            "{paged}"
        );
}

#[test]
fn an_oci_source_naming_no_bound_remembers_the_most_tags_its_store_s_records_hold() {
    let each = "registry.example/acme/app/".len() + 128 + 5;
    let fitted = |store: &str| {
        let text = text(store, APP);
        let config = load(
            "herald.toml",
            &text,
            &|_| Err(String::new()),
            &crate::common::kinds(),
        )
        .unwrap();
        let source = config.sources.values().next().unwrap();
        let Some(oci) = source.of::<herald_sources_registry::OciSource>() else {
            panic!("an oci source");
        };
        (
            oci.options.most_tags.map(std::num::NonZeroUsize::get),
            oci.fitted,
        )
    };
    assert_eq!(
        fitted("kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }"),
        (Some((1_000_000 - 4_096) / each), true)
    );
    assert_eq!(
        fitted("kind = \"deno-kv\""),
        (Some((65_536 - 4_096) / each), true)
    );
    assert_eq!(fitted("kind = \"sqlite\""), (None, false));
    assert_eq!(fitted("kind = \"d1\"\nbinding = \"DB\""), (None, false));
    let explicit = config(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
        &format!("{APP}\nmost_tags = 10000"),
    )
    .unwrap_err();
    assert!(
        explicit.contains(
            "sources.app.most_tags: the git-branch store keeps at most 1000000 bytes in a record"
        ),
        "{explicit}"
    );
}

#[test]
fn a_source_remembering_the_newest_few_is_kept_by_any_store() {
    let text = r#"version = 1

[store]
kind = "deno-kv"

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"

[[routes]]
id = "releases"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "release"

[templates.release]
title = "{{ event.project }}"
body = "{{ event.body }}"
"#;
    assert!(
        load(
            "herald.toml",
            text,
            &|_| Err(String::new()),
            &crate::common::kinds()
        )
        .is_ok()
    );
}

fn pulling(store: &str, source: &str) -> Result<(), String> {
    let text = format!(
        "version = 1\n[store]\n{store}\n[sources.up]\nkind = \"herald\"\nurl = \"https://herald.example/v1/feeds/releases\"\nkeys = [\"{}\"]\n{source}\n",
        herald_peers::multibase::ed25519_public(&[1; 32])
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map(|_| ())
    .map_err(|errors| errors.to_string())
}

#[test]
fn a_herald_source_s_cursor_counts_its_pages_and_tombstones_against_the_store() {
    let identity = "herald/".len() + 253 + 1 + 1024;
    let (each, tombstone) = (4 * identity + 1024 + 640, identity + 512);
    assert_eq!(pulling("kind = \"sqlite\"", ""), Ok(()));
    let branch = "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }";
    assert_eq!(pulling(branch, ""), Ok(()));
    let refused = pulling("kind = \"deno-kv\"", "").unwrap_err();
    assert!(
            refused.contains(&format!(
                "sources.up.pages: the deno-kv store keeps at most 65536 bytes in a record, and this source's cursor may take {} remembering 400 identities; lower tombstones or peer_share, or give a store that keeps more",
                400 * each + 2000 * tombstone + 4096
            )),
            "{refused}"
        );
    let named = pulling(branch, "peer_share = 1000").unwrap_err();
    assert!(
        named.contains("sources.up.pages: the git-branch store keeps at most 1000000 bytes"),
        "{named}"
    );
    let paged = pulling(branch, "tombstones = 50\npeer_share = 50").unwrap_err();
    assert!(
        paged.contains("; make pages at most 1, or lower tombstones or peer_share, or give"),
        "{paged}"
    );
    assert_eq!(
        pulling(branch, "pages = 1\ntombstones = 100\npeer_share = 100"),
        Ok(())
    );
}

fn forge(store: &str, source: &str) -> Result<herald_config::Config, String> {
    let text = format!(
        "version = 1\n[store]\n{store}\n[destinations.discord]\nkind = \"discord\"\ntoken = {{ secret = \"HERALD_DISCORD_TOKEN\" }}\n[sources.gate]\nkind = \"gitlab\"\nrepository = \"g/r\"\nsignals = [\"release\", \"package\"]\npackage_types = [\"container\"]\n{source}\n[[routes]]\nid = \"releases\"\nsources = [\"gate\"]\ndestination = \"discord\"\nchannel = \"1566200000000000100\"\ntemplate = \"release\"\n[templates.release]\ntitle = \"{{{{ event.project }}}}\"\nbody = \"{{{{ event.body }}}}\"\n"
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map_err(|errors| errors.to_string())
}

#[test]
fn a_forge_source_listing_image_tags_is_fitted_to_a_small_store_unless_it_names_the_bound() {
    let config = forge("kind = \"deno-kv\"", "").unwrap();
    let source = config.sources.values().next().unwrap();
    let Some(gate) = source.of::<herald_sources_forge::ForgeSource>() else {
        panic!("a forge source");
    };
    assert_eq!(gate.fitted, Some(&["pages", "most_packages"][..]));
    let reading = gate.options.reading(gate.forge);
    assert_eq!(gate.options.pages.map(std::num::NonZeroUsize::get), Some(1));
    assert_eq!(reading.remembered, reading.listed);
    assert!(source.remembers(0).unwrap().fits(65_536));
    let roomy = forge("kind = \"sqlite\"", "").unwrap();
    let source = roomy.sources.values().next().unwrap();
    let gate = source.of::<herald_sources_forge::ForgeSource>().unwrap();
    assert_eq!(gate.fitted, None);
    assert_eq!(gate.options.reading(gate.forge).remembered, 4 * 30 + 1000);
    let named = forge("kind = \"deno-kv\"", "most_packages = 1000").unwrap_err();
    assert!(
        named.contains(
            "sources.gate.remembered: the deno-kv store keeps at most 65536 bytes in a record"
        ),
        "{named}"
    );
    assert!(forge("kind = \"markers\"", "").is_ok());
}
