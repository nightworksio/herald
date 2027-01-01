use std::future::ready;

use herald_core::{
    ActLine, Answering, Asked, DestinationName, Markup, Measure, Profile, Room, SecretRef, Symbols,
    Text, WaitOptions,
};
use herald_kinds::{
    Carried, Checking, DestinationConfig, DestinationKind, Endpoint, Fault, Host, Interacted,
    Interacts, Permit, Placed, Placement, Placing, Post, Reached, Read, Replying, Said, Session,
    Setup, StandIn, UNREAD,
};
use herald_ports::{Boxed, Credential};
use lunarlight_chat::Vendor;
use lunarlight_http::{Request, Response};
use lunarlight_secret::{DynSecrets, Secret, SecretError};
use lunarlight_webhook::{Scheme, vendors};

use crate::discord::{self, DISCORD, Discord};
use crate::held::Joined;
use crate::interact::{self, Interacting, MESSAGE, Received, accepted, choices, pong};
use crate::interactions::{Interactions, Subscribe, Via, public_key_stand_in, snowflake_stand_in};
use crate::options::{DestinationOptions, RouteOptions};
use crate::setup::Setting;

/// A Discord interaction: `X-Signature-Ed25519` over `X-Signature-Timestamp` and the body.
pub const SCHEME: Scheme<'static> = vendors::DISCORD;

/// The kind of a Discord destination, as the config spells it.
pub const KIND: &str = "discord";

impl DestinationConfig for DestinationOptions {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn symbols_written(&self) -> Option<Symbols> {
        self.symbols
    }

    fn waits_written(&self) -> Option<WaitOptions> {
        self.waits
    }

    fn credential(&self) -> Option<&SecretRef> {
        self.token.as_ref().or(self.webhook.as_ref())
    }

    fn webhook(&self) -> Option<&SecretRef> {
        self.webhook.as_ref()
    }

    fn secret_refs(&self) -> Vec<&SecretRef> {
        self.token.iter().chain(&self.webhook).collect()
    }

    fn answering(&self) -> Option<Answering> {
        self.interactions.as_ref().map(Interactions::answering)
    }

    fn lines(&self, _: &Placed) -> &'static [ActLine] {
        &[ActLine::Thread, ActLine::Reply, ActLine::None]
    }

    fn person(&self, id: &str) -> Result<(), String> {
        crate::interactions::snowflake(id)
            .then_some(())
            .ok_or_else(|| "a Discord user id is digits alone, as Discord copies it".to_owned())
    }

    fn workspace(&self) -> Result<String, String> {
        if self.token.is_none() {
            return Err(
                "a button that acts is posted by a bot, and its press names the post; give token"
                    .to_owned(),
            );
        }
        let Some(interactions) = &self.interactions else {
            return Err(
                "a button that acts is pressed through the destination's interactions; add [destinations.<name>.interactions]"
                    .to_owned(),
            );
        };
        interactions.guild.clone().ok_or_else(|| {
            "a press is taken only from the destination's own server; give interactions.guild, its id"
                .to_owned()
        })
    }

    fn setup(&self) -> Option<Box<dyn Setup + '_>> {
        self.interactions.as_ref().map(|interactions| {
            Box::new(Setting {
                options: self,
                interactions,
            }) as Box<dyn Setup + '_>
        })
    }

    fn session_domains(&self) -> Vec<&str> {
        self.interactions
            .as_ref()
            .filter(|interactions| interactions.via == Via::Gateway)
            .map(Interactions::session_domains)
            .unwrap_or_default()
    }

    fn carried(&self) -> Option<Carried> {
        self.interactions.as_ref().map(|interactions| Carried {
            posted: interactions.via == Via::Http,
            what: "interactions Discord posts",
            session: Some("the gateway with via = \"gateway\""),
        })
    }

    fn profile(&self, placed: &Placed) -> Option<(Profile, Option<Profile>)> {
        let placed = placed.of::<RouteOptions>()?;
        Some((
            discord::profile(self.token.is_some(), placed.forum),
            Some(discord::profile(true, placed.forum)),
        ))
    }

    fn reach(&self, placed: &Placed, _: &str, secret: Secret<String>) -> Option<Reached> {
        let placed = placed.of::<RouteOptions>()?;
        let credential = if self.token.is_some() {
            Credential::Bot(secret)
        } else {
            Credential::Webhook(secret)
        };
        Some(Reached::new(
            Discord::new(credential, placed.clone(), self.api.as_deref())
                .reading_back(self.read_back.unwrap_or_default())
                .looking_up(self.pin_lookups.unwrap_or_default())
                .waiting(self.waits())
                .looking(self.look())
                .spelling(self.symbols())
                .worded(
                    self.interactions
                        .as_ref()
                        .map(Interactions::wording)
                        .unwrap_or_default(),
                ),
        ))
    }

    fn interacts<'a>(
        &'a self,
        credential: &'a Secret<String>,
        _secrets: &'a dyn DynSecrets,
    ) -> Boxed<'a, Result<Option<Interacted>, SecretError>> {
        let bot = self.token.is_some().then(|| credential.clone());
        Box::pin(ready(Ok(self.interactions.as_ref().map(|interactions| {
            Interacted::new(Interacting::new(
                interactions.clone(),
                bot,
                self.api.as_deref(),
            ))
        }))))
    }

    fn public(&self, _: &Placed, delivery: &herald_core::Delivery) -> Option<&'static str> {
        delivery
            .crosspost
            .then_some("it crossposts each post to every server following the channel")
    }

    fn checking(&self, _: &Placed) -> Checking {
        match self.token {
            Some(_) => Checking::Asked {
                asks: crate::audience::ASKS,
                requests: crate::audience::REQUESTS,
            },
            None => Checking::Unchecked(crate::audience::UNCHECKED),
        }
    }

    fn recalled(&self, written: &str) -> Option<Placed> {
        serde_json::from_str::<RouteOptions>(written)
            .ok()
            .filter(|route| route.check().is_ok())
            .map(Placed::new)
    }

    fn unread_why(&self) -> &'static str {
        if self.token.is_some() {
            "a forum's posts are not read back"
        } else {
            UNREAD
        }
    }
}

impl Placement for RouteOptions {
    fn written(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    fn threads_each_post(&self) -> bool {
        self.forum
    }

    fn place(&self) -> Option<&str> {
        self.channel.as_deref()
    }

    fn opt_in_role(&self) -> Option<String> {
        self.subscribe
            .as_ref()
            .map(|subscribe| subscribe.role.clone())
    }
}

/// Discord, as a kind of destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordKind {}

impl DestinationKind for DiscordKind {
    const NAME: &str = KIND;
    const DESCRIPTION: &str = "Discord, by bot token or webhook.";
    const LABEL: &str = DISCORD;
    const ROUTE: &str = "DiscordRoute";
    const ROUTE_DESCRIPTION: &str = "A route to a Discord destination.";
    const PERMITS: &[Permit] = crate::declared::PERMITS;
    const HOSTS: &[Host] = crate::declared::HOSTS;
    const CARRIES: &[&str] = crate::declared::CARRIES;
    const PRESET_WRITES: &[&str] = &["channel", "forum", "subscribe"];
    const ADDRESSING: &[&str] = &["channel", "forum"];
    const PRESET_REFUSES: &[&str] = &["viewers"];
    const STAND_INS: &[StandIn] = &[
        StandIn {
            key: "interactions.application",
            value: snowflake_stand_in,
        },
        StandIn {
            key: "interactions.guild",
            value: snowflake_stand_in,
        },
        StandIn {
            key: "interactions.key",
            value: public_key_stand_in,
        },
    ];
    const ROUTE_STAND_INS: &[StandIn] = &[
        StandIn {
            key: "channel",
            value: snowflake_stand_in,
        },
        StandIn {
            key: "viewers",
            value: snowflake_stand_in,
        },
        StandIn {
            key: "subscribe.role",
            value: snowflake_stand_in,
        },
    ];

    type Options = DestinationOptions;
    type Route = RouteOptions;

    const FIRST_RUN: &[herald_kinds::Variant] = crate::first_run::VARIANTS;

    fn checked(
        options: DestinationOptions,
        _read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<(DestinationOptions, Vec<Fault>), Fault> {
        let bot = options.bot().map_err(Fault::here)?;
        let faults = options
            .interactions
            .as_ref()
            .and_then(|interactions| {
                interactions
                    .check()
                    .and_then(|()| {
                        if interactions.via == Via::Gateway && !bot {
                            Err("the gateway is joined as a bot; give the destination a token in place of its webhook".to_owned())
                        } else {
                            Ok(())
                        }
                    })
                    .err()
            })
            .map(|message| Fault::at("interactions", message))
            .into_iter()
            .chain(
                herald_chat::held(Vendor::Discord, discord::MARKUP, options.symbols())
                    .err()
                    .map(|message| Fault::at("symbols", message)),
            )
            .collect();
        Ok((options, faults))
    }

    fn placed(
        options: &DestinationOptions,
        route: &RouteOptions,
        placing: Placing<'_>,
    ) -> Vec<Fault> {
        let mut faults: Vec<Fault> = route.check().err().map(Fault::here).into_iter().collect();
        if options.token.is_some() && route.channel.is_none() {
            faults.push(Fault::here(
                "a Discord bot posts to a channel; give channel = \"<the channel's id>\"",
            ));
        }
        if let Some(subscribe) = &route.subscribe
            && let Err(message) = subscribed(options, subscribe, placing)
        {
            faults.push(Fault::at("subscribe", message));
        }
        faults
    }
}

fn subscribed(
    options: &DestinationOptions,
    subscribe: &Subscribe,
    placing: Placing<'_>,
) -> Result<(), String> {
    subscribe.check()?;
    if options.token.is_none() {
        return Err(
            "a member is given the opt-in role by a bot; give the destination a token in place of its webhook".to_owned(),
        );
    }
    placing.answers_subscribing(options.answering())
}

impl Interacts for Interacting {
    fn api(&self) -> &str {
        Self::api(self)
    }

    fn answering(&self) -> Answering {
        Self::answering(self)
    }

    fn room(&self) -> (Markup, Room) {
        (
            discord::MARKUP,
            Room {
                measure: Measure::Chars,
                first: MESSAGE,
                rest: MESSAGE,
            },
        )
    }

    fn answered(
        &self,
        replying: &Replying,
        parts: &[Text],
        public: bool,
    ) -> Result<Vec<Request>, String> {
        let Some(replying) = replying.of::<interact::Replying>() else {
            return Ok(Vec::new());
        };
        let bodies: Vec<String> = parts.iter().map(|part| part.body().to_owned()).collect();
        Ok(Self::answered(self, replying, &bodies, public))
    }

    fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        button: &herald_core::AnswerButton,
    ) -> Result<Vec<Request>, String> {
        let Some(replying) = replying.of::<interact::Replying>() else {
            return Ok(Vec::new());
        };
        let bodies: Vec<String> = parts.iter().map(|part| part.body().to_owned()).collect();
        Ok(Self::answered_with(self, replying, &bodies, button))
    }

    fn accepted(&self, response: &Response) -> Result<(), String> {
        accepted(response)
    }

    fn press_deferred(&self, replying: &Replying) -> Option<Request> {
        self.defer(replying.of::<interact::Replying>()?, false)
    }

    fn deferred(&self, replying: &Replying, asked: &Asked) -> Option<Request> {
        let replying = replying.of::<interact::Replying>()?;
        let public = Self::answering(self)
            .replies
            .public(asked.command, asked.share);
        self.defer(replying, public)
    }

    fn posted(&self, endpoint: Endpoint) -> Option<Result<(Scheme<'static>, &str), &'static str>> {
        (endpoint == Endpoint::Posted).then(|| {
            self.key()
                .map(|key| (SCHEME, key))
                .ok_or("interactions for such a destination")
        })
    }

    fn read(&self, destination: &DestinationName, post: Post<'_>) -> Read {
        match self.received(destination, post.body) {
            Ok(Received::Ping) => Read::Said(Said::ok(pong())),
            Ok(Received::Completing { place, typed, .. }) => Read::Completing { place, typed },
            Ok(Received::Asked { asked, replying }) => {
                let public = Self::answering(self)
                    .replies
                    .public(asked.command, asked.share);
                Read::Asked {
                    asked: vec![(asked, Replying::new(replying))],
                    pressed: Vec::new(),
                    answer: Said::ok(interact::deferred(public)),
                }
            }
            Ok(Received::Pressed { pressed, replying }) => Read::Pressed {
                pressed,
                replying: Replying::new(replying),
                answer: Said::ok(interact::deferred(false)),
            },
            Ok(Received::Ignored) => {
                Read::Refused("the interaction is of a kind herald does not answer".to_owned())
            }
            Err(reason) => Read::Unread(reason.to_string()),
        }
    }

    fn choices(&self, projects: &[String]) -> String {
        choices(projects)
    }

    fn session(&self) -> Option<Box<dyn Session + '_>> {
        Joined::of(self).map(|session| Box::new(session) as Box<dyn Session + '_>)
    }

    fn complete(&self, replying: &Replying, projects: &[String]) -> Option<Request> {
        replying
            .of::<interact::Replying>()
            .and_then(|replying| Self::complete(self, replying, projects))
    }

    fn gives_roles(&self) -> bool {
        true
    }

    fn role(&self, guild: &str, user: &str, role: &str, give: bool) -> Option<Request> {
        Self::role(self, guild, user, role, give)
    }
}

#[cfg(test)]
mod tests;
