//! Where Lunarlight's chat writes a Mastodon request to and reads its answer
//! for: the account whose access token the destination holds.

use herald_chat::Untaken;
use herald_core::itself::USER_AGENT;
use lunarlight_chat::{Statuses, Target};
use lunarlight_url::Url;

use crate::mastodon::Mastodon;

/// The account `mastodon` posts as, naming herald, its server's URL written
/// as a request's is: a host past ASCII in its ASCII form. herald writes its
/// statuses itself, so the target says nothing of how one reads.
///
/// # Errors
///
/// Where the server or the token is none a request may name.
pub(crate) fn placed(mastodon: &Mastodon) -> Result<Target, Untaken> {
    let server = Url::parse(&mastodon.server);
    let server = server.as_ref().map_or(&*mastodon.server, Url::expose_href);
    Ok(Target::mastodon(server, mastodon.token.clone(), Statuses::new())?.identified(USER_AGENT))
}
