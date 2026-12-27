//! Whatever another server sends as an actor's or a key's document, or as
//! an activity, reading it answers or refuses: a key herald takes is held by
//! the actor its id names, or claimed by an owner on the key's own origin;
//! every inbox herald delivers to is on the follower's own origin; and an
//! undo herald takes is the sender's own.

#![no_main]

use herald_dest_fediverse::{InboxActivity, asked, inboxes, rules};
use libfuzzer_sys::fuzz_target;
use lunarlight_activitypub::{Found, document_of, key};

fuzz_target!(|data: &[u8]| {
    let (named, body) = match data.iter().position(|&byte| byte == 0) {
        Some(at) => (&data[..at], &data[at + 1..]),
        None => (&[][..], data),
    };
    let named = String::from_utf8_lossy(named);
    let rules = rules(body.len());
    match key(body, &named, &rules) {
        Ok(Found::Held(owned)) => assert_eq!(owned.actor(), document_of(&named)),
        Ok(Found::Claimed(claimed)) => {
            assert!(rules.ids.same_origin(claimed.owner(), &named));
            let _ = claimed.confirm(body, &rules);
        }
        Err(_) => {}
    }
    if let Some(found) = inboxes(body, &named) {
        assert!(rules.ids.same_origin(&found.personal, &named));
        assert!(rules.ids.same_origin(&found.delivered, &named));
    }
    if let InboxActivity::Undo { follower, .. } = asked(body, &named) {
        assert_eq!(follower, named);
    }
});
