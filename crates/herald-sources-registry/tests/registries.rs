//! Packagist's, crates.io's, npm's, Docker Hub's and PyPI's answers, read
//! from what each registry sends.

#[cfg(test)]
mod registries {
    use herald_core::itself::unversioned;
    use herald_core::{Cursor, Kind, Polled, SecretRef};
    use herald_kinds::{Credential, Polling, SourceConfig as _, Unpolled};
    use herald_ports::Asking as _;
    use herald_sources_registry::{Declared, Registry, RegistryOptions, RegistrySource};
    use herald_testing::ScriptedHttp;
    use jiff::Timestamp;
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_secret::Secret;
    use proptest::prelude::*;
    use serde_json::json;

    const PACKAGIST: &str = include_str!("../fixtures/packagist-monolog.json");
    const CRATES_IO: &str = include_str!("../fixtures/crates-io-jiff.json");
    const NPM: &str = include_str!("../fixtures/npm-left-pad.json");
    const DOCKER_HUB: &str = include_str!("../fixtures/docker-hub-caddy.json");

    /// The media type of the Simple API's JSON, which a Python index names.
    const SIMPLE_JSON: &str = "application/vnd.pypi.simple.v1+json";

    const REGISTRIES: [Registry; 5] = [
        Registry::Packagist,
        Registry::CratesIo,
        Registry::Npm,
        Registry::DockerHub,
        Registry::PyPi,
    ];

    fn named(name: &str) -> RegistryOptions {
        RegistryOptions {
            package: Some(name.to_owned()),
            ..RegistryOptions::default()
        }
    }

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    /// What a poll of the package `options` name on `registry` finds, signed
    /// in with `token`, where the registry gives `answers`, and what it
    /// asked.
    fn asking(
        registry: Registry,
        options: RegistryOptions,
        token: Option<Secret<String>>,
        cursor: Option<&Cursor>,
        answers: Vec<Response>,
    ) -> (Result<Option<Polled>, Unpolled>, Vec<Request>) {
        let source = RegistrySource {
            registry,
            options,
            fitted: None,
        };
        let Polling::One(poll) = source.poller(token.map(Credential::Named), false) else {
            panic!("a package is polled as one");
        };
        let http = ScriptedHttp::new(answers);
        let polled = pollster::block_on(poll.polled(&http, cursor, Timestamp::UNIX_EPOCH));
        (polled, http.requests())
    }

    fn polling(
        registry: Registry,
        options: RegistryOptions,
        answers: Vec<Response>,
    ) -> Result<Option<Polled>, Unpolled> {
        asking(registry, options, None, None, answers).0
    }

    fn polled(registry: Registry, options: RegistryOptions, body: &str) -> Polled {
        polling(registry, options, vec![answer(200, body)])
            .unwrap()
            .unwrap()
    }

    /// What a poll asks first, signed in with `token`, and no answer comes.
    fn asked(
        registry: Registry,
        options: RegistryOptions,
        token: Option<Secret<String>>,
        cursor: Option<&Cursor>,
    ) -> Request {
        asking(registry, options, token, cursor, Vec::new())
            .1
            .remove(0)
    }

    fn header(request: &Request, name: &str) -> Option<String> {
        request
            .headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.expose().to_string())
    }

    fn answer(status: u16, body: &str) -> Response {
        Response {
            most: usize::MAX,
            status,
            headers: Headers::received(vec![
                ("Content-Type".to_owned(), SIMPLE_JSON.to_owned()),
                ("ETag".to_owned(), "\"6abc0fc9-14ab6\"".to_owned()),
                (
                    "Last-Modified".to_owned(),
                    "Tue, 29 Sep 2026 19:21:45 GMT".to_owned(),
                ),
            ]),
            body: Some(body.as_bytes().to_vec()),
        }
    }

    fn identities(polled: &Polled) -> Vec<&str> {
        polled
            .events
            .iter()
            .map(|event| event.identity().as_str())
            .collect()
    }

    fn unreadable(polled: Result<Option<Polled>, Unpolled>) -> String {
        match polled {
            Err(Unpolled::Unreadable(reason)) => reason,
            other => panic!("read: {other:?}"),
        }
    }

    #[test]
    fn each_registry_s_events_come_from_the_package_its_scope_and_the_api_s_host() {
        for (registry, name, body, host, owner) in [
            (
                Registry::Packagist,
                "monolog/monolog",
                PACKAGIST,
                "repo.packagist.org",
                "monolog",
            ),
            (Registry::CratesIo, "jiff", CRATES_IO, "crates.io", ""),
            (Registry::Npm, "left-pad", NPM, "registry.npmjs.org", ""),
            (
                Registry::DockerHub,
                "library/caddy",
                DOCKER_HUB,
                "hub.docker.com",
                "library",
            ),
            (
                Registry::Npm,
                "@scope/left-pad",
                NPM,
                "npm.example:4873",
                "scope",
            ),
        ] {
            let options = RegistryOptions {
                api: (host == "npm.example:4873").then(|| "https://npm.example:4873".to_owned()),
                ..named(name)
            };
            let polled = polled(registry, options, body);
            let origin = polled.events[0].origin().unwrap();
            assert_eq!(origin.forge, registry.kind(), "{name}");
            assert_eq!(origin.host, host, "{name}");
            assert_eq!(origin.owner, owner, "{name}");
            assert_eq!(
                (origin.repository.as_str(), origin.id.as_str()),
                (name, name)
            );
            assert_eq!(origin.visibility, herald_core::Visibility::Public);
        }
    }

    #[test]
    fn a_package_read_with_a_token_is_private_unless_the_source_declares_it_public() {
        for (declared, seen) in [
            (None, herald_core::Visibility::Private),
            (Some(Declared::Public), herald_core::Visibility::Public),
        ] {
            let options = RegistryOptions {
                token: Some(secret("NPM_TOKEN")),
                visibility: declared,
                ..named("left-pad")
            };
            let polled = polled(Registry::Npm, options, NPM);
            assert_eq!(polled.events[0].origin().unwrap().visibility, seen);
        }
    }

    #[test]
    fn packagist_s_newest_tagged_versions_become_events_with_the_validators() {
        let polled = polled(Registry::Packagist, named("monolog/monolog"), PACKAGIST);
        assert_eq!(polled.events.len(), 30);
        let newest = &polled.events[0];
        assert_eq!(
            newest.identity().as_str(),
            "packagist/monolog/monolog/3.12.1"
        );
        assert_eq!(newest.kind(), &Kind::PACKAGE_VERSION);
        assert_eq!(newest.project(), "monolog/monolog");
        assert_eq!(newest.title(), "monolog/monolog 3.12.1");
        assert_eq!(newest.version(), Some("3.12.1"));
        assert_eq!(newest.body(), "");
        assert_eq!(
            newest.link("release"),
            Some("https://packagist.org/packages/monolog/monolog#3.12.1")
        );
        assert_eq!(newest.occurred().to_string(), "2026-09-29T19:21:12Z");
        assert!(!newest.prerelease());
        assert_eq!(polled.etag.as_deref(), Some("\"6abc0fc9-14ab6\""));
        assert_eq!(
            polled.last_modified.as_deref(),
            Some("Tue, 29 Sep 2026 19:21:45 GMT")
        );
        let times: Vec<_> = polled
            .events
            .iter()
            .map(herald_core::Event::occurred)
            .collect();
        assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn a_minified_entry_takes_the_time_before_it_and_a_version_with_no_time_is_left_out() {
        let entries = json!([
            { "version": "2.0.0", "time": "2026-01-02T00:00:00+00:00" },
            { "version": "1.0.0" },
            { "version": "0.9.0", "time": "__unset" },
            { "version": "0.8.0", "time": "last spring" },
        ]);
        let ab =
            |body: &serde_json::Value| polled(Registry::Packagist, named("a/b"), &body.to_string());
        let minified = json!({ "minified": "composer/2.0", "packages": { "A/B": entries } });
        assert_eq!(
            identities(&ab(&minified)),
            ["packagist/a/b/2.0.0", "packagist/a/b/1.0.0"]
        );
        let full = json!({ "packages": { "a/b": entries } });
        assert_eq!(identities(&ab(&full)), ["packagist/a/b/2.0.0"]);
        let other = json!({ "packages": { "c/d": entries } });
        assert_eq!(identities(&ab(&other)), Vec::<&str>::new());
    }

    #[test]
    fn crates_io_s_versions_leave_out_the_yanked() {
        let polled = polled(Registry::CratesIo, named("jiff"), CRATES_IO);
        let found = identities(&polled);
        assert_eq!(
            found[..2],
            ["crates-io/jiff/0.2.38", "crates-io/jiff/0.2.37"]
        );
        assert!(!found.iter().any(|identity| identity.ends_with("/0.2.36")));
        assert_eq!(
            polled.events[0].link("release"),
            Some("https://crates.io/crates/jiff/0.2.38")
        );
    }

    #[test]
    fn npm_s_published_versions_carry_their_times_and_an_unpublished_one_is_gone() {
        let pad = |body: &str| polled(Registry::Npm, named("left-pad"), body);
        let fixture = pad(NPM);
        let found = identities(&fixture);
        assert_eq!(found.len(), 15);
        assert_eq!(found[0], "npm/left-pad/1.3.0");
        assert_eq!(
            fixture.events[0].link("release"),
            Some("https://www.npmjs.com/package/left-pad/v/1.3.0")
        );
        let unpublished = json!({
            "versions": { "1.0.0": {}, "3.0.0": {} },
            "time": { "1.0.0": "2026-01-01T00:00:00Z", "2.0.0": "2026-02-01T00:00:00Z" },
        });
        assert_eq!(
            identities(&pad(&unpublished.to_string())),
            ["npm/left-pad/1.0.0"]
        );
        let none = pad("{}");
        assert_eq!(identities(&none), Vec::<&str>::new());
        assert!(none.reached.is_empty());
        let listed = polling(
            Registry::Npm,
            named("left-pad"),
            vec![answer(200, r#"{"versions":["1.0.0"]}"#)],
        );
        assert_eq!(
            unreadable(listed),
            "npm's packument could not be read: the registry's answer is not what it should be"
        );
    }

    #[test]
    fn docker_hub_s_tags_are_an_official_image_s_versions_without_library() {
        let polled = polled(Registry::DockerHub, named("caddy"), DOCKER_HUB);
        let first = &polled.events[0];
        assert_eq!(first.identity().as_str(), "docker.io/library/caddy/latest");
        assert_eq!(first.project(), "caddy");
        assert_eq!(first.title(), "caddy latest");
        let release = polled
            .events
            .iter()
            .find(|event| event.version() == Some("2.11.7"))
            .unwrap();
        assert_eq!(
            release.link("release"),
            Some("https://hub.docker.com/_/caddy/tags?name=2.11.7")
        );
        let tags = json!({ "results": [
            { "name": "0.1.0", "tag_last_pushed": "2026-10-01T00:00:00Z" },
            { "name": "0.0.9", "last_updated": "2026-09-01T00:00:00Z" },
            { "name": "untimed" },
        ]});
        let polled = self::polled(
            Registry::DockerHub,
            named("nightworksio/herald"),
            &tags.to_string(),
        );
        assert_eq!(polled.events.len(), 2);
        assert_eq!(polled.events[0].project(), "nightworksio/herald");
        assert_eq!(
            polled.events[0].link("release"),
            Some("https://hub.docker.com/r/nightworksio/herald/tags?name=0.1.0")
        );
    }

    #[test]
    fn each_registry_is_asked_for_its_newest_versions_conditionally() {
        let cursor = Cursor {
            seen: Vec::new(),
            etag: Some("\"a\"".to_owned()),
            last_modified: Some("Tue, 29 Sep 2026 19:21:45 GMT".to_owned()),
            project: None,
            ..Cursor::default()
        };
        let token = || Some(Secret::named("NPM_TOKEN", "hunter2"));
        let conditional = |registry: Registry, name: &str| {
            let token = token().filter(|_| registry.takes_token() && !registry.names_its_account());
            unversioned(&asked(registry, named(name), token, Some(&cursor)).shown())
        };
        let head = |url: &str| {
            format!(
                "GET {url}\nAccept: application/json\nUser-Agent: herald/«version» (+https://github.com/nightworksio/herald)"
            )
        };
        let tail = "If-None-Match: \"a\"\nIf-Modified-Since: Tue, 29 Sep 2026 19:21:45 GMT";
        assert_eq!(
            conditional(Registry::Packagist, "monolog/monolog"),
            format!(
                "{}\nAuthorization: Basic [REDACTED:NPM_TOKEN]\n{tail}",
                head("https://repo.packagist.org/p2/monolog/monolog.json")
            )
        );
        let basic = asked(Registry::Packagist, named("monolog/monolog"), token(), None);
        assert_eq!(
            header(&basic, "Authorization").as_deref(),
            Some("Basic dG9rZW46aHVudGVyMg==")
        );
        assert_eq!(
            conditional(Registry::CratesIo, "jiff"),
            format!(
                "{}\n{tail}",
                head("https://crates.io/api/v1/crates/jiff/versions?per_page=30&sort=date")
            )
        );
        assert_eq!(
            conditional(Registry::Npm, "@types/node"),
            format!(
                "{}\nAuthorization: Bearer [REDACTED:NPM_TOKEN]\n{tail}",
                head("https://registry.npmjs.org/@types%2Fnode")
            )
        );
        assert_eq!(
            conditional(Registry::DockerHub, "caddy"),
            format!(
                "{}\n{tail}",
                head(
                    "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page_size=30&ordering=last_updated"
                )
            )
        );
        let plain = asked(Registry::Npm, named("left-pad"), None, None);
        assert_eq!(
            unversioned(&plain.shown()),
            head("https://registry.npmjs.org/left-pad")
        );
        assert_eq!(plain.most, Some(herald_ports::Outbound::BODY));
        let read = asked(Registry::CratesIo, named("herald"), None, None);
        assert_eq!(read.most, Some(herald_wire::PARSE_LIMIT));
        let parsed = RegistryOptions {
            parse: Some(herald_core::Size(1024)),
            ..named("herald")
        };
        let read = asked(Registry::CratesIo, parsed, None, None);
        assert_eq!(read.most, Some(1024));
    }

    #[test]
    fn a_mirror_is_asked_in_place_of_the_public_registry_and_links_nowhere() {
        let mirror = RegistryOptions {
            api: Some("HTTPS://npm.example/".to_owned()),
            ..named("left-pad")
        };
        let asked = asked(Registry::Npm, mirror.clone(), None, None);
        assert_eq!(asked.url.redacted(), "https://npm.example/left-pad");
        let mirrored = polled(Registry::Npm, mirror, NPM);
        let public = polled(Registry::Npm, named("left-pad"), NPM);
        assert_eq!(mirrored.events[0].identity().as_str(), "npm/left-pad/1.3.0");
        assert_eq!(mirrored.events[0].identity(), public.events[0].identity());
        assert_eq!(mirrored.events[0].link("release"), None);
    }

    #[test]
    fn a_docker_hub_token_is_exchanged_with_its_username_in_a_sealed_body() {
        let options = || RegistryOptions {
            token: Some(secret("HERALD_DOCKER_HUB_TOKEN")),
            username: Some("wessel".to_owned()),
            ..named("nightworksio/herald")
        };
        let polling = |answers: Vec<Response>| {
            let token = Secret::named("HERALD_DOCKER_HUB_TOKEN", "dckr_pat_1");
            asking(Registry::DockerHub, options(), Some(token), None, answers)
        };
        let (polled, requests) = polling(vec![
            answer(200, r#"{"access_token":"jwt-1"}"#),
            answer(200, DOCKER_HUB),
        ]);
        assert!(polled.unwrap().is_some());
        let exchange = &requests[0];
        assert!(exchange.sealed);
        assert_eq!(
            exchange.url.expose().as_str(),
            "https://hub.docker.com/v2/auth/token"
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&exchange.body).unwrap(),
            json!({ "identifier": "wessel", "secret": "dckr_pat_1" })
        );
        assert!(!exchange.with_body().to_string().contains("dckr_pat_1"));
        assert_eq!(
            header(&requests[1], "Authorization").as_deref(),
            Some("Bearer jwt-1")
        );
        assert!(
            requests[1]
                .shown()
                .contains("Authorization: Bearer [REDACTED:HERALD_DOCKER_HUB_TOKEN]")
        );
        let why = |status: u16| {
            format!(
                "Docker Hub's access token could not be read: Docker Hub answered {status} to the exchange of HERALD_DOCKER_HUB_TOKEN; check the username and that the token may read the repository"
            )
        };
        assert_eq!(
            polling(vec![answer(401, r#"{"detail":"no"}"#)]).0,
            Err(Unpolled::Answered {
                status: 401,
                reason: why(401)
            })
        );
        for none in ["{}", r#"{"access_token":""}"#] {
            assert_eq!(unreadable(polling(vec![answer(200, none)]).0), why(200));
        }
        let refused = polling(vec![
            answer(200, r#"{"access_token":"jwt-1"}"#),
            answer(403, "{}"),
        ]);
        assert_eq!(
            refused.0,
            Err(Unpolled::Answered {
                status: 403,
                reason: "Docker Hub's tags was answered with 403; check what herald's credential is allowed to do there".to_owned()
            })
        );
    }

    #[test]
    fn a_username_goes_with_a_docker_hub_token_and_nowhere_else() {
        let options = |token: bool, username: bool| RegistryOptions {
            package: Some("nightworksio/herald".to_owned()),
            token: token.then(|| herald_core::SecretRef {
                secret: "T".to_owned(),
            }),
            username: username.then(|| "wessel".to_owned()),
            ..RegistryOptions::default()
        };
        let both = "Docker Hub exchanges a personal access token with its account's username; give both token and username";
        assert_eq!(options(true, true).check(Registry::DockerHub), Ok(()));
        assert_eq!(options(false, false).check(Registry::DockerHub), Ok(()));
        assert_eq!(
            options(true, false).check(Registry::DockerHub),
            Err(both.to_owned())
        );
        assert_eq!(
            options(false, true).check(Registry::DockerHub),
            Err(both.to_owned())
        );
        let named = RegistryOptions {
            ordering: Some(herald_sources_registry::TagOrdering::Name),
            ..options(false, false)
        };
        assert_eq!(named.check(Registry::DockerHub), Ok(()));
        assert_eq!(
            asked(Registry::DockerHub, named.clone(), None, None)
                .url
                .expose()
                .as_str(),
            "https://hub.docker.com/v2/namespaces/nightworksio/repositories/herald/tags?page_size=30&ordering=name"
        );
        assert_eq!(
            named.check(Registry::Packagist),
            Err(
                "the registry \"packagist\" lists versions in its own order; remove ordering"
                    .to_owned()
            )
        );
        assert_eq!(
            options(true, true).check(Registry::Packagist),
            Err("the registry \"packagist\" takes no username; remove username".to_owned())
        );
    }

    #[test]
    fn a_private_python_index_takes_its_token_and_username_together() {
        let options = |token: bool, username: bool| RegistryOptions {
            package: Some("python-dateutil".to_owned()),
            token: token.then(|| herald_core::SecretRef {
                secret: "T".to_owned(),
            }),
            username: username.then(|| "wessel".to_owned()),
            ..RegistryOptions::default()
        };
        let both = "a private Python index takes its token as HTTP Basic with the account's username; give both token and username";
        assert_eq!(options(true, true).check(Registry::PyPi), Ok(()));
        assert_eq!(
            options(true, false).check(Registry::PyPi),
            Err(both.to_owned())
        );
        assert_eq!(
            options(false, true).check(Registry::PyPi),
            Err(both.to_owned())
        );
    }

    #[test]
    fn a_registry_source_takes_no_missing() {
        let refused = serde_json::from_value::<RegistryOptions>(
            json!({"package": "jiff", "missing": "wait"}),
        )
        .unwrap_err()
        .to_string();
        assert!(refused.starts_with("unknown field `missing`"), "{refused}");
    }

    #[test]
    fn what_each_registry_is_and_takes_is_named() {
        let kinds: Vec<&str> = REGISTRIES.iter().map(|registry| registry.kind()).collect();
        assert_eq!(
            kinds,
            ["packagist", "crates-io", "npm", "docker-hub", "pypi"]
        );
        let tokens: Vec<bool> = REGISTRIES
            .iter()
            .map(|registry| registry.takes_token())
            .collect();
        assert_eq!(tokens, [true, false, true, true, true]);
        let accounts: Vec<bool> = REGISTRIES
            .iter()
            .map(|registry| registry.names_its_account())
            .collect();
        assert_eq!(accounts, [false, false, false, true, true]);
        let exchanged: Vec<bool> = REGISTRIES
            .iter()
            .map(|registry| registry.exchanges_its_token())
            .collect();
        assert_eq!(exchanged, [false, false, false, true, false]);
        let moving: Vec<bool> = REGISTRIES
            .iter()
            .map(|registry| registry.moving_tags())
            .collect();
        assert_eq!(moving, [false, false, false, true, false]);
    }

    #[test]
    fn each_registry_takes_a_package_in_its_shape_and_an_api_at_a_web_address() {
        let options = |name: &str, api: Option<&str>| RegistryOptions {
            package: Some(name.to_owned()),
            api: api.map(ToOwned::to_owned),
            ..RegistryOptions::default()
        };
        let names = [
            "monolog/monolog",
            "jiff",
            "@nightworksio/herald",
            "library/caddy",
            "python-dateutil",
        ];
        for (registry, name) in REGISTRIES.into_iter().zip(names) {
            assert_eq!(
                options(name, Some("https://registry.example")).check(registry),
                Ok(()),
                "{name}"
            );
            assert_eq!(
                options(name, Some("registry.example")).check(registry),
                Err("\"registry.example\" is not a web address; give the registry's base URL, such as https://registry.example".to_owned())
            );
        }
        assert_eq!(options("left-pad", None).check(Registry::Npm), Ok(()));
        assert_eq!(options("caddy", None).check(Registry::DockerHub), Ok(()));
        assert!(options("@scope", None).check(Registry::Npm).is_err());
        assert!(options("-dateutil", None).check(Registry::PyPi).is_err());
        let refused: Vec<String> = REGISTRIES
            .iter()
            .map(|registry| options("a/../b", None).check(*registry).unwrap_err())
            .collect();
        let shapes = [
            "vendor/name",
            "the crate's name",
            "the package's name, or @scope/name",
            "the repository, such as library/caddy or caddy",
            "the project's name, beginning and ending with a letter or digit",
        ];
        assert_eq!(
            refused,
            shapes.map(|shape| format!(
                "\"a/../b\" is not a package; give it as {shape}, of letters, digits, '.', '_' and '-'"
            ))
        );
    }

    #[test]
    fn a_page_longer_than_its_registry_lists_is_refused_and_any_other_registry_takes_it() {
        let paged = |page: usize| RegistryOptions {
            page: std::num::NonZeroUsize::new(page),
            ..named("jiff")
        };
        for registry in [Registry::CratesIo, Registry::DockerHub] {
            assert_eq!(paged(100).check(registry), Ok(()));
            assert_eq!(
                paged(101).check(registry),
                Err("page is at most 100 on crates.io and Docker Hub; lower it".to_owned())
            );
        }
        for registry in [Registry::Npm, Registry::PyPi] {
            assert_eq!(paged(101).check(registry), Ok(()));
        }
    }

    #[test]
    fn an_api_that_is_no_base_on_its_own_is_refused() {
        for api in [
            "https://user@npm.example",
            "https://npm.example?x=1",
            "https://npm.example/#x",
        ] {
            let options = RegistryOptions {
                api: Some(api.to_owned()),
                ..named("left-pad")
            };
            assert_eq!(
                options.check(Registry::Npm),
                Err("api holds a user, a query or a fragment; give the registry's base URL alone, such as https://registry.example".to_owned()),
                "{api}"
            );
        }
    }

    #[test]
    fn a_refused_or_unreadable_answer_says_so_and_what_the_registry_said_of_it() {
        let jiff = |answers: Vec<Response>| polling(Registry::CratesIo, named("jiff"), answers);
        let refused = |status: u16, reason: &str| {
            Err(Unpolled::Answered {
                status,
                reason: reason.to_owned(),
            })
        };
        assert_eq!(
            jiff(vec![answer(404, "{}")]),
            refused(
                404,
                "crates.io's versions was answered with 404; check the names and ids the config gives"
            )
        );
        assert_eq!(
            jiff(vec![answer(
                403,
                r#"{"errors":[{"detail":"say who you are"}]}"#
            )]),
            refused(
                403,
                "crates.io's versions was answered with 403; check what herald's credential is allowed to do there; it said: say who you are"
            )
        );
        assert_eq!(
            jiff(vec![answer(429, "{}")]),
            refused(
                429,
                "crates.io's versions was answered with 429; herald sent more than the platform takes at once"
            )
        );
        assert_eq!(
            jiff(vec![answer(304, "")]),
            refused(304, "crates.io's versions was answered with 304")
        );
        assert_eq!(
            unreadable(jiff(vec![answer(200, "[]")])),
            "crates.io's versions could not be read: the registry's answer is not what it should be"
        );
        let cut = Response {
            most: 4_194_304,
            body: None,
            ..answer(200, "")
        };
        assert_eq!(
            unreadable(jiff(vec![cut])),
            "crates.io's versions is larger than the 4194304 bytes herald reads"
        );
        assert!(matches!(jiff(Vec::new()), Err(Unpolled::Unreachable(_))));
        let prerelease = json!({ "versions": [
            { "num": "1.0.0-rc.1", "created_at": "2026-01-01T00:00:00Z", "yanked": false },
        ], "meta": { "next_page": null } });
        let polled = polled(Registry::CratesIo, named("jiff"), &prerelease.to_string());
        assert!(polled.events[0].prerelease());
    }

    #[test]
    fn a_registry_no_request_can_be_written_for_is_asked_for_nothing() {
        let signed = |options: RegistryOptions, token: &str| {
            let token = Secret::named("T", token);
            let (polled, requests) = asking(Registry::PyPi, options, Some(token), None, Vec::new());
            assert_eq!(requests, []);
            unreadable(polled)
        };
        let account = |username: &str| RegistryOptions {
            username: Some(username.to_owned()),
            ..named("boto3")
        };
        assert_eq!(
            signed(account("a:b"), "t"),
            "the index's project page could not be read: the package, or the username, is not written as the registry takes one; correct package or username"
        );
        assert_eq!(
            signed(account("a"), "t\n"),
            "the index's project page could not be read: the token holds a character a request cannot carry; correct token"
        );
        let nowhere = RegistryOptions {
            api: Some("https://pypi.example/simple?x=1".to_owned()),
            ..account("a")
        };
        assert_eq!(
            signed(nowhere, "t"),
            "the index's project page could not be read: its address is not a web address that names no user, no query and no fragment"
        );
    }

    fn simple(files: &serde_json::Value) -> String {
        json!({
            "meta": {"api-version": "1.4", "_last-serial": 1},
            "name": "python-dateutil",
            "versions": ["2.8.0", "2.8.1", "2.8.2", "2.9.0rc1", "3.0"],
            "files": files,
        })
        .to_string()
    }

    fn file(name: &str, uploaded: &str, yanked: &serde_json::Value) -> serde_json::Value {
        json!({
            "filename": name,
            "url": format!("https://files.example/{name}"),
            "hashes": {"sha256": "00"},
            "upload-time": uploaded,
            "yanked": yanked,
        })
    }

    #[test]
    fn a_python_version_is_published_when_its_first_file_not_yanked_was_uploaded() {
        let files = json!([
            file(
                "python-dateutil-2.8.2.tar.gz",
                "2021-07-08T10:00:00Z",
                &json!(false)
            ),
            file(
                "python_dateutil-2.8.2-py3-none-any.whl",
                "2021-07-08T09:00:00Z",
                &json!(false)
            ),
            file(
                "python-dateutil-2.8.1.tar.gz",
                "2019-11-03T10:00:00Z",
                &json!(true)
            ),
            file(
                "python-dateutil-2.8.0.tar.gz",
                "2019-02-05T10:00:00Z",
                &json!("broken")
            ),
            file(
                "python-dateutil-2.9.0rc1.tar.gz",
                "2024-02-29T10:00:00Z",
                &json!(false)
            ),
        ]);
        let polled = polled(Registry::PyPi, named("Python_Dateutil"), &simple(&files));
        let found: Vec<(&str, String, bool)> = polled
            .events
            .iter()
            .map(|event| {
                (
                    event.identity().as_str(),
                    event.occurred().to_string(),
                    event.prerelease(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (
                    "pypi/python-dateutil/2.9.0rc1",
                    "2024-02-29T10:00:00Z".to_owned(),
                    true
                ),
                (
                    "pypi/python-dateutil/2.8.2",
                    "2021-07-08T09:00:00Z".to_owned(),
                    false
                )
            ]
        );
        assert_eq!(polled.events[0].project(), "Python_Dateutil");
        assert_eq!(
            polled.events[1].link("release"),
            Some("https://pypi.org/project/python-dateutil/2.8.2/")
        );
        assert_eq!(polled.etag.as_deref(), Some("\"6abc0fc9-14ab6\""));
    }

    #[test]
    fn a_python_index_is_asked_by_the_normalised_name_and_a_private_one_as_its_account() {
        let public = asked(Registry::PyPi, named("Python_Dateutil"), None, None);
        assert_eq!(
            public.url.redacted(),
            "https://pypi.org/simple/python-dateutil/"
        );
        assert!(
            header(&public, "Accept")
                .unwrap()
                .starts_with("application/vnd.pypi.simple.v1+json,")
        );
        let private = RegistryOptions {
            api: Some("https://pypi.example/simple".to_owned()),
            username: Some("ci".to_owned()),
            ..named("python-dateutil")
        };
        let token = Secret::named("PYPI_TOKEN", "t0k");
        let signed = asked(Registry::PyPi, private.clone(), Some(token), None);
        assert_eq!(
            signed.url.redacted(),
            "https://pypi.example/simple/python-dateutil/"
        );
        assert!(
            signed
                .shown()
                .contains("Authorization: Basic [REDACTED:PYPI_TOKEN]")
        );
        assert_eq!(
            header(&signed, "Authorization").as_deref(),
            Some("Basic Y2k6dDBr")
        );
        let files = json!([file(
            "python-dateutil-2.8.2.tar.gz",
            "2021-07-08T10:00:00Z",
            &json!(false)
        )]);
        let polled = polled(Registry::PyPi, private, &simple(&files));
        assert_eq!(polled.events[0].link("release"), None);
    }

    #[test]
    fn a_python_index_that_gives_a_version_no_upload_time_or_is_none_is_unreadable() {
        let project = |answer: Response| {
            unreadable(polling(
                Registry::PyPi,
                named("python-dateutil"),
                vec![answer],
            ))
        };
        let untimed = "the index's project page could not be read: it gives no upload time for 2.8.2, which herald reads as when the version was published; the index must serve the Simple API's JSON at 1.1 or later (PEP 700)";
        let files = json!([
            {"filename": "python-dateutil-2.8.2.tar.gz", "url": "u", "hashes": {}},
            file("python-dateutil-2.8.1.tar.gz", "2019-11-03T10:00:00Z", &json!(false)),
        ]);
        assert_eq!(project(answer(200, &simple(&files))), untimed);
        let mut html = answer(200, "<a href=\"u\">python-dateutil-2.8.2.tar.gz</a>");
        html.headers = Headers::received([("Content-Type", "text/html")]);
        assert_eq!(project(html), untimed);
        let mut other = answer(200, "{}");
        other.headers = Headers::received([("Content-Type", "text/plain")]);
        assert_eq!(
            project(other),
            "the index's project page could not be read: the index answers in a format that is not read"
        );
    }

    proptest! {
        #[test]
        fn any_bytes_are_versions_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let http = answer(200, "");
            for registry in REGISTRIES {
                let name = if registry == Registry::Packagist { "a/b" } else { "a" };
                let answer = Response { body: Some(bytes.clone()), ..http.clone() };
                let _ = polling(registry, named(name), vec![answer]);
            }
        }

        #[test]
        fn the_identity_is_the_registry_the_package_and_the_version(version in "[0-9a-z.+-]{1,16}") {
            let body = json!({ "versions": { version.clone(): {} }, "time": { version.clone(): "2026-01-01T00:00:00Z" } });
            let polled = polled(Registry::Npm, named("left-pad"), &body.to_string());
            prop_assert_eq!(identities(&polled), vec![format!("npm/left-pad/{version}")]);
        }
    }
}
