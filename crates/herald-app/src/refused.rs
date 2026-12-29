use herald_core::status;
use herald_flows::{Answered, refusal, unrouted, untaken};
use lunarlight_moth::Refusal;

/// What herald answers a request Moth refused as `refused`: a path herald
/// does not serve and a method it does not take in words of their own, and
/// any other in its status's fixed sentence, the reason kept for the log
/// (ADR-0007).
pub(crate) fn worded(refused: &Refusal) -> Answered {
    match refused {
        Refusal::NotFound | Refusal::Parameter { .. } => unrouted(),
        Refusal::MethodNotAllowed { .. } => untaken(),
        Refusal::TooLarge { most } => refusal(
            status::CONTENT_TOO_LARGE,
            format!("its body is larger than [server] body, {most} bytes"),
        ),
        Refusal::Late => refusal(status::REQUEST_TIMEOUT, "its body was not sent in time"),
        Refusal::Broken => refusal(
            status::BAD_REQUEST,
            "its body broke off before it was read whole",
        ),
        other => refusal(other.status().as_u16(), other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_moth::Refusal;

    use super::*;

    fn said(refused: &Refusal) -> (u16, String, Option<String>) {
        let answered = worded(refused);
        let body = String::from_utf8(answered.reply.body).unwrap();
        (answered.reply.status, body, answered.refused)
    }

    #[test]
    fn each_refusal_is_said_in_herald_s_words_and_its_reason_kept_for_the_log() {
        let unserved = (404, "herald serves no such path here".to_owned(), None);
        assert_eq!(said(&Refusal::NotFound), unserved);
        let name = "actor".to_owned();
        assert_eq!(said(&Refusal::Parameter { name }), unserved);
        let allowed = Vec::new();
        assert_eq!(
            said(&Refusal::MethodNotAllowed { allowed }),
            (
                405,
                "herald does not answer this method here".to_owned(),
                None
            )
        );
        let untaken = "herald does not take this request".to_owned();
        let logged = |why: &str| Some(why.to_owned());
        assert_eq!(
            said(&Refusal::TooLarge { most: 9 }),
            (
                413,
                untaken.clone(),
                logged("its body is larger than [server] body, 9 bytes")
            )
        );
        assert_eq!(
            said(&Refusal::Late),
            (
                408,
                untaken.clone(),
                logged("its body was not sent in time")
            )
        );
        assert_eq!(
            said(&Refusal::Broken),
            (
                400,
                untaken,
                logged("its body broke off before it was read whole")
            )
        );
        let (status, body, why) = said(&Refusal::Unwritten);
        assert_eq!(
            (status, body.as_str()),
            (500, "herald cannot answer this request now")
        );
        assert_eq!(why, Some(Refusal::Unwritten.to_string()));
    }
}
