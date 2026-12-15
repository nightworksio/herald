//! A press's step told in one line where the route that made the post
//! says, in its post's thread where it says nothing, naming the presser's
//! forge login where the route is private or says `act_says_login`
//! (ADR-0098 decision 11, ADR-0108).

use herald_core::{ActLine, Offer, Room, Sent, chunk, shortened};
use herald_kinds::Telling;
use herald_ports::Store;
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::Signer;
use lunarlight_http::{DynHttp, Http};

use super::{Press, doing};

/// What the log says of a step whose line was not posted.
const UNTOLD: &str = "the line telling the step was not posted";

impl<S: Store, C: Clock, G: Signer, H: Http> Press<'_, '_, S, C, G, H> {
    /// Tells `offer`'s step, done until `until` where it lasts, by the
    /// presser signed in as `login`, where the route that made its post
    /// says, while that route still posts there; what could not be told,
    /// for the log, where it was not.
    pub(super) async fn tell(
        &self,
        offer: &Offer,
        until: Option<Timestamp>,
        login: &str,
    ) -> Option<String> {
        let made = offer.route.as_ref()?;
        let (route, http, act) = self.connected.routes.iter().find_map(|(route, http)| {
            let act = route.config.route.delivery.act.as_ref()?;
            (route.config.route.id == *made
                && route.config.route.destination == offer.destination
                && route.config.options.place() == Some(offer.channel.as_str()))
            .then_some((route, http, act))
        })?;
        if act.line == ActLine::None {
            return None;
        }
        let says = route.config.private || act.says_login;
        let line = self
            .wording
            .told(&doing(offer), until, says.then_some(login));
        let profile = route.reached.profile();
        let room = Room {
            measure: profile.measure,
            first: profile.limits.text,
            rest: profile.limits.followup,
        };
        let text = chunk(&line, profile.markup, room).into_iter().next()?;
        let pull = format!("{}#{}", offer.target.repository, offer.target.number);
        let name = shortened(&pull, profile.limits.thread_name, profile.measure);
        let telling = Telling {
            post: &offer.message,
            text: &text,
            line: act.line,
            name: &name,
            now: self.ports.clock.now(),
        };
        let told = route.reached.tell(http as &dyn DynHttp, telling)?.await;
        let why = match told {
            Ok(Sent::Landed(_)) => return None,
            Ok(Sent::Refused(why)) => why,
            Ok(Sent::RetryAfter(wait)) => format!("the destination asked to wait {wait:#}"),
            Err(error) => error.to_string(),
        };
        Some(format!("{UNTOLD}: {why}"))
    }
}
