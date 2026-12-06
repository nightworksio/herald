//! `herald.toml` read whole, and every mistake in it named by line, column,
//! key and fix.

use herald_config::{ConfiguredStore, load, schema};
use herald_core::{Kind, Pattern, Pinning, Prereleases, VersionPattern, Versions};
use herald_sources_forge::Forge;

const EXAMPLE: &str = r#"#:schema https://raw.githubusercontent.com/nightworksio/herald/main/herald.schema.json
version = 1

[store]
kind = "git-branch"
key = { secret = "HERALD_STORE_KEY" }

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.php-mutation-gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"

[[routes]]
id = "php-mutation-gate-releases"
sources = ["php-mutation-gate"]
kinds = ["release"]
destination = "discord"
channel = "1566184281406177531"
template = "package-release"
crosspost = true
thread = { name = "{{ event.project }} {{ event.attributes.version }}", archive_after = "14d" }
mentions = { roles = ["<the php-mutation-gate role's id>"] }

[templates.package-release]
title = "📦 {{ event.project }} {{ event.attributes.version }}{% if event.attributes.prerelease %} · pre-release{% endif %}"
body = "{{ event.body }}"
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn errors(text: &str) -> String {
    load("herald.toml", text, &nothing, &crate::common::kinds())
        .unwrap_err()
        .to_string()
}

#[test]
fn the_documented_example_loads() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.store,
        ConfiguredStore::new(herald_store_git_branch::StoreOptions {
            repository: None,
            branch: None,
            token: None,
            api: None,
            key: herald_core::SecretRef {
                secret: "HERALD_STORE_KEY".to_owned()
            },
        })
    );
    assert_eq!(config.marker_key, None);
    assert!(
        config
            .destinations
            .values()
            .next()
            .and_then(|destination| destination.of::<herald_dest_discord::DestinationOptions>())
            .is_some_and(|options| options.token.is_some())
    );
    assert_eq!(
        config
            .destinations
            .values()
            .next()
            .map(|destination| destination.kind()),
        Some("discord")
    );
    assert!(
        config
            .sources
            .values()
            .next()
            .and_then(|source| source.of::<herald_sources_forge::ForgeSource>())
            .is_some_and(|forged| forged.forge == Forge::GitHub
                && forged.options.repository.as_deref() == Some("nightworksio/php-mutation-gate"))
    );
    let route = &config.routes[0];
    assert_eq!(route.route.id.as_str(), "php-mutation-gate-releases");
    assert_eq!(route.route.filter.kinds, [Kind::RELEASE]);
    assert_eq!(route.route.filter.prereleases, Prereleases::Include);
    assert!(route.route.delivery.crosspost);
    assert_eq!(route.route.delivery.pin, None);
    let thread = route.route.delivery.thread.as_ref().unwrap();
    assert_eq!(thread.archive_after.unwrap().as_secs(), 1_209_600);
    assert_eq!(thread.lock_after, None);
    assert_eq!(route.route.delivery.mentions.roles.len(), 1);
    assert!(
        route
            .options
            .of::<herald_dest_discord::RouteOptions>()
            .is_some_and(|options| options.channel.as_deref() == Some("1566184281406177531"))
    );
    assert!(config.apps.is_empty());
    assert_eq!(config.schedule.poll, None);
}

#[test]
fn every_section_reads_into_its_type() {
    let text = format!(
        "{EXAMPLE}\n[markers]\nkey = {{ secret = \"HERALD_MARKER_SECRET\" }}\n\n[schedule]\npoll = \"15m\"\nhousekeep = \"1h\"\n\n[templates.from-file]\ntitle = \"{{{{ event.title }}}}\"\nfile = \"templates/body.md.j2\"\n"
    );
    let read = |file: &str| {
        assert_eq!(file, "templates/body.md.j2");
        Ok("{{ event.body }}".to_owned())
    };
    let config = load("herald.toml", &text, &read, &crate::common::kinds()).unwrap();
    assert_eq!(config.marker_key.unwrap().secret, "HERALD_MARKER_SECRET");
    assert_eq!(config.schedule.poll.unwrap().as_secs(), 900);
    assert_eq!(config.schedule.housekeep.unwrap().as_secs(), 3_600);
}

#[test]
fn a_name_that_resolves_to_nothing_names_what_there_is() {
    let text = EXAMPLE.replace(
        "destination = \"discord\"",
        "destination = \"announcements\"",
    );
    assert_eq!(
        errors(&text),
        "herald.toml:20:15 routes[0].destination: no destination is named \"announcements\"; the destinations are \"discord\""
    );
    let text = EXAMPLE
        .replace(
            "sources = [\"php-mutation-gate\"]",
            "sources = [\"herald\"]",
        )
        .replace("template = \"package-release\"", "template = \"other\"");
    assert_eq!(
        errors(&text),
        "herald.toml:18:12 routes[0].sources: no source, app, report or rule is named \"herald\"; the sources, apps, reports and rules are \"php-mutation-gate\"\nherald.toml:22:12 routes[0].template: no template is named \"other\"; the templates are \"herald:alert\", \"herald:deployment\", \"herald:dequeued\", \"herald:feed-entry\", \"herald:issue\", \"herald:message\", \"herald:milestone\", \"herald:nudge\", \"herald:package-version\", \"herald:pull-request\", \"herald:queue\", \"herald:readiness\", \"herald:recalled\", \"herald:release\", \"herald:report\", \"herald:rerun\", \"herald:run\", \"package-release\""
    );
}

#[test]
fn a_plain_string_where_a_secret_belongs_is_refused_without_repeating_it() {
    let text = EXAMPLE.replace(
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }",
        "token = \"a-token-written-plainly\"",
    );
    let error = errors(&text);
    assert!(error.starts_with("herald.toml:10:9 destinations.discord.token: a secret is written as { secret = \"NAME\" }"), "{error}");
    assert!(!error.contains("written-plainly"), "{error}");
}

#[test]
fn every_mistake_is_reported_in_one_pass_in_file_order() {
    let text = "version = 2\nunknown = 1\n[store]\nkind = \"nowhere\"\n[destinations.d]\nkind = \"discord\"\n[sources.s]\nkind = \"bitbucket\"\n";
    assert_eq!(
            errors(text),
            [
                "herald.toml:1:11 version: this herald reads version 1 of the config; write version = 1",
                "herald.toml:2:1 unknown: herald.toml has no key \"unknown\"; the keys are \"version\", \"files\", \"presets\", \"kinds\", \"store\", \"layers\", \"markers\", \"destinations\", \"sources\", \"routes\", \"templates\", \"apps\", \"github_apps\", \"views\", \"merge_queues\", \"reports\", \"rules\", \"boards\", \"models\", \"tasks\", \"teams\", \"people\", \"schedule\", \"server\", \"federation\", \"peers\", \"http\", \"render\", \"announce\", \"run\", \"doctor\", \"cli\", \"status\", \"log\"",
                "herald.toml:4:8 store.kind: there is no kind \"nowhere\"; the kinds are \"sqlite\", \"postgres\", \"d1\", \"durable-object\", \"deno-kv\", \"fastly-kv\", \"dynamodb\", \"git-branch\", \"forgejo-branch\", \"gitlab-branch\", \"markers\", \"actions-cache\", \"repo-variables\"",
                "herald.toml:5:1 destinations.d: a Discord destination needs a token or a webhook; give one",
                "herald.toml:8:8 sources.s.kind: there is no kind \"bitbucket\"; the kinds are \"github\", \"gitlab\", \"forgejo\", \"ghcr\", \"packagist\", \"crates-io\", \"npm\", \"docker-hub\", \"pypi\", \"oci\", \"feed\", \"herald\"",
            ]
            .join("\n")
        );
}

#[test]
fn a_missing_version_or_store_and_broken_toml_are_named() {
    let error = errors("routes = 1\n[destinations]\nd = 3\n[x\n");
    assert!(
        error.contains("herald.toml:1:1 version: give the config's version: version = 1"),
        "{error}"
    );
    assert!(
        error.contains("herald.toml:1:1 store: choose a store"),
        "{error}"
    );
    assert!(
        error.contains("routes: routes are an array of tables"),
        "{error}"
    );
    assert!(
        error.contains("destinations.d: destinations.d is a table"),
        "{error}"
    );
    assert!(error.contains("herald.toml:4:"), "{error}");
}

#[test]
fn every_secret_the_config_names_is_listed_once() {
    let text = EXAMPLE
            .replace(
                "kind = \"git-branch\"",
                "kind = \"git-branch\"\ntoken = { secret = \"STATE_TOKEN\" }",
            )
            .replace(
                "repository = \"nightworksio/php-mutation-gate\"",
                "repository = \"nightworksio/php-mutation-gate\"\ntoken = { secret = \"HERALD_DISCORD_TOKEN\" }",
            );
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .unwrap();
    let secrets: Vec<&str> = config.secrets().into_iter().collect();
    assert_eq!(
        secrets,
        ["HERALD_DISCORD_TOKEN", "HERALD_STORE_KEY", "STATE_TOKEN"]
    );
    let variables = EXAMPLE.replace(
        "kind = \"git-branch\"",
        "kind = \"repo-variables\"\ntoken = { secret = \"VARIABLES_TOKEN\" }",
    );
    let keyed = format!("{variables}\n[markers]\nkey = {{ secret = \"HERALD_MARKER_SECRET\" }}\n");
    let config = load(
        "herald.toml",
        &keyed,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .unwrap();
    assert!(config.secrets().contains("VARIABLES_TOKEN"));
    assert!(config.secrets().contains("HERALD_MARKER_SECRET"));
    let marked = EXAMPLE.replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
        "kind = \"markers\"",
    );
    let config = load(
        "herald.toml",
        &marked,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(config.secrets().len(), 1);
}

#[test]
fn every_store_kind_loads_as_itself() {
    for kind in crate::common::kinds().store_kinds() {
        let options = match kind {
            "repo-variables" | "gitlab-branch" => {
                "\ntoken = { secret = \"HERALD_STATE_TOKEN\" }\nkey = { secret = \"HERALD_STORE_KEY\" }"
            }
            "git-branch" | "forgejo-branch" | "actions-cache" => {
                "\nkey = { secret = \"HERALD_STORE_KEY\" }"
            }
            "postgres" => "\nurl = { secret = \"HERALD_POSTGRES_URL\" }",
            _ => "",
        };
        let text = EXAMPLE.replace(
            "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
            &format!("kind = \"{kind}\"{options}"),
        );
        let config = load(
            "herald.toml",
            &text,
            &|_| Err(String::new()),
            &crate::common::kinds(),
        )
        .unwrap();
        assert_eq!(config.store.kind(), kind);
    }
}

#[test]
fn every_source_kind_loads_as_itself() {
    for kind in crate::common::kinds().source_kinds() {
        let forge = ["github", "gitlab", "forgejo"].contains(&kind);
        let mut text = EXAMPLE.replace("kind = \"github\"", &format!("kind = \"{kind}\""));
        if kind == "feed" {
            text = text
                .replace(
                    "repository = \"nightworksio/php-mutation-gate\"",
                    "url = \"https://blog.example/feed.xml\"",
                )
                .replace("kinds = [\"release\"]", "kinds = [\"feed-entry\"]")
                .replace("{{ event.attributes.version }}", "{{ event.title }}");
        } else if kind == "ghcr" {
            text = text
                .replace(
                    "repository = \"nightworksio/php-mutation-gate\"",
                    "owner = \"nightworksio\"\ntoken = { secret = \"GITHUB_TOKEN\" }",
                )
                .replace("kinds = [\"release\"]", "kinds = [\"package-version\"]");
        } else if kind == "oci" {
            text = text
                    .replace(
                        "repository = \"nightworksio/php-mutation-gate\"",
                        "registry = \"https://ghcr.io\"\nrepository = \"nightworksio/php-mutation-gate\"",
                    )
                    .replace("kinds = [\"release\"]", "kinds = [\"package-version\"]");
        } else if kind == "herald" {
            text = text.replace(
                    "repository = \"nightworksio/php-mutation-gate\"",
                    &format!(
                        "url = \"https://herald.example.net/herald/v1/feeds/releases\"\nkeys = [\"{}\"]",
                        herald_peers::multibase::ed25519_public(&[7; 32])
                    ),
                );
        } else if !forge {
            let package = match kind {
                "crates-io" => "herald",
                "npm" => "@nightworksio/herald",
                "docker-hub" => "library/caddy",
                "pypi" => "python-dateutil",
                _ => "nightworksio/php-mutation-gate",
            };
            text = text
                .replace(
                    "repository = \"nightworksio/php-mutation-gate\"",
                    &format!("package = \"{package}\""),
                )
                .replace("kinds = [\"release\"]", "kinds = [\"package-version\"]");
        }
        let config = load(
            "herald.toml",
            &text,
            &|_| Err(String::new()),
            &crate::common::kinds(),
        )
        .unwrap();
        let source = config.sources.values().next().unwrap();
        assert_eq!(source.kind(), kind);
        assert!(config.secrets().contains("HERALD_DISCORD_TOKEN"));
        let made = match kind {
            "feed" => vec![Kind::FEED_ENTRY],
            "herald" => Vec::new(),
            _ if forge => vec![Kind::RELEASE],
            _ => vec![Kind::PACKAGE_VERSION],
        };
        assert_eq!(source.kinds(), made);
        assert_eq!(source.any_kind(), kind == "herald");
    }
}

#[test]
fn a_route_s_versions_pattern_is_read_and_refused_where_its_kinds_carry_none() {
    let text = EXAMPLE.replace(
        "kinds = [\"release\"]",
        "kinds = [\"release\"]\nversions = \"v*.*.*\"",
    );
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.routes[0].route.filter.versions,
        Some(Versions::glob("v*.*.*"))
    );
    let unannounced = text.replace("kinds = [\"release\"]", "kinds = [\"release\", \"run\"]");
    let refused = errors(&unannounced);
    assert!(
            refused.contains("routes[0].kinds[1]: no source the route names announces a \"run\" event, so the route takes none; have \"php-mutation-gate\" announce it, such as through its signals, or remove it"),
            "{refused}"
        );
    let feeds = unannounced.replace(
        "repository = \"nightworksio/php-mutation-gate\"\n",
        "repository = \"nightworksio/php-mutation-gate\"\nsignals = [\"release\", \"run\"]\n",
    );
    let refused = errors(&feeds);
    assert!(
            refused.starts_with("herald.toml:21:12 routes[0].versions: \"run\" events carry no version, so a route with versions takes none of them"),
            "{refused}"
        );
    let unplaced = errors(&feeds.replace("channel = \"1566184281406177531\"\n", ""));
    assert!(
        unplaced.contains("routes[0]: a Discord bot posts to a channel"),
        "{unplaced}"
    );
    assert!(!unplaced.contains("routes[0].versions"), "{unplaced}");
}

#[test]
fn a_route_s_versions_take_a_glob_or_a_regex_less_what_not_names_and_are_checked_as_they_load() {
    let versions = |written: &str| {
        EXAMPLE.replace(
            "kinds = [\"release\"]",
            &format!("kinds = [\"release\"]\nversions = {written}"),
        )
    };
    let taken = |written: &str| {
        load(
            "herald.toml",
            &versions(written),
            &nothing,
            &crate::common::kinds(),
        )
        .unwrap()
        .routes[0]
            .route
            .filter
            .versions
            .clone()
            .unwrap()
    };
    let chosen = taken(r#"{ regex = '\d+\.\d+\.\d+', not = "*-*" }"#);
    assert_eq!(
        chosen.taken,
        [VersionPattern::regex(r"\d+\.\d+\.\d+").unwrap()]
    );
    assert_eq!(chosen.not, [VersionPattern::Glob(Pattern::new("*-*"))]);
    assert!(chosen.takes("2.8.4") && !chosen.takes("2.8.4-alpine") && !chosen.takes("v2.8.4"));
    let left_out = taken(r#"{ not = { regex = "latest|.*-alpine" } }"#);
    assert_eq!(left_out.taken, []);
    assert!(left_out.takes("2.8") && !left_out.takes("latest"));
    assert_eq!(taken(r#"{ glob = "v*" }"#), Versions::glob("v*"));
    for (written, said) in [
        (
            r#"{ glob = "*", regex = ".*" }"#,
            "routes[0].versions.regex: glob and regex both choose versions; give one of them",
        ),
        (
            r#"{ regex = "(1" }"#,
            "routes[0].versions.regex: \"(1\" takes no versions, as it is no regular expression herald reads: ",
        ),
        (
            r#"{ not = { regex = "(1" } }"#,
            "routes[0].versions.not.regex: \"(1\" takes no versions, as it is no regular expression herald reads: ",
        ),
        (
            r#"{ glob = "*", not = { glob = "a", not = "b" } }"#,
            "routes[0].versions.not.not: a not holds no not of its own; write what it never takes beside it",
        ),
        (
            r#"{ glob = "*", not = {} }"#,
            "routes[0].versions.not: not names no versions, so it would leave out none; give glob or regex, or remove it",
        ),
        (
            "{}",
            "routes[0].versions: versions names none, so it would take every version; give glob, regex or not, or remove versions",
        ),
    ] {
        let refused = errors(&versions(written));
        assert!(refused.contains(said), "{written}: {refused}");
    }
    let unknown = errors(&versions(r#"{ pattern = "*" }"#));
    assert!(unknown.contains("routes[0]"), "{unknown}");
}

#[test]
fn a_source_naming_what_would_move_its_path_is_refused() {
    let source = |kind: &str, options: &str| {
        EXAMPLE
            .replace("kind = \"github\"", &format!("kind = \"{kind}\""))
            .replace("repository = \"nightworksio/php-mutation-gate\"", options)
    };
    for (kind, options, said) in [
        (
            "github",
            "repository = \"a/../b\"",
            "\"a/../b\" is not a repository; give it as owner/name",
        ),
        (
            "forgejo",
            "repository = \"a/b?x=1\"",
            "\"a/b?x=1\" is not a repository",
        ),
        (
            "gitlab",
            "repository = \"group\"",
            "\"group\" is not a repository; give it as the project's full path",
        ),
        (
            "github",
            "repository = \"a/b\"\napi = \"ftp://forge.example\"",
            "\"ftp://forge.example\" is not a web address",
        ),
        (
            "crates-io",
            "package = \"a/b\"",
            "\"a/b\" is not a package; give it as the crate's name",
        ),
        ("npm", "package = \"@scope\"", "\"@scope\" is not a package"),
        (
            "packagist",
            "package = \"a/b\"\napi = \"repo.example\"",
            "\"repo.example\" is not a web address",
        ),
        (
            "feed",
            "url = \"file:///etc/passwd\"",
            "\"file:///etc/passwd\" is not a web address",
        ),
    ] {
        let refused = errors(&source(kind, options));
        assert!(
            refused.contains(&format!("sources.php-mutation-gate: {said}")),
            "{kind}: {refused}"
        );
    }
    let gitlab = source("gitlab", "repository = \"group/sub/name\"");
    assert!(
        load(
            "herald.toml",
            &gitlab,
            &|_| Err(String::new()),
            &crate::common::kinds()
        )
        .is_ok()
    );
}

#[test]
fn a_discord_route_names_its_channel_by_id() {
    for channel in ["#releases", "100", "1566184281406177531/../1"] {
        let named = EXAMPLE.replace("1566184281406177531", channel);
        assert!(
                errors(&named).contains(&format!("routes[0]: \"{channel}\" is not a channel id; give the channel's id, 17 to 20 digits")),
                "{channel}: {}",
                errors(&named)
            );
    }
}

#[test]
fn only_npm_takes_a_token_among_the_registries() {
    let registry = |kind: &str| {
        EXAMPLE
            .replace("kind = \"github\"", &format!("kind = \"{kind}\""))
            .replace(
                "repository = \"nightworksio/php-mutation-gate\"",
                "package = \"@nightworksio/herald\"\ntoken = { secret = \"REGISTRY_TOKEN\" }\nvisibility = \"public\"",
            )
            .replace("kinds = [\"release\"]", "kinds = [\"package-version\"]")
    };
    let config = load(
        "herald.toml",
        &registry("npm"),
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .unwrap();
    assert!(config.secrets().contains("REGISTRY_TOKEN"));
    let refused = errors(&registry("crates-io"));
    assert!(
            refused.starts_with("herald.toml:12:1 sources.php-mutation-gate.token: the registry \"crates-io\" takes no token; remove token\n"),
            "{refused}"
        );
}

#[test]
fn an_option_its_destination_lacks_is_an_error_not_a_no_op() {
    let text = EXAMPLE
            .replace("token = { secret = \"HERALD_DISCORD_TOKEN\" }", "webhook = { secret = \"HERALD_DISCORD_WEBHOOK\" }")
            .replace("crosspost = true", "crosspost = true\npin = \"markers\"\nmentions = { roles = [\"1\"], subscribers = true }\nchannel_id = \"2\"")
            .replace("mentions = { roles = [\"<the php-mutation-gate role's id>\"] }\n", "");
    let error = errors(&text);
    assert!(
            error.contains(
                "routes[0].channel_id: unknown field `channel_id`, expected one of `channel`, `forum`, `subscribe`"
            ),
            "{error}"
        );
    let text = text.replace("channel_id = \"2\"\n", "");
    let error = errors(&text);
    for key in [
        "crosspost",
        "pin",
        "mentions.subscribers",
        "thread",
        "thread.archive_after",
    ] {
        assert!(
            error.contains(&format!(
                "routes[0].{key}: the destination \"discord\" cannot do this as it is reached"
            )),
            "{key}: {error}"
        );
    }
    assert!(!error.contains("mentions.roles"), "{error}");
    for (key, remedy) in [
        ("crosspost", "or reach it with a bot token"),
        ("pin", "or reach it with a bot token"),
        ("thread", "or reach it with a bot token"),
        ("mentions.subscribers", "as Discord has no way to do it"),
    ] {
        assert!(
                error.contains(&format!("routes[0].{key}: the destination \"discord\" cannot do this as it is reached; remove {key}, {remedy}")),
                "{key}: {error}"
            );
    }
    let forum = text
        .replace("crosspost = true\npin = \"markers\"\n", "forum = true\n")
        .replace("mentions = { roles = [\"1\"], subscribers = true }\n", "")
        .replace("archive_after = \"14d\"", "lock_after = \"14d\"");
    let error = errors(&forum);
    assert!(!error.contains("routes[0].thread:"), "{error}");
    assert!(
            error.contains("routes[0].thread.lock_after: the destination \"discord\" cannot do this as it is reached"),
            "{error}"
        );
    let unchannelled = EXAMPLE.replace("channel = \"1566184281406177531\"\n", "");
    assert!(errors(&unchannelled).contains("routes[0]: a Discord bot posts to a channel"));
}

#[test]
fn a_template_that_does_not_compile_or_render_or_fit_is_found_at_load() {
    let broken = EXAMPLE.replace("body = \"{{ event.body }}\"", "body = \"{{ event.body \"");
    let error = errors(&broken);
    assert!(
        error.starts_with(
            "herald.toml:29:8 templates.package-release.body: the template does not compile:"
        ),
        "{error}"
    );
    let undefined = EXAMPLE.replace(
        "body = \"{{ event.body }}\"",
        "body = \"{{ event.release_notes }}\"",
    );
    let error = errors(&undefined);
    assert!(error.starts_with("herald.toml:29:8 templates.package-release.body: it does not render a sample release event:"), "{error}");
    let long = EXAMPLE.replace("title = \"📦", &format!("title = \"{}", "x".repeat(300)));
    let error = errors(&long);
    assert!(
        error.contains("templates.package-release.title: it renders 3"),
        "{error}"
    );
    assert!(
        error.contains("over the destination's 256; shorten it"),
        "{error}"
    );
    let title = |length: usize| {
        EXAMPLE.replace(
                "title = \"📦 {{ event.project }} {{ event.attributes.version }}{% if event.attributes.prerelease %} · pre-release{% endif %}\"",
                &format!("title = \"{}\"", "x".repeat(length)),
            )
    };
    assert!(
        load(
            "herald.toml",
            &title(256),
            &nothing,
            &crate::common::kinds()
        )
        .is_ok()
    );
    assert!(errors(&title(257)).contains("it renders 257 characters"));
    let thread = EXAMPLE.replace(
        "{{ event.project }} {{ event.attributes.version }}\", archive_after",
        "{{ event.nope }}\", archive_after",
    );
    assert!(errors(&thread).contains("routes[0].thread.name: it does not render"));
}

#[test]
fn a_template_needs_one_body_and_a_readable_file() {
    let both = EXAMPLE.replace(
        "body = \"{{ event.body }}\"",
        "body = \"x\"\nfile = \"b.md\"",
    );
    assert!(errors(&both).contains("templates.package-release: give its body or a file, not both"));
    let neither = EXAMPLE.replace("body = \"{{ event.body }}\"\n", "");
    assert!(errors(&neither).contains("templates.package-release: give its body"));
    let missing = EXAMPLE.replace("body = \"{{ event.body }}\"", "file = \"b.md\"");
    assert!(
        errors(&missing)
            .contains("templates.package-release.file: b.md could not be read: no file")
    );
}

#[test]
fn two_routes_with_one_id_are_refused() {
    let twice = format!(
        "{EXAMPLE}\n{}",
        &EXAMPLE[EXAMPLE.find("[[routes]]").unwrap()..EXAMPLE.find("[templates").unwrap()]
    );
    assert!(
        errors(&twice)
            .contains("routes[1].id: another route has the id \"php-mutation-gate-releases\"")
    );
}

#[test]
fn a_kind_that_is_not_a_string_or_absent_and_a_section_that_is_not_a_table_say_so() {
    let error = errors(
        "version = 1\nstore = 3\n[sources.s]\nkind = 1\n[destinations.d]\ntoken = { secret = \"T\" }\n[markers]\nkey = 1\n",
    );
    assert!(
        error.contains("store: store is a table; write [store]"),
        "{error}"
    );
    assert!(
        error.contains("sources.s.kind: a kind is a string"),
        "{error}"
    );
    assert!(
        error.contains("destinations.d: give its kind: kind = one of \"discord\""),
        "{error}"
    );
    assert!(
        error.contains("markers.key: a secret is written as"),
        "{error}"
    );
    let extra = EXAMPLE.replace(
        "kind = \"git-branch\"",
        "kind = \"git-branch\"\nbranch_name = \"x\"",
    );
    assert!(errors(&extra).contains("store.branch_name: unknown field `branch_name`"));
    let stray = EXAMPLE.replace(
        "kind = \"git-branch\"",
        "kind = \"markers\"\nbranch = \"x\"",
    );
    assert!(errors(&stray).contains("store.branch: unknown field `branch`"));
    let markers = EXAMPLE.replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
        "kind = \"markers\"",
    );
    assert_eq!(
        load("herald.toml", &markers, &nothing, &crate::common::kinds())
            .unwrap()
            .store,
        ConfiguredStore::new(herald_store_markers::MarkersOptions {})
    );
    let pinned = EXAMPLE.replace("crosspost = true", "crosspost = true\npin = \"store\"");
    assert_eq!(
        load("herald.toml", &pinned, &nothing, &crate::common::kinds())
            .unwrap()
            .routes[0]
            .route
            .delivery
            .pin,
        Some(Pinning::Store)
    );
}

#[test]
fn a_mistake_inside_a_section_is_named_by_its_key_path() {
    let text = EXAMPLE
        .replace(
            "kinds = [\"release\"]",
            "kinds = [\"release\", \"tweet\", \"Tweet\"]",
        )
        .replace("archive_after = \"14d\"", "archive_after = \"14y\"");
    let error = errors(&text);
    assert!(
            error.contains("routes[0].kinds: \"Tweet\" is not a kind; name it in lowercase letters and digits, words joined by '-'"),
            "{error}"
        );
    let unknown =
        errors(&EXAMPLE.replace("kinds = [\"release\"]", "kinds = [\"release\", \"tweet\"]"));
    assert!(
            unknown.contains("routes[0].kinds[1]: there is no kind \"tweet\"; the kinds are \"release\", \"package-version\", \"feed-entry\", \"message\", \"run\", \"alert\", \"pull-request\", \"issue\", \"milestone\", \"deployment\", \"report\", \"nudge\", \"rerun\", \"dequeued\", \"readiness\", or declare it under [kinds.tweet]"),
            "{unknown}"
        );
    assert!(error.contains("routes[0].thread.archive_after: invalid value: string \"14y\", expected a length of time such as \"250ms\", \"30s\""), "{error}");
    let unnamed = EXAMPLE.replace(
            "thread = { name = \"{{ event.project }} {{ event.attributes.version }}\", archive_after = \"14d\" }",
            "thread = { archive_after = \"14d\" }",
        );
    assert!(errors(&unnamed).contains("routes[0].thread: missing field `name`"));
    let listed = EXAMPLE.replace(
            "thread = { name = \"{{ event.project }} {{ event.attributes.version }}\", archive_after = \"14d\" }",
            "thread = [\"a\"]",
        );
    let error = errors(&listed);
    assert!(
        error.contains("routes[0].thread: invalid length 1, expected struct Thread"),
        "{error}"
    );
    assert!(
        errors(&EXAMPLE.replace("version = 1", "version = \"1\""))
            .contains("version: invalid type: string")
    );
    let untemplated = EXAMPLE.replace("template = \"package-release\"\n", "");
    let config = load(
        "herald.toml",
        &untemplated,
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(
        config.routes[0]
            .route
            .rendering
            .as_ref()
            .and_then(|rendering| rendering.of(&Kind::RELEASE))
            .map(herald_core::TemplateName::as_str),
        Some("herald:release")
    );
}

#[test]
fn a_route_without_kinds_is_dry_rendered_with_its_sources_kinds() {
    let text = EXAMPLE.replace("kinds = [\"release\"]\n", "").replace(
        "body = \"{{ event.body }}\"",
        "body = \"{{ event.attributes.version | upper }}\"",
    );
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.routes[0].route.filter.kinds, Vec::<Kind>::new());
    assert_eq!(
        config.sources.values().next().unwrap().kinds(),
        [Kind::RELEASE]
    );
}

#[test]
fn a_section_of_the_wrong_shape_or_with_a_stray_key_is_named() {
    let text = format!(
        "{EXAMPLE}\n[apps.ci]\ntoken = \"x\"\n[templates.t]\ntitle = \"t\"\nbody = \"b\"\nextra = 1\n"
    );
    let error = errors(&text);
    assert!(
        error.contains("apps.ci.token: unknown field `token`"),
        "{error}"
    );
    assert!(
        error.contains("templates.t.extra: unknown field `extra`"),
        "{error}"
    );
    let error = errors("version = 1\nsources = 3\n[store]\nkind = \"markers\"\n");
    assert!(
        error.contains("sources: sources is a table; write [sources]"),
        "{error}"
    );
}

#[test]
fn the_committed_schema_is_the_one_the_types_generate() {
    assert_eq!(
        schema(&crate::common::kinds()),
        include_str!("../../../../herald.schema.json"),
        "regenerate it: cargo run -p herald-compose --example schema > herald.schema.json"
    );
}

#[test]
fn the_committed_settings_reference_is_the_one_the_schema_generates() {
    assert_eq!(
        herald_config::reference(&schema(&crate::common::kinds()), &crate::common::kinds()),
        include_str!("../../../../.docs/settings.md"),
        "regenerate it: cargo run -p herald-compose --example settings > .docs/settings.md"
    );
}
