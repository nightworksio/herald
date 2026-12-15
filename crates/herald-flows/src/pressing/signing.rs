//! A presser signed in at the forge for one press: a device code asked at
//! the press, kept sealed in its offer for its life alone, and asked after
//! once at each Done press; the signed-in login read and held to the one
//! the operator names (ADR-0098 decision 4).

use std::sync::Arc;

use herald_core::{Confirm, Offer, PendingSignIn, PressAnswer, Said, SourceName, Stage, Verb};
use herald_kinds::{Approver, Device, Polled, SignsIn, Source, WriteCredential};
use herald_ports::{
    Actions, Base, OperatorToken, Store, Version, Written, opened_with, sealed_with,
};
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Sealing, Signer};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use super::{Answered, Kept, PRESSLESS, Press, doing};
use crate::budget::Budgeted;

/// What a device code a press keeps is sealed for.
const PURPOSE: &str = "herald press sign-in";

/// The longest a press's sign-in is kept, whatever the forge says its code
/// lasts.
const MOST_KEPT: SignedDuration = SignedDuration::from_mins(15);

/// Why a press is refused where its offer names no source herald reads.
pub(super) const SOURCELESS: &str =
    "the source the post's event came through is no forge source of this config";

/// What a sealed device code is bound to: its offer, its presser and its
/// expiry, so a sealed code moved to another offer or presser, or given a
/// later expiry, does not open.
fn bound(offer: &Offer, user: &str, expires: Timestamp) -> String {
    format!("{}|{user}|{expires}", offer.id)
}

/// The source the offer's pull request is read through, its forge
/// connection, what signs the presser in, and what approves as them where
/// the press approves, as the config names them.
pub(super) struct Reading<'a, H> {
    pub(super) name: &'a SourceName,
    pub(super) source: &'a Source,
    pub(super) api: &'a H,
    pub(super) signs: Arc<dyn SignsIn>,
    pub(super) approver: Option<Arc<dyn Approver>>,
    pub(super) web: H,
}

impl<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http> Press<'_, '_, S, C, G, H> {
    /// The source `offer` is read through, what signs its presser in, its
    /// approver for a Review press where it approves as the person, else
    /// its rerunner, and a connection to its sign-in's web root.
    pub(super) fn reading(&self, offer: &Offer) -> Result<Reading<'_, H>, String> {
        let pressing = self.pressing.ok_or(PRESSLESS)?;
        let (name, source) = offer
            .target
            .source
            .as_ref()
            .and_then(|name| self.config.sources.get_key_value(name))
            .ok_or(SOURCELESS)?;
        let api = self
            .connected
            .sources
            .iter()
            .find(|(prepared, _)| prepared.name == *name)
            .map(|(_, http)| http)
            .ok_or(SOURCELESS)?;
        let approver = source
            .approver(crate::approve_tokens::read_of(self.connected, name))
            .filter(|_| offer.verb == Verb::Review);
        let signs: Arc<dyn SignsIn> = match &approver {
            Some(approver) => approver.clone(),
            None => source.rerunner(None).map_err(str::to_owned)?,
        };
        let signing = signs.signing().map_err(str::to_owned)?;
        let web = (pressing.connect)(Base::At(&signing.web))?;
        Ok(Reading {
            name,
            source,
            api,
            signs,
            approver,
            web,
        })
    }

    /// The key a device code is sealed under: the credential of the
    /// destination the press was made on, which herald alone holds.
    async fn key(&self) -> Result<Secret<String>, String> {
        let pressing = self.pressing.ok_or(PRESSLESS)?;
        let reference = self
            .config
            .destinations
            .get(&self.pressed.destination)
            .and_then(|destination| self.config.credential(destination))
            .ok_or("the destination names no credential a sign-in could be sealed under")?;
        pressing
            .secrets
            .get_boxed(&reference.secret)
            .await
            .map_err(|error| format!("the destination's credential could not be read: {error}"))
    }

    /// The presser shown how to sign in at the forge, their device code
    /// kept sealed in `offer`, written over `version`.
    pub(super) async fn sign_in<A: Actions>(
        &self,
        (actions, mut offer, version): (&A, Offer, Version),
        kept: Kept,
    ) -> Answered {
        let reading = match self.reading(&offer) {
            Ok(reading) => reading,
            Err(why) => return self.refused(why, kept),
        };
        let web = Budgeted::new(&reading.web, self.ports.budget, self.ports.clock);
        let device = match reading.signs.device(&web).await {
            Ok(device) => device,
            Err(unpolled) => return self.refused(unpolled.into_reason(), kept),
        };
        let key = match self.key().await {
            Ok(key) => key,
            Err(trouble) => return self.unavailable(trouble, kept),
        };
        let now = self.ports.clock.now();
        let lasts = device.expires.min(MOST_KEPT);
        let expires = now.checked_add(lasts).unwrap_or(Timestamp::MAX);
        let user = self.pressed.user.as_str();
        let bound = bound(&offer, user, expires);
        let sealing = Sealing::new(PURPOSE, bound.as_bytes());
        let sealed = match sealed_with(
            self.ports.signer,
            &key,
            sealing,
            device.device_code.expose().as_bytes(),
        )
        .await
        {
            Ok(sealed) => sealed,
            Err(error) => {
                return self.unavailable(format!("the sign-in could not be sealed: {error}"), kept);
            }
        };
        offer.signing.retain(|_, signing| signing.expires > now);
        offer.signing.insert(
            user.to_owned(),
            PendingSignIn::new(&sealed, expires, device.interval.as_secs().unsigned_abs()),
        );
        if let Err(trouble) = written(actions, &offer, version).await {
            return self.unavailable(trouble, kept);
        }
        let said = Said::SigningIn {
            doing: (offer.confirm != Confirm::None).then(|| doing(&offer)),
            page: device.verification,
            code: device.user_code,
            lasts,
        };
        let kept = Kept {
            answer: PressAnswer::SigningIn,
            ..kept
        };
        self.asked(&said, (Stage::Done, herald_core::Phrase::DoneButton), kept)
    }

    /// The presser's token, where they finished signing in with the device
    /// code `offer` keeps for them, asked after once; and what the offer is
    /// then, its sign-in dropped where it ended.
    ///
    /// The result's errors are what the presser is told, and what the
    /// entry keeps.
    pub(super) async fn polled(
        &self,
        reading: &Reading<'_, H>,
        offer: &mut Offer,
    ) -> Result<OperatorToken, Box<(Said, PressAnswer)>> {
        let now = self.ports.clock.now();
        let user = self.pressed.user.as_str();
        let Some(signing) = offer
            .signing
            .get(user)
            .filter(|signing| signing.expires > now)
            .cloned()
        else {
            return Err(Box::new((Said::Unsigned, PressAnswer::Unsigned)));
        };
        let unavailable =
            |trouble: String| Box::new((Said::Refused(trouble), PressAnswer::Unavailable));
        let key = self.key().await.map_err(unavailable)?;
        let bound = bound(offer, user, signing.expires);
        let sealing = Sealing::new(PURPOSE, bound.as_bytes());
        let sealed = signing.sealed_bytes().ok_or_else(|| {
            unavailable("the sign-in kept is not sealed as herald seals".to_owned())
        })?;
        let opened = opened_with(self.ports.signer, &key, sealing, &sealed)
            .await
            .map_err(|error| unavailable(error.to_string()))?;
        let code = std::str::from_utf8(opened.expose())
            .map(str::to_owned)
            .map_err(|_| unavailable("the sign-in kept opens to no text".to_owned()))?;
        let device = Device {
            user_code: String::new(),
            verification: String::new(),
            device_code: Secret::named("the press's device code", code),
            interval: SignedDuration::from_secs(
                i64::try_from(signing.interval).unwrap_or(i64::MAX),
            ),
            expires: signing.expires.duration_since(now),
        };
        let web = Budgeted::new(&reading.web, self.ports.budget, self.ports.clock);
        match reading.signs.polled(&web, &device).await {
            Ok(Polled::Signed(token)) => {
                offer.signing.remove(user);
                Ok(token)
            }
            Ok(Polled::Pending | Polled::Slower) => {
                Err(Box::new((Said::Unfinished, PressAnswer::Unfinished)))
            }
            Ok(Polled::Ended(reason)) => {
                offer.signing.remove(user);
                Err(Box::new((Said::Refused(reason), PressAnswer::Refused)))
            }
            Err(unpolled) => Err(Box::new((
                Said::Refused(unpolled.into_reason()),
                PressAnswer::Refused,
            ))),
        }
    }

    /// The login `token` was signed in as, read as ADR-0068 reads an
    /// operator's: its scopes found to read alone, and none of the write
    /// App's.
    pub(super) async fn operator(
        &self,
        reading: &Reading<'_, H>,
        token: &OperatorToken,
    ) -> Result<String, String> {
        let writer = match reading.source.write() {
            Some(WriteCredential::App(installed)) => self
                .config
                .github_apps
                .get(installed.app)
                .map(|app| app.issuer.as_str()),
            _ => None,
        };
        let budgeted = |http| Budgeted::new(http, self.ports.budget, self.ports.clock);
        reading
            .signs
            .operator(
                (&budgeted(reading.api), &budgeted(&reading.web)),
                token,
                writer,
            )
            .await
            .map_err(herald_kinds::Unpolled::into_reason)
    }
}

/// `offer` written over `version`.
///
/// # Errors
///
/// Where the store refused it, or another press wrote it first.
pub(super) async fn written<A: Actions>(
    actions: &A,
    offer: &Offer,
    version: Version,
) -> Result<(), String> {
    match actions.put_offer(offer, Some(version)).await {
        Ok(Written::Written(_)) => Ok(()),
        Ok(Written::Conflict) => Err("another press wrote the offer first".to_owned()),
        Err(error) => Err(format!("the offer could not be written: {error}")),
    }
}
