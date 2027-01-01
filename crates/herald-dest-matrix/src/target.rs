//! Where Lunarlight's chat writes a Matrix request to: the route's room, as
//! the bot whose access token the destination holds.

use herald_chat::{Untaken, limits};
use herald_core::itself::USER_AGENT;
use lunarlight_chat::{Error, Target};
use lunarlight_http::Request;
use lunarlight_secret::Secret;

use crate::matrix::Matrix;

/// What the members of a message's content that herald adds are named after:
/// a post's marks, `io.nightworks.herald.marker` and
/// `io.nightworks.herald.route` (ADR-0011), and
/// `io.nightworks.herald.button`, the id of the button a reply to an answer
/// presses (ADR-0106).
const MARKING: &str = "io.nightworks.herald";

/// The room `room` of the homeserver at `homeserver`, as the account whose
/// access token is `token`, naming herald.
///
/// # Errors
///
/// Where the homeserver, the token or the room is none a request may name.
pub(crate) fn inside(
    homeserver: &str,
    token: &Secret<String>,
    room: &str,
) -> Result<Target, Error> {
    Target::matrix(homeserver, token.clone(), room)?
        .identified(USER_AGENT)
        .marking(MARKING)
}

/// The room `matrix` posts to, held to the destination's own limits and
/// naming herald.
///
/// # Errors
///
/// Where the homeserver, the token or the room is none a request may name.
pub(crate) fn placed(matrix: &Matrix) -> Result<Target, Untaken> {
    Ok(
        inside(&matrix.homeserver, &matrix.token, &matrix.route.room)?
            .limits(limits(&matrix.profile())),
    )
}

/// `request`, sent once a run: what is sent again is the step or the answer,
/// under the transaction herald gives it.
pub(crate) const fn once(mut request: Request) -> Request {
    request.repeatable = false;
    request
}
