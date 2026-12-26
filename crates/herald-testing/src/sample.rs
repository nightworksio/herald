//! The sample every destination's fixtures announce.

use herald_core::{
    Announcement, Button, CHANGELOG_LINK, Delivery, Identity, Key, Marker, Marks, Mentions,
    Pinning, RELEASE_LINK, RoleId, RouteId, Text, Thread, Title,
};

/// The route every destination's fixtures announce through.
pub const ROUTE: &str = "php-mutation-gate-releases";

/// The marker the sample announcement carries.
#[must_use]
pub fn marker() -> Marker {
    Marker::of(&[0xa5; 32])
}

/// The marker every post of the sample route carries.
#[must_use]
pub fn route_marker() -> Marker {
    Marker::of(&[0xb6; 32])
}

/// The announcement every destination's fixtures send: php-mutation-gate
/// v0.1.0, in two parts, threaded and linked.
#[must_use]
pub fn announcement() -> Announcement {
    Announcement {
        key: Key::derive(
            &RouteId::new(ROUTE),
            &Identity::new("github.com/1066469473/v0.1.0"),
        ),
        marks: Marks {
            route: route_marker(),
            announcement: marker(),
        },
        route: RouteId::new(ROUTE),
        project: "php-mutation-gate".to_owned(),
        title: Title::new("📦 php-mutation-gate v0.1.0"),
        markdown: "## Added\n\n- the gate\n".to_owned(),
        parts: vec![
            Text::from_parts("## Added".to_owned(), None),
            Text::from_parts("- the gate".to_owned(), None),
        ],
        thread: Some("php-mutation-gate v0.1.0".to_owned()),
        link: Some(
            "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0".to_owned(),
        ),
        buttons: vec![
            Button {
                name: RELEASE_LINK.to_owned(),
                label: None,
                url: "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0"
                    .to_owned(),
            },
            Button {
                name: CHANGELOG_LINK.to_owned(),
                label: None,
                url: "https://github.com/nightworksio/php-mutation-gate/blob/v0.1.0/CHANGELOG.md"
                    .to_owned(),
            },
        ],
        prerelease: false,
        occurred: jiff::Timestamp::constant(1_793_448_000, 0),
        replaces: None,
        mentioned: Vec::new(),
        mentioned_after: Vec::new(),
        named: None,
        acts: None,
    }
}

/// The sample announcement cut in two by a destination that cuts its
/// Markdown itself and whose first message takes `text` characters: a
/// paragraph filling that message, then "- the gate".
#[must_use]
pub fn in_two(text: usize) -> Announcement {
    Announcement {
        markdown: format!("{}\n\n- the gate\n", "a".repeat(text)),
        ..announcement()
    }
}

/// Every step of the sample announcement: crossposted, threaded, pinned in
/// place of the route's earlier pin, and pinging `role`.
#[must_use]
pub fn delivery(role: &str) -> Delivery {
    Delivery {
        crosspost: true,
        thread: Some(Thread {
            name: String::new(),
            archive_after: None,
            lock_after: None,
        }),
        pin: Some(Pinning::Markers),
        mentions: Mentions {
            roles: vec![RoleId::new(role)],
            subscribers: false,
            people: None,
        },
        ..Delivery::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_happened_at_noon_on_the_last_day_of_october_2026() {
        assert_eq!(announcement().occurred.to_string(), "2026-10-31T12:00:00Z");
        assert_eq!(announcement().marks.announcement, marker());
        assert_eq!(announcement().marks.route, route_marker());
    }

    #[test]
    fn the_announcement_cut_in_two_fills_its_first_message_then_lists_the_gate() {
        let cut = in_two(3);
        assert_eq!(cut.markdown, "aaa\n\n- the gate\n");
        assert_eq!(cut.title, announcement().title);
    }

    #[test]
    fn the_sample_delivery_crossposts_threads_pins_in_place_and_pings_its_role() {
        let delivery = delivery("1");
        assert!(delivery.crosspost);
        assert_eq!(
            delivery.thread,
            Some(Thread {
                name: String::new(),
                archive_after: None,
                lock_after: None,
            })
        );
        assert_eq!(delivery.pin, Some(Pinning::Markers));
        assert_eq!(delivery.mentions.roles, [RoleId::new("1")]);
        assert!(!delivery.mentions.subscribers);
    }
}
