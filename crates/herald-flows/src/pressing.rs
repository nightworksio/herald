//! A press of a button that acts, answered for the presser alone: the
//! offer it names read and bound to its post, its workspace and its expiry,
//! the presser found among the people the operator names, and the pull
//! request's review page given (ADR-0098). Each press is kept in the
//! activity record (ADR-0099).

use herald_config::Config;
use herald_core::{Happening, OnPull, PressAnswer, Pressed, Said, Target, Unbound, Verb};
use herald_ports::{Actions, Clock, Store};

use crate::announce::Ports;
use crate::command_answers::{Answer, wording};
use crate::prepare::Connected;
use crate::recorded::recorded;

/// What herald answers `pressed`, made on a destination of `connected`,
/// with what the store of `ports` keeps.
pub async fn press<S: Store, C: Clock, G, H>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    pressed: &Pressed,
) -> Answer {
    let (answer, kept) = answered(config, connected, ports, pressed).await;
    let did = Happening::Press {
        destination: pressed.destination.as_str().to_owned(),
        workspace: pressed.workspace.clone(),
        chat: pressed.user.clone(),
        verb: pressed.offered.verb,
        login: kept.login,
        pull: kept.pull,
        answer: kept.answer,
    };
    recorded(config, ports, did).await;
    answer
}

/// What a press's entry keeps of how it was answered.
struct Kept {
    answer: PressAnswer,
    login: Option<String>,
    pull: Option<OnPull>,
}

impl Kept {
    const fn bare(answer: PressAnswer) -> Self {
        Self {
            answer,
            login: None,
            pull: None,
        }
    }
}

fn on_pull(target: &Target) -> OnPull {
    OnPull {
        host: target.host.clone(),
        repository: target.repository.clone(),
        number: target.number,
        head: target.head.clone(),
    }
}

async fn answered<S: Store, C: Clock, G, H>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    pressed: &Pressed,
) -> (Answer, Kept) {
    let wording = wording(connected, &pressed.destination);
    let told = |said: Said| Answer {
        said: wording.say(&said),
        public: false,
        trouble: None,
    };
    let unavailable = |trouble: String| {
        let answer = Answer {
            said: wording.say(&Said::Unavailable),
            public: false,
            trouble: Some(trouble),
        };
        (answer, Kept::bare(PressAnswer::Unavailable))
    };
    let Some(actions) = ports.store.actions() else {
        return unavailable("the store keeps no offer a press could name".to_owned());
    };
    let offer = match actions.offer(&pressed.offered.id).await {
        Ok(Some(kept)) => kept.value,
        Ok(None) => {
            let unbound = Unbound::Unknown;
            return (told(Said::Unpressed(unbound)), Kept::bare(unbound.into()));
        }
        Err(error) => return unavailable(format!("its offer could not be read: {error}")),
    };
    let pull = Some(on_pull(&offer.target));
    if let Err(unbound) = offer.reached(pressed, ports.clock.now()) {
        let kept = Kept {
            pull,
            ..Kept::bare(unbound.into())
        };
        return (told(Said::Unpressed(unbound)), kept);
    }
    let login = config
        .people
        .on(&pressed.destination, &pressed.user)
        .and_then(|(_, person)| person.forge.get(&offer.target.host))
        .cloned();
    if login.is_none() {
        let kept = Kept {
            pull,
            ..Kept::bare(PressAnswer::Unpeopled)
        };
        return (told(Said::Unpeopled(offer.target.host)), kept);
    }
    let kept = Kept {
        answer: PressAnswer::Given,
        login,
        pull,
    };
    match offer.verb {
        Verb::Review => (
            told(Said::Review {
                repository: offer.target.repository,
                number: offer.target.number,
                page: offer.target.page,
            }),
            kept,
        ),
    }
}
