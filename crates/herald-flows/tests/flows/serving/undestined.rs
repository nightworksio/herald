//! Commands on a destination herald has none of, and work for one, are
//! answered and change nothing.

use super::*;

#[test]
fn commands_on_a_destination_herald_has_none_of_and_work_of_no_delivery_are_answered() {
    let world = World::new(Script::default());
    for (method, path) in [
        ("POST", "/interactions/nobody"),
        ("GET", "/interactions/nobody"),
        ("PUT", "/matrix/nobody/transactions/1"),
    ] {
        let answered = world.answer(&Inbound {
            method,
            path,
            query: None,
            headers: &[],
            body: b"{}",
            peer: None,
        });
        assert!(said(&answered).0 >= 400, "{method} {path}");
        assert_eq!(answered.job, None);
    }
    let interact = || Job::Interact {
        destination: herald_core::DestinationName::new("nobody"),
        asked: Vec::new(),
    };
    assert_eq!(
        world.serving(|serving| pollster::block_on(unworked(serving, &interact()))),
        Ok(())
    );
    let Did::Interacted(interacted) = world.work(interact()) else {
        panic!("interacted");
    };
    assert_eq!(interacted, Vec::new());
    let press = Job::Press {
        pressed: Box::new(herald_core::Pressed {
            destination: herald_core::DestinationName::new("nobody"),
            workspace: None,
            place: herald_core::Place::new("C1"),
            message: "1".to_owned(),
            user: "U1".to_owned(),
            button: herald_core::OfferButton {
                verb: herald_core::Verb::Review,
                id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
                stage: herald_core::Stage::Pressed,
            },
        }),
        replying: herald_flows::Replying::new(()),
    };
    let Did::Pressed(pressing) = world.work(press) else {
        panic!("pressed");
    };
    assert_eq!(
        (pressing.answer.said.as_str(), pressing.sent),
        (
            "This button does nothing now: herald keeps no offer for this button.",
            Err("nobody takes no commands".to_owned())
        )
    );
}
