//! A press of a button that acts, answered for the presser alone: the
//! offer it names read and bound to its post, its workspace and its expiry,
//! the presser found among the people the operator names, and the pull
//! request's review page given (ADR-0098).

use herald_config::Config;
use herald_core::{Pressed, Said, Unbound, Verb};
use herald_ports::{Actions, Clock, Store};

use crate::announce::Ports;
use crate::command_answers::{Answer, wording};
use crate::prepare::Connected;

/// What herald answers `pressed`, made on a destination of `connected`,
/// with what the store of `ports` keeps.
pub async fn press<S: Store, C: Clock, G, H>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    pressed: &Pressed,
) -> Answer {
    let wording = wording(connected, &pressed.destination);
    let told = |said: Said| Answer {
        said: wording.say(&said),
        public: false,
        trouble: None,
    };
    let unavailable = |trouble: String| Answer {
        said: wording.say(&Said::Unavailable),
        public: false,
        trouble: Some(trouble),
    };
    let Some(actions) = ports.store.actions() else {
        return unavailable("the store keeps no offer a press could name".to_owned());
    };
    let offer = match actions.offer(&pressed.offered.id).await {
        Ok(Some(kept)) if kept.value.verb == pressed.offered.verb => kept.value,
        Ok(_) => return told(Said::Unpressed(Unbound::Unknown)),
        Err(error) => return unavailable(format!("its offer could not be read: {error}")),
    };
    if let Err(unbound) = offer.reached(pressed, ports.clock.now()) {
        return told(Said::Unpressed(unbound));
    }
    let known = config
        .people
        .on(&pressed.destination, &pressed.user)
        .and_then(|(_, person)| person.forge.get(&offer.target.host));
    if known.is_none() {
        return told(Said::Unpeopled(offer.target.host));
    }
    match offer.verb {
        Verb::Review => told(Said::Review {
            repository: offer.target.repository,
            number: offer.target.number,
            page: offer.target.page,
        }),
    }
}
