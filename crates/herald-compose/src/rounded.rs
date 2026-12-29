//! The rounds a host with no timer of its own asks for over HTTP.

use herald_core::status;
use herald_flows::{ROUND_SECRET, Round, refusal, round};
use lunarlight_secret::Secrets as _;

use crate::answer::Answer;
use crate::composed::Composed;
use crate::host::Host;
use crate::told;

impl<H: Host> Composed<'_, H> {
    /// `round` run, where `authorization` holds the round secret the host
    /// keeps as [`ROUND_SECRET`].
    pub async fn round(&self, round: Round, authorization: Option<&str>) -> Answer {
        let secret = self.secrets().get(ROUND_SECRET).await.ok();
        if !Round::allowed(authorization, secret.as_ref()) {
            return refusal(status::UNAUTHORIZED, round::unasked()).into();
        }
        let said = match round {
            Round::Poll => {
                let mut said: Vec<_> = self.poll().await.iter().flat_map(told::polled).collect();
                said.extend(self.merge().await.iter().flat_map(told::stepped));
                said
            }
            Round::Report => self.report().await.iter().flat_map(told::polled).collect(),
            Round::Merge => self.merge().await.iter().flat_map(told::stepped).collect(),
            Round::Housekeep => told::kept(&self.housekeep().await),
        };
        Answer {
            said,
            ..round::ran().into()
        }
    }
}
