#![allow(
    clippy::unused_async_trait_impl,
    reason = "a fake answers at once, and is written as the async trait it fakes"
)]

use herald_core::{Command, DestinationName, Measure, Place, Replies, Wording};
use lunarlight_http::{Headers, Method};
use lunarlight_secret::{SecretText, Secrets};

use super::*;
use crate::reach::tests::PLAIN;

/// A destination that takes commands and keeps every default.
#[derive(Debug, PartialEq, Eq)]
struct Plain(&'static str);

impl Interacts for Plain {
    fn api(&self) -> &str {
        self.0
    }

    fn answering(&self) -> Answering {
        Answering {
            commands: vec![Command::Latest],
            replies: Replies::default(),
            prereleases: false,
            template: None,
            wording: Wording::default(),
        }
    }

    fn room(&self) -> (Markup, Room) {
        (
            PLAIN,
            Room {
                measure: Measure::Chars,
                first: 10,
                rest: 10,
            },
        )
    }

    fn answered(
        &self,
        replying: &Replying,
        parts: &[Text],
        _public: bool,
    ) -> Result<Vec<Request>, String> {
        Ok(replying
            .of::<&'static str>()
            .map(|place| {
                parts
                    .iter()
                    .map(|_| Request::new(Method::Post, SecretText::plain(*place)))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn accepted(&self, response: &Response) -> Result<(), String> {
        (response.status == 200)
            .then_some(())
            .ok_or_else(|| format!("{} answered {}", self.0, response.status))
    }
}

struct Named;

impl Secrets for Named {
    async fn get(&self, name: &str) -> Result<Secret<String>, SecretError> {
        if name == "MISSING" {
            return Err(SecretError::Missing {
                name: name.to_owned(),
            });
        }
        Ok(Secret::named(name, "value"))
    }
}

/// An `Http` no request is to reach.
struct Unsent;

impl lunarlight_http::Http for Unsent {
    async fn send(&self, _: Request) -> Result<Response, lunarlight_http::HttpError> {
        unreachable!("an answer that signs in nowhere sends nothing to be made ready")
    }
}

fn response(status: u16) -> Response {
    Response::new(status, Headers::new(), Vec::new())
}

#[test]
fn an_interacting_destination_is_its_kind_equal_only_to_the_same_and_keeps_every_default() {
    let interacted = Interacted::new(Plain("https://plain.example"));
    assert_eq!(interacted, interacted.clone());
    assert_eq!(interacted, Interacted::new(Plain("https://plain.example")));
    assert_ne!(interacted, Interacted::new(Plain("https://other.example")));
    assert_eq!(
        interacted.of::<Plain>(),
        Some(&Plain("https://plain.example"))
    );
    assert_eq!(
        format!("{interacted:?}"),
        "Plain(\"https://plain.example\")"
    );
    assert_eq!(interacted.api(), "https://plain.example");
    assert_eq!(interacted.sessions(), None);
    assert!(!interacted.gives_roles());
    assert_eq!(interacted.role("1", "2", "3", true), None);
    assert!(interacted.session().is_none());
    assert_eq!(interacted.complete(&Replying::new(1_u8), &[]), None);
    assert_eq!(interacted.posted(Endpoint::Posted), None);
    assert_eq!(interacted.posted(Endpoint::Pushed), None);
    assert_eq!(interacted.vouching(), None);
    assert_eq!(interacted.reaches(), Base::At("https://plain.example"));
    let written = Request::new(Method::Post, SecretText::plain("https://plain.example/a"));
    assert_eq!(
        pollster::block_on(interacted.authorised(
            &Unsent,
            written.clone(),
            jiff::Timestamp::UNIX_EPOCH
        )),
        Ok(written)
    );
    let vouched = Vouched {
        claims: vec![("serviceUrl", "https://service.example/".to_owned())],
    };
    assert_eq!(
        vouched.claim("serviceUrl"),
        Some("https://service.example/")
    );
    assert_eq!(vouched.claim("aud"), None);
    assert_eq!(interacted.choices(&["herald".to_owned()]), "");
    assert_eq!(
        interacted.read(
            &DestinationName::new("plain"),
            Post {
                method: "POST",
                path: &[],
                body: b"{}",
                vouched: None,
            },
        ),
        Read::Refused("herald reads no such request here".to_owned())
    );
    assert_eq!(
        Said::ok("{}"),
        Said {
            status: 200,
            body: "{}".to_owned()
        }
    );
    assert!(interacted.answering().takes(Command::Latest));
    assert_eq!(interacted.room().0, PLAIN);
    assert_eq!(interacted.accepted(&response(200)), Ok(()));
    assert_eq!(
        interacted.accepted(&response(500)),
        Err("https://plain.example answered 500".to_owned())
    );
}

#[test]
fn where_an_answer_goes_is_its_kinds_own_and_equal_only_to_the_same_place() {
    let replying = Replying::new("https://answers.example");
    assert_eq!(replying, replying.clone());
    assert_eq!(replying, Replying::new("https://answers.example"));
    assert_ne!(replying, Replying::new("https://elsewhere.example"));
    assert_ne!(replying, Replying::new(7_u8));
    assert_eq!(replying.of::<&str>(), Some(&"https://answers.example"));
    assert_eq!(replying.of::<u8>(), None);
    assert_eq!(format!("{replying:?}"), "\"https://answers.example\"");
    let interacted = Interacted::new(Plain("https://plain.example"));
    let parts = [Text::from_parts("said".to_owned(), None)];
    assert_eq!(
        interacted
            .answered(&replying, &parts, false)
            .map(|answers| answers.len()),
        Ok(1)
    );
    assert_eq!(
        interacted.answered(&Replying::new(7_u8), &parts, false),
        Ok(Vec::new())
    );
    let asked = Asked {
        destination: DestinationName::new("plain"),
        place: Place::new("here"),
        user: "member".to_owned(),
        command: Command::Latest,
        project: None,
        share: false,
        toggles: false,
        member: None,
    };
    assert_eq!(interacted.deferred(&replying, &asked), None);
    assert_eq!(interacted.press_deferred(&replying), None);
    assert_eq!(interacted.press_answer("said", None), "said");
    let button = AnswerButton {
        id: "herald:rerun:x:done".to_owned(),
        label: "Done".to_owned(),
    };
    assert_eq!(interacted.press_answer("said", Some(&button)), "said");
    assert_eq!(interacted.press_reads(&replying), Ok(Vec::new()));
    let pressed = herald_core::Pressed {
        destination: DestinationName::new("plain"),
        workspace: None,
        place: Place::new("here"),
        message: "post".to_owned(),
        user: "member".to_owned(),
        button: herald_core::OfferButton {
            verb: herald_core::Verb::Review,
            id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
            stage: herald_core::Stage::Pressed,
        },
    };
    assert_eq!(
        interacted.press_read(pressed.clone(), replying.clone(), &[]),
        Ok((pressed, replying))
    );
}

#[test]
fn an_optional_secret_is_read_only_where_one_is_named() {
    let named = |secret: &str| SecretRef {
        secret: secret.to_owned(),
    };
    assert_eq!(
        pollster::block_on(optional(&Named, Some(&named("HERALD_KEY")))),
        Ok(Some(Secret::named("HERALD_KEY", "value")))
    );
    assert_eq!(pollster::block_on(optional(&Named, None)), Ok(None));
    assert_eq!(
        pollster::block_on(optional(&Named, Some(&named("MISSING")))),
        Err(SecretError::Missing {
            name: "MISSING".to_owned()
        })
    );
}

#[test]
fn an_answer_to_a_press_with_a_button_is_answered_as_any_where_answers_carry_none() {
    let place = Replying::new("https://plain.example/answer");
    let parts = [Text::from_parts("one".to_owned(), None)];
    let button = AnswerButton {
        id: "herald:rerun:x:done".to_owned(),
        label: "Done".to_owned(),
    };
    let answered = Plain("https://plain.example")
        .answered_with(&place, &parts, &button)
        .unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(
        answered[0].url.expose().as_str(),
        "https://plain.example/answer"
    );
}
