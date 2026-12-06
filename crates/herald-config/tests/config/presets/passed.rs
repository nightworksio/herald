//! Each key a table a preset writes takes, given in the adopting table:
//! written into the tables of the one section that takes it, refused where
//! two sections' tables take it, and listed in the settings reference.

use herald_core::merging::{Updated, Vouches};

use super::{QUEUE, REMINDERS, errors, loaded, nothing, with};

#[test]
fn a_merge_queue_preset_takes_every_key_a_merge_queue_takes() {
    let config = loaded(&with(&format!(
        "{QUEUE}updated = \"never\"\nwait = \"1h\"\nmay_fail = [\"canary\"]\nvouches = \"seen\"\n"
    )));
    let queue = &config.merge_queues["queue-queue"];
    assert_eq!(queue.updated, Updated::Never);
    assert_eq!(queue.wait, jiff::SignedDuration::from_hours(1));
    assert_eq!(queue.may_fail, ["canary"]);
    assert_eq!(queue.vouches, Vouches::Seen);
}

#[test]
fn a_key_no_table_of_a_preset_without_routes_takes_is_refused_with_every_one_they_do() {
    let errors = errors(&with(&format!("{QUEUE}stamped = \"never\"\n")));
    assert!(
        errors.contains("presets.queue.stamped: the preset takes no key \"stamped\"; it takes "),
        "{errors}"
    );
    for taken in [
        "\"branch\"",
        "\"updated\"",
        "\"update_wait\"",
        "\"may_fail\"",
    ] {
        assert!(errors.contains(taken), "{taken} in {errors}");
    }
}

#[test]
fn a_key_one_section_of_the_preset_takes_lands_in_its_tables_alone() {
    let tables = herald_config::expansion(
        "herald.toml",
        &with(&format!("{REMINDERS}bots = \"exclude\"\nmost = 5\n")),
        &nothing,
        "reviews",
    )
    .unwrap();
    assert_eq!(
        tables["views"]["reviews-reviews"]["bots"].as_str(),
        Some("exclude")
    );
    assert_eq!(
        tables["rules"]["reviews-reviews"]["most"].as_integer(),
        Some(5)
    );
    assert!(tables["rules"]["reviews-reviews"].get("bots").is_none());
    assert!(tables["routes"][0].get("most").is_none());
}

#[test]
fn a_key_the_tables_of_two_sections_take_and_none_writes_is_refused_naming_them() {
    let errors = errors(&with(&format!("{REMINDERS}release = true\n")));
    assert!(
        errors.contains(
            "presets.reviews.release: the preset's tables of \"rules\", \"views\" each take release, so it cannot tell which it is for; write them out with herald preset eject reviews"
        ),
        "{errors}"
    );
}

#[test]
fn the_settings_reference_lists_the_route_options_a_preset_writing_a_route_takes() {
    let kinds = crate::common::kinds();
    let reference = herald_config::reference(&herald_config::schema(&kinds), &kinds);
    let reminders = reference
        .split("\n### `herald:review-reminders`\n")
        .nth(1)
        .and_then(|section| section.split("\n### ").next())
        .unwrap();
    assert!(
        reminders.contains(
            "It also takes each key a table it writes takes, of [`routes`](#routes), [`rules`](#rules), [`views`](#views), written into each such table."
        ),
        "{reminders}"
    );
    let discord = reminders
        .lines()
        .find(|line| line.starts_with("| `discord` | "))
        .unwrap();
    assert!(discord.contains("`channel`"), "{discord}");
    let queue = reference
        .split("\n### `herald:merge-queue-small-team`\n")
        .nth(1)
        .and_then(|section| section.split("\n### ").next())
        .unwrap();
    assert!(
        queue.contains("of [`merge_queues`](#merge_queues),"),
        "{queue}"
    );
    assert!(!queue.contains("| `discord` | "), "{queue}");
}

#[test]
fn the_settings_reference_lists_no_route_options_where_no_destination_kind_takes_any() {
    let reference = herald_config::reference("{}", &herald_config::Kinds::new());
    assert!(reference.contains("of [`routes`](#routes),"), "{reference}");
    assert!(
        !reference.contains("Its routes take their destination kind's own route options too"),
        "{reference}"
    );
}
