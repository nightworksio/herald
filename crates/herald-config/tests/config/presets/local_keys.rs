//! The route keys a local preset writes, and those it does not (ADR-0092
//! decision 4).

use super::{ADOPT_TEAM, TEAM, local, with};

#[test]
fn a_local_preset_writes_how_a_route_treats_its_posts_and_its_destination_kind_s_options() {
    let file = TEAM.replace(
        "template = \"notes\"",
        "template = \"notes\"\nchannel = \"1566200000000000999\"\npin = false\nedits = \"release\"\nwithdraw = \"delete\"\nlate_release = \"post\"\nthread = { name = \"{{ event.project }}\" }",
    );
    let adopting = ADOPT_TEAM.replace("channel = \"1566200000000000100\"\n", "");
    let config = local(&with(&adopting), &file).unwrap();
    let route = &config.routes[0];
    assert!(
        format!("{:?}", route.options).contains("1566200000000000999"),
        "{:?}",
        route.options
    );
    let mentioning = TEAM.replace(
        "template = \"notes\"",
        "template = \"notes\"\nmentions = { nobody = true }",
    );
    let refused = local(&with(ADOPT_TEAM), &mentioning).unwrap_err();
    assert!(
        !refused.contains("a local preset does not write"),
        "{refused}"
    );
    assert!(refused.contains("mentions"), "{refused}");
}

#[test]
fn a_local_preset_does_not_say_where_a_route_its_adopting_table_trusts_posts() {
    for trusting in [
        "private = true",
        "vouch_unchecked = true",
        "viewers = [\"1566200000000000300\"]",
    ] {
        let file = TEAM.replace(
            "template = \"notes\"",
            "template = \"notes\"\nchannel = \"1566200000000000999\"",
        );
        let adopting = ADOPT_TEAM.replace(
            "channel = \"1566200000000000100\"\n",
            &format!("{trusting}\n"),
        );
        let errors = local(&with(&adopting), &file).unwrap_err();
        assert!(
            errors.contains("presets.team.channel: ./team.toml:7:1: a local preset does not write channel of a route its adopting table states what herald trusts of: it decides where the route's posts go"),
            "{trusting}: {errors}"
        );
        assert!(!errors.contains("1566200000000000999"), "{errors}");
    }
}

#[test]
fn a_local_preset_still_writes_no_destination_trust_act_or_section_beyond_its_own() {
    for (written, key, why) in [
        (
            "destination = \"discord\"",
            "destination",
            "it decides which destination the route posts to",
        ),
        (
            "crosspost = [\"discord\"]",
            "crosspost",
            "it decides which destination the route posts to",
        ),
        (
            "living = true",
            "living",
            "it decides which destination the route posts to",
        ),
        (
            "private = true",
            "private",
            "it states what herald trusts of the route's place",
        ),
        (
            "vouch_unchecked = true",
            "vouch_unchecked",
            "it states what herald trusts of the route's place",
        ),
        (
            "viewers = [\"1566200000000000300\"]",
            "viewers",
            "it states what herald trusts of the route's place",
        ),
        ("act = true", "act", "it lets the route act on the forge"),
        (
            "offer_lasts = \"1d\"",
            "offer_lasts",
            "it lets the route act on the forge",
        ),
        (
            "act_says_login = true",
            "act_says_login",
            "it decides what the route's place is told of a press that acted on the forge",
        ),
        (
            "act_line = \"none\"",
            "act_line",
            "it decides what the route's place is told of a press that acted on the forge",
        ),
        (
            "unheard = 1",
            "unheard",
            "and each destination kind's own route options of a routes table",
        ),
    ] {
        let file = TEAM.replace(
            "template = \"notes\"",
            &format!("template = \"notes\"\n{written}"),
        );
        let errors = local(&with(ADOPT_TEAM), &file).unwrap_err();
        assert!(
            errors.contains(&format!(
                "./team.toml:7:1: a local preset does not write {key}: "
            )) && errors.contains(why),
            "{key}: {errors}"
        );
    }
    for section in [
        "[files]\nallowed = [\"/etc\"]\n",
        "[destinations.other]\nkind = \"discord\"\ntoken = { secret = \"X\" }\n",
        "[sources.other]\nkind = \"github\"\nrepository = \"a/b\"\n",
    ] {
        let errors = local(&with(ADOPT_TEAM), &format!("{TEAM}\n{section}")).unwrap_err();
        assert!(
            errors.contains("a local preset writes \"routes\", \"templates\", \"views\", \"reports\", \"rules\" only; give"),
            "{section}: {errors}"
        );
    }
}

#[test]
fn a_local_preset_s_table_beside_its_routes_takes_its_own_keys_and_no_destination_kind_s() {
    let file = TEAM.replace(
        "body = \"{{ event.body }}\"",
        "body = \"{{ event.body }}\"\nunheard = 1",
    );
    let errors = local(&with(ADOPT_TEAM), &file).unwrap_err();
    assert!(
        errors.contains("a local preset does not write unheard: ")
            && errors.contains(" of a templates table"),
        "{errors}"
    );
    assert!(
        !errors.contains("each destination kind's own route options"),
        "{errors}"
    );
}

#[test]
fn each_destination_kind_names_every_key_its_routes_take_and_those_a_local_preset_may_not_write() {
    let shown: Vec<(&str, Vec<String>, &[&str])> = crate::common::kinds()
        .preset_route_options()
        .into_iter()
        .map(|kind| (kind.kind, kind.taken, kind.refuses))
        .collect();
    let taken = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
    let none: &[&str] = &[];
    assert_eq!(
        shown,
        [
            (
                "discord",
                taken(&["channel", "forum", "subscribe", "viewers"]),
                &["viewers"][..]
            ),
            (
                "mastodon",
                taken(&[
                    "content_warning",
                    "language",
                    "limit",
                    "link_length",
                    "title",
                    "visibility"
                ]),
                none
            ),
            ("matrix", taken(&["room"]), none),
            ("slack", taken(&["channel", "subscribe"]), none),
            (
                "teams",
                taken(&["conversation", "subscribe", "threads"]),
                none
            ),
            (
                "email",
                taken(&["bcc", "cc", "separately", "to"]),
                &["to", "cc", "bcc"][..]
            ),
            (
                "activitypub",
                taken(&["actor", "content_warning", "language", "visibility"]),
                none
            ),
            ("herald", taken(&[]), none),
            ("herald-push", taken(&[]), none),
        ]
    );
}

fn quieted(quiet: &str) -> String {
    TEAM.replace(
        "template = \"notes\"",
        &format!("template = \"notes\"\nquiet = {quiet}"),
    )
}

const DESTINATION_QUIET: &str = "\n[destinations.discord.quiet]\nbetween = [\"19:00\", \"08:00\"]\nurgent = [\"alert\", \"run\"]\n";

#[test]
fn a_preset_s_quiet_hours_take_no_kind_out_of_urgent() {
    let errors = local(&with(ADOPT_TEAM), &silenced_preset()).unwrap_err();
    assert!(
        errors.contains("herald.toml:15:1 presets.team.quiet.urgent: ./team.toml:7:50: a preset takes nothing out of urgent: it would hold \"alert\", which the route announces at once without the preset's quiet hours; keep \"alert\" in urgent, or give quiet in the adopting table in herald.toml"),
        "{errors}"
    );
    let unsaid = quieted("[{ between = [\"19:00\", \"08:00\"] }]");
    let errors = local(&with(&format!("{ADOPT_TEAM}{DESTINATION_QUIET}")), &unsaid).unwrap_err();
    assert!(
        errors.contains("presets.team.quiet.urgent: ./team.toml:7:22: a preset takes nothing out of urgent: it would hold \"run\","),
        "{errors}"
    );
    assert!(!errors.contains("\"alert\""), "{errors}");
    let matched = DESTINATION_QUIET.replace(
        "urgent = [\"alert\", \"run\"]",
        "urgent = [\"alert\", { projects = [\"herald\"] }]",
    );
    let errors = local(&with(&format!("{ADOPT_TEAM}{matched}")), &unsaid).unwrap_err();
    assert!(
        errors.contains("a preset takes nothing out of urgent: it would hold \"a match\","),
        "{errors}"
    );
}

#[test]
fn a_preset_s_quiet_hours_add_urgent_kinds_or_keep_none_and_the_adopting_table_decides_freely() {
    let kept =
        quieted("{ between = [\"19:00\", \"08:00\"], urgent = [\"run\", \"alert\", \"issue\"] }");
    let config = local(&with(&format!("{ADOPT_TEAM}{DESTINATION_QUIET}")), &kept).unwrap();
    let quiet = config.routes[0].route.delivery.quiet.as_ref().unwrap();
    assert_eq!(
        quiet.urgent,
        [
            herald_core::Kind::RUN,
            herald_core::Kind::ALERT,
            herald_core::Kind::ISSUE
        ]
        .map(herald_core::Urgent::Kind)
    );
    let alone = quieted("{ between = [\"19:00\", \"08:00\"] }");
    let config = local(&with(ADOPT_TEAM), &alone).unwrap();
    let quiet = config.routes[0].route.delivery.quiet.as_ref().unwrap();
    assert_eq!(
        quiet.urgent,
        [herald_core::Urgent::Kind(herald_core::Kind::ALERT)]
    );
    let off = local(
        &with(&format!("{ADOPT_TEAM}{DESTINATION_QUIET}")),
        &quieted("false"),
    )
    .unwrap();
    assert_eq!(off.routes[0].route.delivery.quiet, None);
    let adopting = ADOPT_TEAM.replace(
        "channel = \"1566200000000000100\"\n",
        "channel = \"1566200000000000100\"\nquiet = { between = [\"19:00\", \"08:00\"], urgent = [] }\n",
    );
    let config = local(&with(&adopting), &silenced_preset()).unwrap();
    let quiet = config.routes[0].route.delivery.quiet.as_ref().unwrap();
    assert_eq!(quiet.urgent, Vec::<herald_core::Urgent>::new());
}

fn silenced_preset() -> String {
    quieted("{ between = [\"19:00\", \"08:00\"], urgent = [] }")
}

#[test]
fn a_key_the_adopting_table_gives_lands_only_in_the_preset_s_tables_that_write_it() {
    let file = TEAM.replace(
        "\n[templates.notes]",
        "\n[[routes]]\nid = \"every\"\ntemplate = \"notes\"\n\n[templates.notes]",
    );
    let adopting = format!("{ADOPT_TEAM}kinds = [\"release\"]\n");
    let config = local(&with(&adopting), &file).unwrap();
    let kinds: Vec<(&str, usize)> = config
        .routes
        .iter()
        .map(|route| (route.route.id.as_str(), route.route.filter.kinds.len()))
        .collect();
    assert_eq!(kinds, [("team-notes", 1), ("team-every", 0)]);
}
