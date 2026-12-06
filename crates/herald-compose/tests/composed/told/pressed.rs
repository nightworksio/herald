use herald_compose::told;
use herald_config::Level;
use herald_core::{DestinationName, Place};
use herald_flows::{Answer, Did, Job};

use super::{did, levels};

#[test]
fn a_press_says_where_it_was_answered_or_why_it_was_not() {
    let pressed = herald_core::Pressed {
        destination: DestinationName::new("chat"),
        workspace: Some("T1".to_owned()),
        place: Place::new("100"),
        message: "1.2".to_owned(),
        user: "ana".to_owned(),
        button: herald_core::OfferButton {
            verb: herald_core::Verb::Review,
            id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
            stage: herald_core::Stage::Pressed,
        },
    };
    let pressing = |trouble: Option<&str>, sent: Result<(), String>| {
        told::worked(&did(Did::Pressed(Box::new(herald_flows::Pressing {
            pressed: pressed.clone(),
            answer: Answer {
                said: "Review it.".to_owned(),
                public: false,
                trouble: trouble.map(str::to_owned),
                button: None,
            },
            sent,
        }))))
    };
    let answered = pressing(None, Ok(()));
    assert_eq!(answered, ["chat: a press of review was answered in 100"]);
    assert_eq!(levels(&answered), [Level::Info]);
    let troubled = pressing(Some("down"), Ok(()));
    assert_eq!(
        troubled,
        ["chat: a press of review could not be answered: down"]
    );
    assert_eq!(levels(&troubled), [Level::Error]);
    let unsent = pressing(None, Err("refused".to_owned()));
    assert_eq!(
        unsent,
        ["chat: the answer to a press of review could not be sent: refused"]
    );
    assert_eq!(levels(&unsent), [Level::Error]);
    assert_eq!(
        told::unworked(
            &Job::Press {
                pressed: Box::new(pressed),
                replying: herald_kinds::Replying::new(()),
            },
            &Ok(())
        ),
        "herald stopped before it worked a press on chat"
    );
}
