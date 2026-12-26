use herald_core::{
    ActLine, AnswerButton, Answering, DestinationName, KeyForm, Markup, Measure, Profile, Room,
    Scheme, SecretRef, Signed, Symbols, Text, WaitOptions,
};
use herald_kinds::{
    Carried, Checking, DestinationConfig, DestinationKind, Endpoint, Fault, Host, Interacted,
    Interacts, Permit, Placed, Placement, Placing, Post, Reached, Read, Replying, Said, Session,
    Setup, StandIn, optional,
};
use herald_ports::{Boxed, Credential};
use lunarlight_chat::Vendor;
use lunarlight_http::{Request, Response};
use lunarlight_secret::{DynSecrets, Secret, SecretError};

use crate::held::Socketed;
use crate::interact::{self, Interacting, Received, SECTION, accepted, workspace};
use crate::interactions::{Interactions, Via};
use crate::options::{
    DestinationOptions, RouteOptions, channel_stand_in, enterprise_stand_in, team_stand_in,
};
use crate::setup::Setting;
use crate::slack::{self, SLACK, Slack};

/// A Slack command or interaction: `X-Slack-Signature: v0=<hex>`, an HMAC-SHA256 of `v0:<timestamp>:<body>`.
pub const SCHEME: Scheme = Scheme {
    name: "slack",
    signed: Signed::Stamped {
        signature: "X-Slack-Signature",
        prefix: "v0=",
        timestamp: "X-Slack-Request-Timestamp",
        version: "v0",
    },
    key: KeyForm::Bytes,
};

/// The kind of a Slack destination, as the config spells it.
pub const KIND: &str = "slack";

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
        self.token.as_ref().or(self.webhook.as_ref())
    }

    fn secret_refs(&self) -> Vec<&SecretRef> {
        let interactions = self.interactions.as_ref();
        self.token
            .iter()
            .chain(&self.webhook)
            .chain(interactions.and_then(|interactions| interactions.signing.as_ref()))
            .chain(interactions.and_then(|interactions| interactions.app.as_ref()))
            .collect()
    }

    fn answering(&self) -> Option<Answering> {
        self.interactions.as_ref().map(Interactions::answering)
    }

    fn person(&self, id: &str) -> Result<(), String> {
        crate::request::user_id(id)
            .then_some(())
            .ok_or_else(|| "a Slack member id is written such as U0123456789".to_owned())
    }

    fn workspace(&self) -> Result<String, String> {
        if self.token.is_none() {
            return Err(
                "a button that acts is posted by a bot, and its press names the post; give token"
                    .to_owned(),
            );
        }
        if self.interactions.is_none() {
            return Err(
                "a button that acts is pressed through the destination's interactions; add [destinations.<name>.interactions]"
                    .to_owned(),
            );
        }
        let team = self.team.as_deref().ok_or_else(|| {
            "a press is taken only from the destination's own workspace; give team, its id, such as \"T0123456789\""
                .to_owned()
        })?;
        Ok(workspace(self.enterprise.as_deref(), team))
    }

    fn confirms(&self) -> bool {
        true
    }

    fn lines(&self, _: &Placed) -> &'static [ActLine] {
        &[ActLine::Thread, ActLine::Channel, ActLine::None]
    }

    fn session_domains(&self) -> Vec<&str> {
        self.interactions
            .as_ref()
            .filter(|interactions| interactions.via == Via::Socket)
            .map(|interactions| interactions.session_domains(self.domain.unwrap_or_default()))
            .unwrap_or_default()
    }

    fn carried(&self) -> Option<Carried> {
        self.interactions.as_ref().map(|interactions| Carried {
            posted: interactions.via == Via::Http,
            what: "commands Slack posts",
            session: Some("Socket Mode with via = \"socket\""),
        })
    }

    fn public(&self, _: &Placed, _: &herald_core::Delivery) -> Option<&'static str> {
        None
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

    fn profile(&self, placed: &Placed) -> Option<(Profile, Option<Profile>)> {
        placed.of::<RouteOptions>()?;
        Some((
            slack::profile(self.token.is_some()),
            Some(slack::profile(true)),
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
            Slack::new(credential, placed.clone(), self.api.as_deref())
                .on(self.domain.unwrap_or_default())
                .in_team(self.team.as_deref())
                .reading_back(self.read_back.unwrap_or_default())
                .looking_up(self.pin_lookups.unwrap_or_default())
                .waiting(self.waits())
                .spelling(self.symbols())
                .org_shared(self.org_shared.unwrap_or_default())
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
        _credential: &'a Secret<String>,
        secrets: &'a dyn DynSecrets,
    ) -> Boxed<'a, Result<Option<Interacted>, SecretError>> {
        Box::pin(async move {
            let Some(interactions) = &self.interactions else {
                return Ok(None);
            };
            let signing = optional(secrets, interactions.signing.as_ref()).await?;
            let app = optional(secrets, interactions.app.as_ref()).await?;
            Ok(Some(Interacted::new(
                Interacting::new(interactions.clone(), self.api.as_deref())
                    .on(self.domain.unwrap_or_default())
                    .keyed(signing, app)
                    .in_enterprise(self.enterprise.as_deref(), self.team.as_deref()),
            )))
        })
    }
}

impl Placement for RouteOptions {
    fn written(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    fn place(&self) -> Option<&str> {
        self.channel.as_deref()
    }
}

/// Slack, as a kind of destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackKind {}

impl DestinationKind for SlackKind {
    const NAME: &str = KIND;
    const DESCRIPTION: &str = "Slack, by bot token or webhook.";
    const LABEL: &str = SLACK;
    const ROUTE: &str = "SlackRoute";
    const ROUTE_DESCRIPTION: &str = "A route to a Slack destination.";
    const PERMITS: &[Permit] = crate::web_api::PERMITS;
    const HOSTS: &[Host] = crate::web_api::HOSTS;
    const CARRIES: &[&str] = crate::web_api::CARRIES;
    const PRESET_WRITES: &[&str] = &["channel", "subscribe"];
    const ADDRESSING: &[&str] = &["channel"];
    const STAND_INS: &[StandIn] = &[
        StandIn {
            key: "team",
            value: team_stand_in,
        },
        StandIn {
            key: "enterprise",
            value: enterprise_stand_in,
        },
    ];
    const ROUTE_STAND_INS: &[StandIn] = &[StandIn {
        key: "channel",
        value: channel_stand_in,
    }];

    type Options = DestinationOptions;
    type Route = RouteOptions;

    const FIRST_RUN: &[herald_kinds::Variant] = crate::first_run::VARIANTS;

    fn checked(
        options: DestinationOptions,
        _read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<(DestinationOptions, Vec<Fault>), Fault> {
        options.bot().map_err(Fault::here)?;
        options.team().map_err(Fault::here)?;
        let faults = options
            .interactions
            .as_ref()
            .and_then(|interactions| interactions.check().err())
            .map(|message| Fault::at("interactions", message))
            .into_iter()
            .chain(
                herald_chat::held(Vendor::Slack, slack::MARKUP, options.symbols())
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
                "a Slack bot posts to a channel; give channel = \"<the channel's id>\"",
            ));
        }
        if route.subscribe.is_some()
            && let Err(message) = placing.offers_subscribing(options.answering())
        {
            faults.push(Fault::at("subscribe", message));
        }
        faults
    }
}

impl Interacts for Interacting {
    fn api(&self) -> &str {
        self.hooks()
    }

    fn sessions(&self) -> Option<&str> {
        self.app_token().map(|_| Self::api(self))
    }

    fn answering(&self) -> Answering {
        Self::answering(self)
    }

    fn room(&self) -> (Markup, Room) {
        (
            slack::MARKUP,
            Room {
                measure: Measure::Chars,
                first: SECTION,
                rest: SECTION,
            },
        )
    }

    fn answered(&self, replying: &Replying, parts: &[Text], public: bool) -> Vec<Request> {
        let Some(replying) = replying.of::<interact::Replying>() else {
            return Vec::new();
        };
        let bodies: Vec<String> = parts.iter().map(|part| part.body().to_owned()).collect();
        vec![Self::answered(self, replying, &bodies, public)]
    }

    fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        button: &AnswerButton,
    ) -> Vec<Request> {
        let Some(replying) = replying.of::<interact::Replying>() else {
            return Vec::new();
        };
        let bodies: Vec<String> = parts.iter().map(|part| part.body().to_owned()).collect();
        vec![Self::answered_with(self, replying, &bodies, button)]
    }

    fn accepted(&self, response: &Response) -> Result<(), String> {
        accepted(response)
    }

    fn posted(&self, endpoint: Endpoint) -> Option<Result<(Scheme, &str), &'static str>> {
        (endpoint == Endpoint::Posted).then(|| {
            self.signing_secret()
                .map(|signing| (SCHEME, signing.expose().as_str()))
                .ok_or("commands for such a destination")
        })
    }

    fn read(&self, destination: &DestinationName, post: Post<'_>) -> Read {
        match self.received(destination, post.body) {
            Ok(Received::Asked { asked, replying }) => Read::Asked {
                asked: vec![(*asked, Replying::new(replying))],
                pressed: Vec::new(),
                answer: Said::ok(""),
            },
            Ok(Received::Pressed { pressed, replying }) => Read::Pressed {
                pressed,
                replying: Replying::new(replying),
                answer: Said::ok(""),
            },
            Ok(Received::Usage) => Read::Said(Said::ok(self.usage())),
            Ok(Received::Ignored) => Read::Said(Said::ok("")),
            Err(reason) => Read::Unread(reason.to_string()),
        }
    }

    fn session(&self) -> Option<Box<dyn Session + '_>> {
        Socketed::of(self).map(|session| Box::new(session) as Box<dyn Session + '_>)
    }
}

#[cfg(test)]
mod tests;
