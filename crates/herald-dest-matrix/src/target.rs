//! Where Lunarlight's chat writes a Matrix request to: the route's room, as
//! the bot whose access token the destination holds.

use herald_chat::{Untaken, limits};
use herald_core::itself::USER_AGENT;
use lunarlight_chat::Target;
use lunarlight_http::Request;

use crate::matrix::Matrix;
use crate::request::segment;

/// What the members of a post's content that carry its marks are named
/// after: `io.nightworks.herald.marker` and `io.nightworks.herald.route`
/// (ADR-0011).
const MARKING: &str = "io.nightworks.herald";

/// The room `matrix` posts to, held to the destination's own limits and
/// naming herald.
///
/// # Errors
///
/// Where the homeserver, the token or the room is none a request may name.
pub(crate) fn placed(matrix: &Matrix) -> Result<Target, Untaken> {
    let room = &matrix.route.room;
    segment(room)?;
    Ok(
        Target::matrix(&matrix.homeserver, matrix.token.clone(), room)?
            .identified(USER_AGENT)
            .limits(limits(&matrix.profile()))
            .marking(MARKING)?,
    )
}

/// `request`, sent once a run: what is sent again is the step, under the
/// transaction the ledger gives it.
pub(crate) const fn once(mut request: Request) -> Request {
    request.repeatable = false;
    request
}
