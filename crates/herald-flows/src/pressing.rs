//! A press of a button that acts, answered for the presser alone: the
//! offer it names read and bound to its post, its workspace and its expiry,
//! the presser found among the people the operator names, and the pull
//! request's review page given where its source approves by the page, or,
//! for each other verb and for Review where its source approves as the
//! person, the presser signed in at the forge through its device flow,
//! their login and role read right before the step, the offer taken in
//! hand once by compare-and-set, and the step taken (ADR-0098, ADR-0105);
//! or, where its source approves with stored tokens, the presser's token
//! handed over or used once they confirm (ADR-0110).
//! Each press is kept in the activity record (ADR-0099).

use herald_config::Config;
use herald_core::{
    AnswerButton, Confirm, Doing, Happening, OnPull, PressAnswer, Pressed, Said, Stage, Target,
    Unbound, Verb, Wording,
};
use herald_ports::{Actions, Base, Store};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::DynSecrets;

use crate::announce::Ports;
use crate::command_answers::{Answer, wording};
use crate::prepare::Connected;
use crate::recorded::recorded;

mod herald;
mod queuing;
mod signing;
mod steps;
mod stored;

pub(crate) use stored::HAND_OVER;
mod telling;

/// Why a press that signs in is refused on a host that reads no write
/// credential for presses.
pub const PRESSLESS: &str = "this host takes no press that signs in at the forge; press it where herald server, or a serverless or wasi:http host, takes the destination's interactions";

/// What approves a Review press's pull request other than by a sign-in at
/// the press, with the source it is read through.
enum ReviewApprover {
    /// The presser's stored token (ADR-0110).
    Stored(
        herald_core::SourceName,
        std::sync::Arc<dyn herald_kinds::TokenApprover>,
    ),
    /// herald's bot (ADR-0111).
    Herald(
        herald_core::SourceName,
        std::sync::Arc<dyn herald_kinds::BotApprover>,
    ),
}

/// What makes a connection reaching only one base.
pub(crate) type Connect<'a, H> = &'a dyn Fn(Base<'_>) -> Result<H, String>;

/// What a press that signs in at the forge reaches beside a run's own
/// connections: the host's secrets, and a connection made for each base.
pub struct Presses<'a, H> {
    /// The host's secrets.
    pub secrets: &'a dyn DynSecrets,
    /// A connection reaching only `base`.
    pub connect: Connect<'a, H>,
}

impl<H> std::fmt::Debug for Presses<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Presses").finish_non_exhaustive()
    }
}

/// What herald answers `pressed`, made on a destination of `connected`,
/// with what the store of `ports` keeps, signing in through `pressing`
/// where the host reads write credentials for presses.
pub async fn press<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    pressing: Option<&Presses<'_, H>>,
    pressed: &Pressed,
) -> Answer {
    let pressed_with = Press {
        config,
        connected,
        ports,
        pressing,
        pressed,
        wording: wording(connected, &pressed.destination),
    };
    let (answer, kept) = pressed_with.answered().await;
    let did = Happening::Press {
        destination: pressed.destination.as_str().to_owned(),
        workspace: pressed.workspace.clone(),
        chat: pressed.user.clone(),
        verb: pressed.button.verb,
        login: kept.login,
        signed_in: kept.signed_in,
        job: kept.job,
        pull: kept.pull,
        answer: kept.answer,
    };
    recorded(ports, did);
    answer
}

/// What a press's entry keeps of how it was answered.
#[derive(Debug)]
struct Kept {
    answer: PressAnswer,
    login: Option<String>,
    signed_in: Option<String>,
    job: Option<String>,
    pull: Option<OnPull>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            answer: PressAnswer::Unavailable,
            login: None,
            signed_in: None,
            job: None,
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

/// What the presser of `offer`'s button is told it does.
fn doing(offer: &herald_core::Offer) -> Doing {
    Doing {
        verb: offer.verb,
        repository: offer.target.repository.clone(),
        number: offer.target.number,
        head: offer.target.head.clone(),
        job: offer.target.job.as_ref().map(|job| job.job.clone()),
        snoozes: offer.snoozes,
    }
}

/// One press, and all it is answered with.
struct Press<'p, 'q, S, C, G, H> {
    config: &'p Config,
    connected: &'p Connected<H>,
    ports: &'p Ports<'q, S, C, G>,
    pressing: Option<&'p Presses<'q, H>>,
    pressed: &'p Pressed,
    wording: Wording,
}

/// What a press is answered with, and what its entry keeps.
type Answered = (Answer, Kept);

impl<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http> Press<'_, '_, S, C, G, H> {
    /// `said`, to the presser alone, beside `kept`.
    fn told(&self, said: &Said, kept: Kept) -> Answered {
        let answer = Answer {
            said: self.wording.say(said),
            public: false,
            trouble: None,
            button: None,
        };
        (answer, kept)
    }

    /// `said`, with the button of the offer at `stage` labelled `label`.
    fn asked(
        &self,
        said: &Said,
        (stage, label): (Stage, herald_core::Phrase),
        kept: Kept,
    ) -> Answered {
        let (mut answer, kept) = self.told(said, kept);
        answer.button = Some(AnswerButton {
            id: herald_core::OfferButton {
                stage,
                ..self.pressed.button.clone()
            }
            .id(),
            label: self.wording.text(label).to_owned(),
        });
        (answer, kept)
    }

    /// What herald could not answer, for its log, beside `kept`, kept as
    /// unavailable since no answer was set on it yet.
    fn unavailable(&self, trouble: String, kept: Kept) -> Answered {
        let answer = Answer {
            said: self.wording.say(&Said::Unavailable),
            public: false,
            trouble: Some(trouble),
            button: None,
        };
        (answer, kept)
    }

    async fn answered(&self) -> Answered {
        let pressed = self.pressed;
        let Some(actions) = self.ports.store.actions() else {
            return self.unavailable(
                "the store keeps no offer a press could name".to_owned(),
                Kept::default(),
            );
        };
        let (offer, version) = match actions.offer(&pressed.button.id).await {
            Ok(Some(kept)) => (kept.value, kept.version),
            Ok(None) => {
                let unbound = Unbound::Unknown;
                let kept = Kept {
                    answer: unbound.into(),
                    ..Kept::default()
                };
                return self.told(&Said::Unpressed(unbound), kept);
            }
            Err(error) => {
                return self.unavailable(
                    format!("its offer could not be read: {error}"),
                    Kept::default(),
                );
            }
        };
        let kept = Kept {
            pull: Some(on_pull(&offer.target)),
            job: offer.target.job.as_ref().map(|job| job.job.clone()),
            ..Kept::default()
        };
        if let Err(unbound) = offer.reached(pressed, self.ports.clock.now()) {
            let kept = Kept {
                answer: unbound.into(),
                ..kept
            };
            return self.told(&Said::Unpressed(unbound), kept);
        }
        let Some((person, login)) = self
            .config
            .people
            .on(&pressed.destination, &pressed.user)
            .and_then(|(name, person)| {
                let login = person.forge.get(&offer.target.host)?;
                Some((name.to_owned(), login.clone()))
            })
        else {
            let kept = Kept {
                answer: PressAnswer::Unpeopled,
                ..kept
            };
            return self.told(&Said::Unpeopled(offer.target.host), kept);
        };
        let kept = Kept {
            login: Some(login.clone()),
            ..kept
        };
        if offer.verb == Verb::Review && !self.approves(&offer) {
            let said = Said::Review {
                repository: offer.target.repository,
                number: offer.target.number,
                page: offer.target.page,
            };
            let kept = Kept {
                answer: PressAnswer::Given,
                ..kept
            };
            return self.told(&said, kept);
        }
        if offer.pressed.is_some() {
            let kept = Kept {
                answer: PressAnswer::InHand,
                ..kept
            };
            return self.told(&Said::InHand, kept);
        }
        if offer.verb == Verb::Review
            && let Some(approver) = self.review_approver(&offer)
        {
            let pressing = (actions, offer, version);
            return self
                .reviewed(pressing, approver, (person, login, kept))
                .await;
        }
        match pressed.button.stage {
            Stage::Pressed if offer.confirm == Confirm::Answer => {
                let kept = Kept {
                    answer: PressAnswer::Confirming,
                    ..kept
                };
                let confirm = (Stage::Confirmed, herald_core::Phrase::ConfirmButton);
                self.asked(&Said::Confirming(doing(&offer)), confirm, kept)
            }
            Stage::Pressed | Stage::Confirmed => {
                self.sign_in((actions, offer, version), kept).await
            }
            Stage::Done => self.done((actions, offer, version), (login, kept)).await,
        }
    }

    /// Whether the source `offer`'s pull request is read through approves
    /// it as the person who presses Review (ADR-0098 decision 7), signed in
    /// or with their stored token (ADR-0110).
    fn approves(&self, offer: &herald_core::Offer) -> bool {
        offer
            .target
            .source
            .as_ref()
            .and_then(|name| self.config.sources.get(name))
            .is_some_and(|source| {
                source.approver(None).is_some()
                    || source.token_approver(None).is_some()
                    || source.bot_approver(None).is_some()
            })
    }

    /// The source of `offer`'s pull request and what approves it with the
    /// presser's stored token (ADR-0110) or as herald (ADR-0111), where the
    /// source does.
    fn review_approver(&self, offer: &herald_core::Offer) -> Option<ReviewApprover> {
        let name = offer.target.source.as_ref()?;
        let source = self.config.sources.get(name)?;
        let read = || crate::approve_tokens::read_of(self.connected, name);
        if let Some(approver) = source.token_approver(read()) {
            return Some(ReviewApprover::Stored(name.clone(), approver));
        }
        let approver = source.bot_approver(read())?;
        Some(ReviewApprover::Herald(name.clone(), approver))
    }

    /// The Review press of `person`, known on the forge as `login`, on
    /// `offer`'s pull request, approved by `approver`.
    async fn reviewed<A: herald_ports::Actions>(
        &self,
        pressing: (&A, herald_core::Offer, herald_ports::Version),
        approver: ReviewApprover,
        (person, login, kept): (String, String, Kept),
    ) -> Answered {
        match approver {
            ReviewApprover::Stored(name, approver) => {
                self.stored(pressing, (&name, approver.as_ref()), (person, login, kept))
                    .await
            }
            ReviewApprover::Herald(name, approver) => {
                self.as_herald(pressing, (&name, approver.as_ref()), (login, kept))
                    .await
            }
        }
    }

    /// The API of the source `name` as this run reaches it, within the
    /// run's budget; none where the run reaches no such source.
    fn source_api(
        &self,
        name: &herald_core::SourceName,
    ) -> Option<crate::budget::Budgeted<'_, H, C>> {
        self.connected
            .sources
            .iter()
            .find(|(prepared, _)| prepared.name == *name)
            .map(|(_, http)| {
                crate::budget::Budgeted::new(http, self.ports.budget, self.ports.clock)
            })
    }

    /// `why`, a check made before the step refusing it, beside `kept`.
    fn refused(&self, why: String, kept: Kept) -> Answered {
        let kept = Kept {
            answer: PressAnswer::Refused,
            ..kept
        };
        self.told(&Said::Refused(why), kept)
    }
}
