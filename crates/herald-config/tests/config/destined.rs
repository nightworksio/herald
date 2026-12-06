//! The config `herald preview --destination` renders against (ADR-0095
//! decision 3): a destination of the kind named, reached the way the kind
//! is previewed, and a route to it of each kind herald announces, each
//! naming that kind's shipped template.

use herald_config::{KIND_TEMPLATES, announcing, destined, load};
use herald_core::{Kind, KindSpecs, TemplateName};
use herald_dest_fediverse::ActorRouteOptions;

#[test]
fn each_destination_kind_that_renders_is_previewed_with_a_route_of_each_kind_from_its_source() {
    let kinds = crate::common::kinds();
    assert_eq!(
        kinds.previewed(),
        [
            "discord",
            "mastodon",
            "matrix",
            "slack",
            "teams",
            "email",
            "activitypub"
        ]
    );
    let specs = KindSpecs::default();
    for name in kinds.previewed() {
        let text = destined(name, &kinds).unwrap();
        let config = load("herald.toml", &text, &|_| Err(String::new()), &kinds)
            .unwrap_or_else(|errors| panic!("{name}: {errors}\n{text}"));
        assert_eq!(config.routes.len(), KIND_TEMPLATES.len(), "{name}");
        for (route, template) in config.routes.iter().zip(KIND_TEMPLATES) {
            let kind = template.kind;
            assert_eq!(route.route.id.as_str(), kind.as_str(), "{name}");
            assert_eq!(
                route
                    .route
                    .rendering
                    .as_ref()
                    .and_then(herald_core::Rendering::template),
                Some(&TemplateName::new(format!("herald:{kind}"))),
                "{name}"
            );
            assert_eq!(
                route
                    .route
                    .filter
                    .sources
                    .iter()
                    .map(herald_core::SourceName::as_str)
                    .collect::<Vec<_>>(),
                [announcing(kind)],
                "{name} {kind}"
            );
            assert_eq!(
                (route.stated, route.private),
                (specs.get(kind).unwrap().private, false),
                "{name} {kind}"
            );
        }
        assert!(
            text.contains(&format!("[destinations.{name}]\nkind = \"{name}\"\n")),
            "{text}"
        );
    }
    let actor = destined("activitypub", &kinds).unwrap();
    let config = load("herald.toml", &actor, &|_| Err(String::new()), &kinds).unwrap();
    assert!(config.routes.iter().all(|route| {
        route
            .options
            .of::<ActorRouteOptions>()
            .is_some_and(|options| options.actor == "herald")
    }));
}

#[test]
fn a_kind_that_renders_no_template_or_is_unknown_is_previewed_with_no_config() {
    let kinds = crate::common::kinds();
    for name in ["herald", "herald-push", "carrier-pigeon"] {
        assert_eq!(destined(name, &kinds), None, "{name}");
    }
}

#[test]
fn each_kind_s_events_come_from_the_source_announcing_it() {
    assert_eq!(
        [
            Kind::RELEASE,
            Kind::PACKAGE_VERSION,
            Kind::FEED_ENTRY,
            Kind::MESSAGE,
            Kind::REPORT,
            Kind::NUDGE,
            Kind::RERUN,
            Kind::DEQUEUED,
            Kind::READINESS,
            Kind::ALERT,
        ]
        .iter()
        .map(announcing)
        .collect::<Vec<_>>(),
        [
            "gate", "image", "blog", "ci", "daily", "nudges", "flaky", "left", "ready", "gate"
        ]
    );
}
