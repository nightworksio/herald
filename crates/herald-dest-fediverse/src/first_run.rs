//! How a destination of this kind is first set up (ADR-0091).

use herald_kinds::{Ask, Lands, Variant};

const TOKEN: Ask = Ask::secret(
    "token",
    "The secret that holds the account's access token",
    "HERALD_MASTODON_TOKEN",
);

/// A Mastodon destination's first way in: an account's access token on its
/// server.
pub(crate) const VARIANTS: &[Variant] = &[Variant {
    name: "token",
    described: "an account's access token, granted write:statuses, read:statuses, and profile or read:accounts",
    reads_back: true,
    asks: &[
        Ask::text(
            "server",
            "The server's base URL",
            "https://mastodon.social",
            Lands::Destination,
        ),
        TOKEN,
    ],
}];

/// What an ActivityPub actor of herald's own is previewed against: its
/// domain, the secret holding its key, and the actor a route announces as.
pub(crate) const ACTOR: Variant = Variant {
    name: "actor",
    described: "herald's own actor on its domain, signing with the key the secret holds",
    reads_back: false,
    asks: &[
        Ask::text(
            "domain",
            "The domain herald serves its actors on",
            "herald.example",
            Lands::Destination,
        ),
        Ask::secret(
            "key",
            "The secret that holds the actors' private key",
            "HERALD_ACTIVITYPUB_KEY",
        ),
        Ask::text(
            "actor",
            "The actor the route announces as",
            "herald",
            Lands::Route,
        ),
    ],
};
