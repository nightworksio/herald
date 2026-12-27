use herald_core::Inbound;
use herald_kinds::Inboxes;
use lunarlight_activitypub::{Actor, Context, Ids, Inbox, Limits, Rules};
use lunarlight_http::MediaReading;
use lunarlight_signature::cavage::Bounds;

/// How herald reads another server's document of at most `most` bytes: one
/// that names no context as Activity Streams, and one served with a
/// parameter RFC 9110 does not write as its media type all the same.
#[must_use]
pub const fn rules(most: usize) -> Rules {
    Rules {
        limits: Limits::new().bytes(most),
        ids: Ids::new(),
        context: Context::Assumed,
        media: MediaReading::Lenient,
    }
}

/// The inbox herald serves on `host`, taking a delivery signed within
/// `bounds`.
#[must_use]
pub fn inbox(host: &str, bounds: &Inbound) -> Inbox {
    Inbox::new(host)
        .within(bounds.replay_window)
        .bounded(Bounds {
            covered: bounds.covered,
            ..Bounds::new()
        })
}

/// The inboxes of the actor `follower`, read from `document`, its own: each
/// on the follower's own origin, so no actor can have herald deliver
/// elsewhere. None where the document is not the follower's, or names no
/// inbox of its own origin.
#[must_use]
pub fn inboxes(document: &[u8], follower: &str) -> Option<Inboxes> {
    let actor = Actor::read(document, follower, &rules(document.len())).ok()?;
    Some(Inboxes {
        personal: actor.inbox().to_owned(),
        delivered: actor.delivered().to_owned(),
    })
}
