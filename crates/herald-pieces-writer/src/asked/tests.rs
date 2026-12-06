use super::*;

const HELD: &str = "0123456789abcdef0123456789abcdef";
const PATH: &str = "/herald/pieces/HERALD_APP_KEY";

fn bearing(token: &str) -> String {
    format!("Bearer {token}")
}

fn status_of(answer: Result<Asked<'_>, Refused>) -> u16 {
    answer.map_or_else(|refused| refused.status, |_| status::OK)
}

#[test]
fn a_put_holding_the_secret_writes_the_value_in_pieces() {
    let authorization = bearing(HELD);
    let value = "v".repeat(PIECE + 1);
    let asked = asked(
        "PUT",
        PATH,
        Some(&authorization),
        Some(HELD),
        value.as_bytes(),
    )
    .unwrap();
    assert_eq!(asked.said, "HERALD_APP_KEY is kept in 2 pieces");
    assert_eq!(
        Ok(asked.steps),
        herald_pieces::written("HERALD_APP_KEY", &value)
    );
}

#[test]
fn a_delete_holding_the_secret_removes_every_piece() {
    let authorization = bearing(HELD);
    let asked = asked("DELETE", PATH, Some(&authorization), Some(HELD), b"").unwrap();
    assert_eq!(asked.said, "the pieces of HERALD_APP_KEY are removed");
    assert_eq!(asked.steps, removed("HERALD_APP_KEY"));
}

#[test]
fn a_writer_without_a_long_enough_secret_answers_nothing() {
    let short = &HELD[..SHORTEST - 1];
    for held in [None, Some(""), Some(short)] {
        let authorization = bearing(held.unwrap_or_default());
        assert_eq!(
            asked("PUT", PATH, Some(&authorization), held, b"v"),
            Err(Refused {
                status: 503,
                reason: "the writer is given no herald_pieces_secret of at least 32 characters"
                    .to_owned(),
            })
        );
    }
    let authorization = bearing(HELD);
    assert_eq!(
        status_of(asked("PUT", PATH, Some(&authorization), Some(HELD), b"v")),
        200
    );
}

#[test]
fn a_request_without_the_secret_is_refused_before_anything_else_is_read() {
    let unheld = Err(Refused {
        status: 401,
        reason: "the request does not hold herald_pieces_secret as Authorization: Bearer"
            .to_owned(),
    });
    let other = format!("{HELD}x");
    let uppered = HELD.to_uppercase();
    for authorization in [
        None,
        Some(HELD.to_owned()),
        Some("Basic abc".to_owned()),
        Some(bearing(&other)),
        Some(bearing(&HELD[1..])),
        Some(bearing(&uppered)),
    ] {
        assert_eq!(
            asked(
                "GET",
                "/elsewhere",
                authorization.as_deref(),
                Some(HELD),
                b""
            ),
            unheld
        );
    }
    let authorization = format!("bearer {HELD}");
    assert_eq!(
        status_of(asked("DELETE", PATH, Some(&authorization), Some(HELD), b"")),
        200
    );
}

#[test]
fn a_path_that_names_no_secret_is_not_found() {
    let authorization = bearing(HELD);
    let longest = format!("{ROUTE}{}", "N".repeat(128));
    let longer = format!("{ROUTE}{}", "N".repeat(129));
    for path in [
        "/",
        ROUTE,
        "/herald/pieces",
        "/herald/round/poll",
        "/herald/pieces/HERALD-APP-KEY",
        "/herald/pieces/HERALD_APP_KEY/1",
        "/herald/pieces/HERALD_APP_KEY?x=1",
        longer.as_str(),
    ] {
        assert_eq!(
            asked("DELETE", path, Some(&authorization), Some(HELD), b""),
            Err(Refused {
                status: 404,
                reason:
                    "the writer answers /herald/pieces/<NAME> alone, NAME in letters, digits and _"
                        .to_owned(),
            }),
            "{path}"
        );
    }
    for path in [longest.as_str(), "/herald/pieces/key_2", "/herald/pieces/a"] {
        assert_eq!(
            status_of(asked("DELETE", path, Some(&authorization), Some(HELD), b"")),
            200,
            "{path}"
        );
    }
}

#[test]
fn only_put_and_delete_are_answered() {
    let authorization = bearing(HELD);
    for method in ["GET", "POST", "PATCH", "put", ""] {
        assert_eq!(
            asked(method, PATH, Some(&authorization), Some(HELD), b"v"),
            Err(Refused {
                status: 405,
                reason: "the writer answers PUT and DELETE alone".to_owned(),
            }),
            "{method}"
        );
    }
}

fn put(body: &[u8]) -> Result<Asked<'_>, Refused> {
    asked("PUT", PATH, Some(&bearing(HELD)), Some(HELD), body)
}

#[test]
fn a_put_whose_body_the_pieces_cannot_hold_is_refused() {
    assert_eq!(
        put(&[0xff]),
        Err(Refused {
            status: 400,
            reason: "the body is not UTF-8 text".to_owned(),
        })
    );
    assert_eq!(
        put(b""),
        Err(Refused {
            status: 400,
            reason: "HERALD_APP_KEY is given no value".to_owned(),
        })
    );
    let longest = "l".repeat(MOST_BODY - 1);
    assert_eq!(status_of(put(longest.as_bytes())), 200);
    let longer = "l".repeat(MOST_BODY);
    assert_eq!(
        put(longer.as_bytes()),
        Err(Refused {
            status: 400,
            reason:
                "HERALD_APP_KEY would need 17 pieces; a secret is kept in at most 16 of 1024 bytes"
                    .to_owned(),
        })
    );
}
