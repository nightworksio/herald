//! What a request asks of the writer, and the steps that do it.

use herald_core::{bearer, status};
use herald_pieces::{MOST, PIECE, Step, removed, written};
use lunarlight_secret::same;

/// Where the writer answers: this, then herald's name of a secret.
pub const ROUTE: &str = "/pieces/";

/// The Spin variable that holds the writer's own secret.
pub const SECRET: &str = "herald_pieces_secret";

/// The fewest bytes the writer's own secret holds.
pub const SHORTEST: usize = 32;

/// The most bytes of a body the writer reads: one more than the longest
/// value the pieces hold, so a longer one is seen to be longer.
pub const MOST_BODY: usize = MOST * PIECE + 1;

/// The longest name of a secret the writer takes.
const LONGEST_NAME: usize = 128;

/// What a request asks: the steps that do it, in order, and what the
/// writer says once they are done.
#[derive(Debug, PartialEq, Eq)]
pub struct Asked<'a> {
    /// The steps, in order.
    pub steps: Vec<Step<'a>>,
    /// What the writer says once they are done.
    pub said: String,
}

/// A request the writer refuses: the status it answers and why.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    /// The status.
    pub status: u16,
    /// Why.
    pub reason: String,
}

fn refused(status: u16, reason: impl Into<String>) -> Refused {
    Refused {
        status,
        reason: reason.into(),
    }
}

/// What a request with `method` on `path`, carrying `authorization` and
/// `body`, asks of a writer holding `held` as its own secret.
///
/// # Errors
///
/// Where the writer holds no secret of at least [`SHORTEST`] bytes, the
/// request does not carry it as `Authorization: Bearer`, the path names no
/// secret, the method is neither `PUT` nor `DELETE`, or a `PUT`'s body is
/// not a value the pieces hold.
pub fn asked<'a>(
    method: &str,
    path: &str,
    authorization: Option<&str>,
    held: Option<&str>,
    body: &'a [u8],
) -> Result<Asked<'a>, Refused> {
    let Some(held) = held.filter(|held| held.len() >= SHORTEST) else {
        return Err(refused(
            status::UNAVAILABLE,
            format!("the writer is given no {SECRET} of at least {SHORTEST} characters"),
        ));
    };
    let presented = authorization.and_then(bearer);
    if !presented.is_some_and(|presented| same(held.as_bytes(), presented.as_bytes())) {
        return Err(refused(
            status::UNAUTHORIZED,
            format!("the request does not hold {SECRET} as Authorization: Bearer"),
        ));
    }
    let Some(name) = path.strip_prefix(ROUTE).filter(|name| named(name)) else {
        return Err(refused(
            status::NOT_FOUND,
            format!("the writer answers {ROUTE}<NAME> alone, NAME in letters, digits and _"),
        ));
    };
    match method {
        "PUT" => {
            let value = std::str::from_utf8(body)
                .map_err(|_| refused(status::BAD_REQUEST, "the body is not UTF-8 text"))?;
            let steps =
                written(name, value).map_err(|reason| refused(status::BAD_REQUEST, reason))?;
            let pieces = steps
                .iter()
                .filter(|step| matches!(step, Step::Set(..)))
                .count();
            Ok(Asked {
                steps,
                said: format!("{name} is kept in {pieces} pieces"),
            })
        }
        "DELETE" => Ok(Asked {
            steps: removed(name),
            said: format!("the pieces of {name} are removed"),
        }),
        _ => Err(refused(
            status::METHOD_NOT_ALLOWED,
            "the writer answers PUT and DELETE alone",
        )),
    }
}

/// Whether `name` names a secret: letters, digits and `_`, no longer than
/// [`LONGEST_NAME`].
fn named(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[cfg(test)]
mod tests;
