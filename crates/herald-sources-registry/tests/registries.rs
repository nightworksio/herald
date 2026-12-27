//! Packagist's, crates.io's, npm's, Docker Hub's and PyPI's answers, read
//! from what each registry sends.

#[cfg(test)]
mod registries {
    use herald_core::itself::unversioned;
    use herald_core::{Cursor, Kind, Problem};
    use herald_ports::Asking as _;
    use herald_sources_registry::{Declared, Package, Registry, RegistryOptions};
    use herald_wire::SourceError;
    use herald_wire::back::Back;
    use lunarlight_http::{Headers, Response};
    use lunarlight_secret::Secret;
    use proptest::prelude::*;
    use serde_json::json;

    const PACKAGIST: &str = include_str!("../fixtures/packagist-monolog.json");
    const CRATES_IO: &str = include_str!("../fixtures/crates-io-jiff.json");
    const NPM: &str = include_str!("../fixtures/npm-left-pad.json");
    const DOCKER_HUB: &str = include_str!("../fixtures/docker-hub-caddy.json");

    const REGISTRIES: [Registry; 5] = [
        Registry::Packagist,
        Registry::CratesIo,
        Registry::Npm,
        Registry::DockerHub,
        Registry::PyPi,
    ];

    fn package(registry: Registry, name: &str, api: Option<&str>) -> Package {
        Package::new(
            registry,
            name,
            &RegistryOptions {
                api: api.map(ToOwned::to_owned),
                ..RegistryOptions::default()
            },
        )
    }

    fn answer(status: u16, body: &str) -> Response {
        Response {
            most: usize::MAX,
            status,
            headers: Headers::received(vec![
                ("ETag".to_owned(), "\"6abc0fc9-14ab6\"".to_owned()),
                (
                    "Last-Modified".to_owned(),
                    "Tue, 29 Sep 2026 19:21:45 GMT".to_owned(),
                ),
            ]),
            body: Some(body.as_bytes().to_vec()),
        }
    }

    fn identities(package: &Package, body: &str) -> Vec<String> {
        package
            .versions(&Back::alone(answer(200, body)), None)
            .unwrap()
            .events
            .iter()
            .map(|event| event.identity().as_str().to_owned())
            .collect()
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
            let api = (host == "npm.example:4873").then_some("https://npm.example:4873");
            let polled = package(registry, name, api)
                .versions(&Back::alone(answer(200, body)), None)
                .unwrap();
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
            let jiff = Package::new(
                Registry::CratesIo,
                "jiff",
                &RegistryOptions {
                    token: Some(herald_core::SecretRef {
                        secret: "CRATES_IO_TOKEN".to_owned(),
                    }),
                    visibility: declared,
                    ..RegistryOptions::default()
                },
            );
            let polled = jiff
                .versions(&Back::alone(answer(200, CRATES_IO)), None)
                .unwrap();
            assert_eq!(polled.events[0].origin().unwrap().visibility, seen);
        }
    }

    #[test]
    fn packagist_s_newest_tagged_versions_become_events_with_the_validators() {
        let monolog = package(Registry::Packagist, "monolog/monolog", None);
        let polled = monolog
            .versions(&Back::alone(answer(200, PACKAGIST)), None)
            .unwrap();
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
    fn a_minified_entry_takes_the_time_before_it_and_an_unset_one_has_none() {
        let entries = json!([
            { "version": "2.0.0", "time": "2026-01-02T00:00:00+00:00" },
            { "version": "1.0.0" },
            { "version": "0.9.0", "time": "__unset" },
            { "version": "0.8.0", "time": "last spring" },
        ]);
        let minified = json!({ "minified": "composer/2.0", "packages": { "A/B": entries } });
        let ab = package(Registry::Packagist, "a/b", None);
        assert_eq!(
            identities(&ab, &minified.to_string()),
            ["packagist/a/b/2.0.0", "packagist/a/b/1.0.0"]
        );
        let full = json!({ "packages": { "a/b": entries } });
        assert_eq!(identities(&ab, &full.to_string()), ["packagist/a/b/2.0.0"]);
        let other = json!({ "packages": { "c/d": entries } });
        assert_eq!(identities(&ab, &other.to_string()), Vec::<String>::new());
    }

    #[test]
    fn crates_io_s_versions_leave_out_the_yanked() {
        let jiff = package(Registry::CratesIo, "jiff", None);
        let found = identities(&jiff, CRATES_IO);
        assert_eq!(
            found[..2],
            ["crates-io/jiff/0.2.38", "crates-io/jiff/0.2.37"]
        );
        assert!(!found.iter().any(|identity| identity.ends_with("/0.2.36")));
        let polled = jiff
            .versions(&Back::alone(answer(200, CRATES_IO)), None)
            .unwrap();
        assert_eq!(
            polled.events[0].link("release"),
            Some("https://crates.io/crates/jiff/0.2.38")
        );
    }

    #[test]
    fn npm_s_published_versions_carry_their_times_and_an_unpublished_one_is_gone() {
        let pad = package(Registry::Npm, "left-pad", None);
        let found = identities(&pad, NPM);
        assert_eq!(found.len(), 15);
        assert_eq!(found[0], "npm/left-pad/1.3.0");
        let polled = pad.versions(&Back::alone(answer(200, NPM)), None).unwrap();
        assert_eq!(
            polled.events[0].link("release"),
            Some("https://www.npmjs.com/package/left-pad/v/1.3.0")
        );
        let unpublished = json!({
            "versions": { "1.0.0": {} },
            "time": { "1.0.0": "2026-01-01T00:00:00Z", "2.0.0": "2026-02-01T00:00:00Z" },
        });
        assert_eq!(
            identities(&pad, &unpublished.to_string()),
            ["npm/left-pad/1.0.0"]
        );
        assert_eq!(identities(&pad, "{}"), Vec::<String>::new());
        let listed = pad.versions(&Back::alone(answer(200, r#"{"versions":["1.0.0"]}"#)), None);
        assert!(
            matches!(&listed, Err(SourceError::Unreadable { reason, .. }) if reason.starts_with("invalid type: sequence, expected an object of versions")),
            "{listed:?}"
        );
    }

    #[test]
    fn docker_hub_s_tags_are_an_official_image_s_versions_without_library() {
        let caddy = package(Registry::DockerHub, "caddy", None);
        assert_eq!(caddy.name(), "library/caddy");
        let polled = caddy
            .versions(&Back::alone(answer(200, DOCKER_HUB)), None)
            .unwrap();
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
        let own = package(Registry::DockerHub, "nightworksio/herald", None);
        let tags = json!({ "results": [
            { "name": "0.1.0", "tag_last_pushed": "2026-10-01T00:00:00Z" },
            { "name": "0.0.9", "last_updated": "2026-09-01T00:00:00Z" },
            { "name": "untimed" },
        ]});
        let polled = own
            .versions(&Back::alone(answer(200, &tags.to_string())), None)
            .unwrap();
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
        let token = Secret::named("NPM_TOKEN", "hunter2");
        let asked = |registry, name: &str| {
            unversioned(
                &package(registry, name, None)
                    .versions_request(Some(&cursor), Some(&token))
                    .shown(),
            )
        };
        let head = |url: &str| {
            format!(
                "GET {url}\nAccept: application/json\nUser-Agent: herald/«version» (+https://github.com/nightworksio/herald)"
            )
        };
        let tail = "If-None-Match: \"a\"\nIf-Modified-Since: Tue, 29 Sep 2026 19:21:45 GMT";
        assert_eq!(
            asked(Registry::Packagist, "monolog/monolog"),
            format!(
                "{}\nAuthorization: Basic [REDACTED:NPM_TOKEN]\n{tail}",
                head("https://repo.packagist.org/p2/monolog/monolog.json")
            )
        );
        let basic = package(Registry::Packagist, "monolog/monolog", None)
            .versions_request(None, Some(&token));
        assert_eq!(
            basic
                .headers
                .iter()
                .find(|(name, _)| name == "Authorization")
                .map(|(_, value)| value.expose().to_string()),
            Some("Basic dG9rZW46aHVudGVyMg==".to_owned())
        );
        assert_eq!(
            asked(Registry::CratesIo, "jiff"),
            format!(
                "{}\n{tail}",
                head("https://crates.io/api/v1/crates/jiff/versions?per_page=30&sort=date")
            )
        );
        assert_eq!(
            asked(Registry::Npm, "@types/node"),
            format!(
                "{}\nAuthorization: Bearer [REDACTED:NPM_TOKEN]\n{tail}",
                head("https://registry.npmjs.org/@types%2Fnode")
            )
        );
        assert_eq!(
            asked(Registry::DockerHub, "caddy"),
            format!(
                "{}\nAuthorization: Bearer [REDACTED:NPM_TOKEN]\n{tail}",
                head(
                    "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page_size=30&ordering=last_updated"
                )
            )
        );
        let plain = package(Registry::Npm, "left-pad", None).versions_request(None, None);
        assert_eq!(
            unversioned(&plain.shown()),
            head("https://registry.npmjs.org/left-pad")
        );
        assert_eq!(plain.most, Some(herald_ports::Outbound::BODY));
        let crate_read = package(Registry::CratesIo, "herald", None).versions_request(None, None);
        assert_eq!(crate_read.most, Some(herald_wire::PARSE_LIMIT));
    }

    #[test]
    fn a_mirror_is_asked_in_place_of_the_public_registry_and_links_nowhere() {
        let mirror = package(Registry::Npm, "left-pad", Some("https://npm.example/"));
        assert_eq!(mirror.api(), "https://npm.example");
        assert_eq!(mirror.registry(), Registry::Npm);
        let polled = mirror
            .versions(&Back::alone(answer(200, NPM)), None)
            .unwrap();
        let public = package(Registry::Npm, "left-pad", None)
            .versions(&Back::alone(answer(200, NPM)), None)
            .unwrap();
        assert_eq!(polled.events[0].identity().as_str(), "npm/left-pad/1.3.0");
        assert_eq!(polled.events[0].identity(), public.events[0].identity());
        assert_eq!(polled.events[0].link("release"), None);
    }

    #[test]
    fn a_docker_hub_token_is_exchanged_with_its_username_in_a_sealed_body() {
        let token = Secret::named("HERALD_DOCKER_HUB_TOKEN", "dckr_pat_1");
        let hub = Package::new(
            Registry::DockerHub,
            "nightworksio/herald",
            &RegistryOptions {
                token: Some(herald_core::SecretRef {
                    secret: "HERALD_DOCKER_HUB_TOKEN".to_owned(),
                }),
                username: Some("wessel".to_owned()),
                ..RegistryOptions::default()
            },
        );
        let exchange = hub.token_request(&token).unwrap();
        assert!(exchange.sealed);
        assert_eq!(
            exchange.url.expose().as_str(),
            "https://hub.docker.com/v2/auth/token"
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&exchange.body).unwrap(),
            serde_json::json!({ "identifier": "wessel", "secret": "dckr_pat_1" })
        );
        assert!(!exchange.with_body().to_string().contains("dckr_pat_1"));
        let bearer = hub
            .exchanged(&token, &answer(200, r#"{"access_token":"jwt-1"}"#))
            .unwrap();
        assert_eq!(
            (bearer.name(), bearer.expose().as_str()),
            (Some("HERALD_DOCKER_HUB_TOKEN"), "jwt-1")
        );
        for refused in [
            answer(401, r#"{"detail":"no"}"#),
            answer(200, "{}"),
            answer(200, r#"{"access_token":""}"#),
        ] {
            let error = hub.exchanged(&token, &refused).unwrap_err().to_string();
            assert!(error.contains("check the username"), "{error}");
            assert!(!error.contains("dckr_pat_1"), "{error}");
        }
        assert!(
            package(Registry::DockerHub, "caddy", None)
                .token_request(&token)
                .is_none()
        );
        let npm = Package::new(
            Registry::Npm,
            "left-pad",
            &RegistryOptions {
                username: Some("wessel".to_owned()),
                ..RegistryOptions::default()
            },
        );
        assert!(npm.token_request(&token).is_none());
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
            Package::new(
                Registry::DockerHub,
                named.package.as_deref().unwrap(),
                &named
            )
            .versions_request(None, None)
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
    fn an_unchanged_refused_or_unreadable_answer_says_so() {
        assert!(Registry::unchanged(&answer(304, "")));
        assert!(!Registry::unchanged(&answer(200, NPM)));
        let jiff = package(Registry::CratesIo, "jiff", None);
        assert_eq!(
            jiff.versions(&Back::alone(answer(404, "{}")), None),
            Err(SourceError::Answered {
                what: "crates.io's versions",
                status: 404
            })
        );
        assert!(matches!(
            jiff.versions(&Back::alone(answer(200, "[]")), None),
            Err(SourceError::Unreadable {
                what: "crates.io's versions",
                ..
            })
        ));
        let nameless = package(Registry::CratesIo, "", None);
        assert_eq!(
            nameless.versions(&Back::alone(answer(200, CRATES_IO)), None),
            Err(SourceError::Invalid {
                what: "crates.io's versions",
                problem: Problem::NoProject
            })
        );
        let huge = " ".repeat(4_194_305);
        assert_eq!(
            jiff.versions(&Back::alone(answer(200, &huge)), None),
            Err(SourceError::TooLarge {
                what: "crates.io's versions",
                limit: 4_194_304
            })
        );
        let prerelease = json!({ "versions": [
            { "num": "1.0.0-rc.1", "created_at": "2026-01-01T00:00:00Z", "yanked": false },
        ]});
        let polled = jiff
            .versions(&Back::alone(answer(200, &prerelease.to_string())), None)
            .unwrap();
        assert!(polled.events[0].prerelease());
    }

    fn simple(files: &serde_json::Value) -> String {
        json!({
            "meta": {"api-version": "1.4", "_last-serial": 1},
            "name": "python-dateutil",
            "versions": ["2.8.2", "2.9.0rc1"],
            "files": files,
        })
        .to_string()
    }

    #[test]
    fn pypi_s_versions_take_the_normalised_name_and_tell_a_pep_440_pre_release() {
        let dateutil = package(Registry::PyPi, "Python_Dateutil", None);
        let request = dateutil.versions_request(None, None);
        assert_eq!(
            request.url.redacted(),
            "https://pypi.org/simple/python-dateutil/"
        );
        assert!(request.headers.iter().any(|(name, value)| name == "Accept"
            && value.redacted() == "application/vnd.pypi.simple.v1+json"));
        let files = json!([
            {"filename": "python-dateutil-2.8.2.tar.gz", "url": "u", "hashes": {}, "upload-time": "2021-07-08T10:00:00Z"},
            {"filename": "python_dateutil-2.9.0rc1-py3-none-any.whl", "url": "u", "hashes": {}, "upload-time": "2024-02-29T10:00:00Z"},
        ]);
        let polled = dateutil
            .versions(&Back::alone(answer(200, &simple(&files))), None)
            .unwrap();
        let found: Vec<(&str, bool)> = polled
            .events
            .iter()
            .map(|event| (event.identity().as_str(), event.prerelease()))
            .collect();
        assert_eq!(
            found,
            [
                ("pypi/python-dateutil/2.9.0rc1", true),
                ("pypi/python-dateutil/2.8.2", false)
            ]
        );
        assert_eq!(polled.events[0].project(), "Python_Dateutil");
        assert_eq!(
            polled.events[1].link("release"),
            Some("https://pypi.org/project/python-dateutil/2.8.2/")
        );
        assert_eq!(polled.etag.as_deref(), Some("\"6abc0fc9-14ab6\""));
        let private = Package::new(
            Registry::PyPi,
            "dateutil",
            &RegistryOptions {
                api: Some("https://pypi.example/simple".to_owned()),
                username: Some("ci".to_owned()),
                ..RegistryOptions::default()
            },
        );
        let asked = private.versions_request(None, Some(&Secret::named("PYPI_TOKEN", "t0k")));
        assert_eq!(
            asked.url.redacted(),
            "https://pypi.example/simple/dateutil/"
        );
        assert!(
            asked
                .headers
                .iter()
                .any(|(name, value)| name == "Authorization"
                    && value.redacted() == "Basic [REDACTED:PYPI_TOKEN]")
        );
        let polled = private
            .versions(&Back::alone(answer(200, &simple(&files))), None)
            .unwrap();
        assert_eq!(polled.events[0].link("release"), None);
    }

    proptest! {
        #[test]
        fn any_bytes_are_versions_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let response = Response::new(200, Headers::new(), bytes);
            for registry in REGISTRIES {
                let _ = package(registry, "a/b", None).versions(&Back::alone(response.clone()), None);
            }
        }

        #[test]
        fn the_identity_is_the_registry_the_package_and_the_version(version in "[0-9a-z.+-]{1,16}") {
            let body = json!({ "versions": { version.clone(): {} }, "time": { version.clone(): "2026-01-01T00:00:00Z" } });
            let pad = package(Registry::Npm, "left-pad", None);
            let found = identities(&pad, &body.to_string());
            prop_assert_eq!(found, vec![format!("npm/left-pad/{version}")]);
        }
    }
}
