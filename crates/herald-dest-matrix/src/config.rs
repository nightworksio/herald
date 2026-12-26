use herald_core::{
    AnswerButton, Answering, DestinationName, KeyForm, Markup, Pressed, Profile, Room, Scheme,
    SecretRef, Signed, Symbols, Text, WaitOptions,
};
use herald_core::{allowed, status};
use herald_kinds::{
    Carried, Checking, DestinationConfig, DestinationKind, Endpoint, Fault, Host, Interacted,
    Interacts, Permit, Placed, Placement, Placing, Post, Reached, Read, Replying, Said, Session,
    Setup, StandIn, optional,
};
use herald_ports::Boxed;
use jiff::SignedDuration;
use lunarlight_chat::Vendor;
use lunarlight_http::{Request, Response};
use lunarlight_secret::{DynSecrets, Secret, SecretError};

use crate::held::Syncing;
use crate::interact::{self, Heard, Interacting, accepted};
use crate::interactions::{Interactions, Via};
use crate::matrix::{self, MATRIX, Matrix};
use crate::options::{DestinationOptions, RouteOptions, room_stand_in};
use crate::setup::Setting;

/// A homeserver's transaction: `Authorization: Bearer <hs_token>`.
pub const SCHEME: Scheme = Scheme {
    name: "matrix",
    signed: Signed::Bearer {
        header: "Authorization",
    },
    key: KeyForm::Bytes,
};

/// What a homeserver is answered for a call that went through.
const EMPTY: &str = "{}";

/// What a homeserver is answered for a user or room herald does not hold.
fn unknown() -> Said {
    Said {
        status: status::NOT_FOUND,
        body: r#"{"errcode":"M_NOT_FOUND"}"#.to_owned(),
    }
}

/// The kind of a Matrix destination, as the config spells it.
pub const KIND: &str = "matrix";

impl DestinationConfig for DestinationOptions {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn setup(&self) -> Option<Box<dyn Setup + '_>> {
        self.interactions.as_ref().map(|interactions| {
            Box::new(Setting {
                options: self,
                interactions,
            }) as Box<dyn Setup + '_>
        })
    }

    fn symbols_written(&self) -> Option<Symbols> {
        self.symbols
    }

    fn waits_written(&self) -> Option<WaitOptions> {
        self.waits
    }

    fn credential(&self) -> Option<&SecretRef> {
        Some(&self.token)
    }

    fn secret_refs(&self) -> Vec<&SecretRef> {
        let interactions = self.interactions.as_ref();
        [Some(&self.token)]
            .into_iter()
            .chain([
                interactions.and_then(|interactions| interactions.homeserver_token.as_ref()),
                interactions.and_then(|interactions| interactions.appservice_token.as_ref()),
            ])
            .flatten()
            .collect()
    }

    fn answering(&self) -> Option<Answering> {
        self.interactions.as_ref().map(Interactions::answering)
    }

    fn person(&self, id: &str) -> Result<(), String> {
        crate::request::user_id(id).then_some(()).ok_or_else(|| {
            "a Matrix user id is written with its server, such as @ada:example.org".to_owned()
        })
    }

    fn workspace(&self) -> Result<String, String> {
        self.interactions
            .as_ref()
            .map(|_| self.homeserver.trim_end_matches('/').to_owned())
            .ok_or_else(|| {
                "a command that acts is given through the destination's interactions".to_owned()
            })
    }

    fn offers_by_post(&self) -> bool {
        true
    }

    fn carried(&self) -> Option<Carried> {
        self.interactions.as_ref().map(|interactions| Carried {
            posted: interactions.via == Via::Appservice,
            what: "transactions the homeserver pushes",
            session: Some("a sync with via = \"sync\""),
        })
    }

    fn public(&self, _: &Placed, _: &herald_core::Delivery) -> Option<&'static str> {
        None
    }

    fn checking(&self, _: &Placed) -> Checking {
        Checking::Asked {
            asks: crate::audience::ASKS,
            requests: crate::audience::REQUESTS,
        }
    }
    fn recalled(&self, written: &str) -> Option<Placed> {
        serde_json::from_str::<RouteOptions>(written)
            .ok()
            .filter(|route| route.check().is_ok())
            .map(Placed::new)
    }

    fn profile(&self, placed: &Placed) -> Option<(Profile, Option<Profile>)> {
        placed.of::<RouteOptions>()?;
        Some((matrix::profile(), None))
    }

    fn reach(&self, placed: &Placed, _: &str, secret: Secret<String>) -> Option<Reached> {
        let placed = placed.of::<RouteOptions>()?;
        let matrix = Matrix::new(&self.homeserver, secret, placed.clone())
            .reading_back(self.read_back.unwrap_or_default())
            .looking_up(self.pin_lookups.unwrap_or_default())
            .waiting(self.waits())
            .spelling(self.symbols());
        Some(Reached::new(match &self.interactions {
            Some(interactions) => matrix.commanding(&interactions.prefix, interactions.wording()),
            None => matrix,
        }))
    }

    fn interacts<'a>(
        &'a self,
        credential: &'a Secret<String>,
        secrets: &'a dyn DynSecrets,
    ) -> Boxed<'a, Result<Option<Interacted>, SecretError>> {
        Box::pin(async move {
            let Some(interactions) = &self.interactions else {
                return Ok(None);
            };
            let acting = match interactions.via {
                Via::Appservice => {
                    optional(secrets, interactions.appservice_token.as_ref()).await?
                }
                Via::Sync => None,
            };
            let presented = optional(secrets, interactions.homeserver_token.as_ref()).await?;
            Ok(Some(Interacted::new(
                Interacting::new(
                    &self.homeserver,
                    interactions.clone(),
                    acting.unwrap_or_else(|| credential.clone()),
                )
                .presented(presented),
            )))
        })
    }
}

impl Placement for RouteOptions {
    fn written(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    fn place(&self) -> Option<&str> {
        Some(&self.room)
    }
}

/// Matrix, as a kind of destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixKind {}

impl DestinationKind for MatrixKind {
    const NAME: &str = KIND;
    const DESCRIPTION: &str = "A bot account on a Matrix homeserver.";
    const LABEL: &str = MATRIX;
    const ROUTE: &str = "MatrixRoute";
    const ROUTE_DESCRIPTION: &str = "A route to a Matrix destination.";
    const PERMITS: &[Permit] = crate::declared::PERMITS;
    const HOSTS: &[Host] = crate::declared::HOSTS;
    const CARRIES: &[&str] = crate::declared::CARRIES;
    const PRESET_WRITES: &[&str] = &["room"];
    const ADDRESSING: &[&str] = &["room"];
    const ROUTE_STAND_INS: &[StandIn] = &[StandIn {
        key: "room",
        value: room_stand_in,
    }];

    type Options = DestinationOptions;
    type Route = RouteOptions;

    const FIRST_RUN: &[herald_kinds::Variant] = crate::first_run::VARIANTS;

    fn checked(
        options: DestinationOptions,
        _read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<(DestinationOptions, Vec<Fault>), Fault> {
        let faults = options
            .interactions
            .as_ref()
            .and_then(|interactions| interactions.check().err())
            .map(|message| Fault::at("interactions", message))
            .into_iter()
            .chain(
                herald_chat::held(Vendor::Matrix, matrix::MARKUP, options.symbols())
                    .err()
                    .map(|message| Fault::at("symbols", message)),
            )
            .collect();
        Ok((options, faults))
    }

    fn placed(
        _options: &DestinationOptions,
        route: &RouteOptions,
        _placing: Placing<'_>,
    ) -> Vec<Fault> {
        route.check().err().map(Fault::here).into_iter().collect()
    }

    fn outlasts(options: &DestinationOptions, total: SignedDuration) -> Option<Fault> {
        let wait = options.interactions.as_ref()?.sync_wait();
        (wait >= total).then(|| {
            Fault::at(
                "interactions",
                format!(
                    "a sync that waits {wait:#} outlasts the {total:#} [http] total allows any answer; make sync_wait shorter, or total longer"
                ),
            )
        })
    }
}

impl Interacts for Interacting {
    fn api(&self) -> &str {
        Self::api(self)
    }

    fn answering(&self) -> Answering {
        Self::answering(self)
    }

    fn room(&self) -> (Markup, Room) {
        let profile = matrix::profile();
        (
            matrix::MARKUP,
            Room {
                measure: profile.measure,
                first: profile.limits.followup,
                rest: profile.limits.followup,
            },
        )
    }

    fn answered(&self, replying: &Replying, parts: &[Text], public: bool) -> Vec<Request> {
        replying
            .of::<interact::Replying>()
            .map(|replying| Self::answered(self, replying, parts, public))
            .unwrap_or_default()
    }

    fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        button: &AnswerButton,
    ) -> Vec<Request> {
        replying
            .of::<interact::Replying>()
            .map(|replying| Self::answered_with(self, replying, parts, button))
            .unwrap_or_default()
    }

    fn press_reads(&self, replying: &Replying) -> Vec<Request> {
        replying
            .of::<interact::Replying>()
            .map(|replying| Self::press_reads(self, replying))
            .unwrap_or_default()
    }

    fn press_read(
        &self,
        pressed: Pressed,
        replying: Replying,
        answers: &[Response],
    ) -> Result<(Pressed, Replying), String> {
        let Some(matrix) = replying.of::<interact::Replying>() else {
            return Ok((pressed, replying));
        };
        Self::press_read(self, pressed, matrix.clone(), answers)
            .map(|(pressed, replying)| (pressed, Replying::new(replying)))
    }

    fn accepted(&self, response: &Response) -> Result<(), String> {
        accepted(response)
    }

    fn posted(&self, endpoint: Endpoint) -> Option<Result<(Scheme, &str), &'static str>> {
        (endpoint == Endpoint::Pushed).then(|| {
            self.homeserver_token()
                .map(|token| (SCHEME, token.expose().as_str()))
                .ok_or("application service for such a destination")
        })
    }

    fn read(&self, destination: &DestinationName, post: Post<'_>) -> Read {
        match (post.method, post.path) {
            ("PUT", ["_matrix", "app", "v1", "transactions", transaction]) => Read::Delivered {
                delivery: format!("{}/{transaction}", destination.as_str()),
                replayed: Said::ok(EMPTY),
                then: Box::new(match self.transaction(destination, post.body) {
                    Ok(heard) if heard.is_empty() => Read::Said(Said::ok(EMPTY)),
                    Ok(heard) => {
                        let mut asked = Vec::new();
                        let mut pressed = Vec::new();
                        for each in heard {
                            match each {
                                Heard::Asked(given, replying) => {
                                    asked.push((given, Replying::new(replying)));
                                }
                                Heard::Pressed(given, replying) => {
                                    pressed.push((given, Replying::new(replying)));
                                }
                            }
                        }
                        Read::Asked {
                            asked,
                            pressed,
                            answer: Said::ok(EMPTY),
                        }
                    }
                    Err(reason) => Read::Unread(reason.to_string()),
                }),
            },
            ("GET", ["_matrix", "app", "v1", "users", user]) => {
                let owned = user
                    .strip_prefix('@')
                    .and_then(|user| user.split_once(':'))
                    .is_some_and(|(local, _)| local == self.sender());
                Read::Said(if owned { Said::ok(EMPTY) } else { unknown() })
            }
            ("GET", ["_matrix", "app", "v1", "rooms", _]) => Read::Said(unknown()),
            ("POST", ["_matrix", "app", "v1", "ping"]) => Read::Said(Said::ok(EMPTY)),
            (_, ["_matrix", "app", "v1", "transactions", ..]) => Read::Unmethodical(allowed::PUT),
            (_, ["_matrix", "app", "v1", "users" | "rooms", ..]) => {
                Read::Unmethodical(allowed::GET)
            }
            (_, ["_matrix", "app", "v1", "ping", ..]) => Read::Unmethodical(allowed::POST),
            _ => Read::Missing("such path"),
        }
    }

    fn session(&self) -> Option<Box<dyn Session + '_>> {
        Syncing::of(self).map(|session| Box::new(session) as Box<dyn Session + '_>)
    }
}

#[cfg(test)]
mod tests;
