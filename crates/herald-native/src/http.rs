use std::fmt;

use herald_compose::{Reach, ReachError, Reached, Reaching};
use herald_ports::Outbound;
use lunarlight_egress::{Egress, Policy, Timeout};
use lunarlight_egress_reqwest::{BuildError, ReqwestHttp, SystemResolver};

/// The longest Lambda's runtime API holds a request for the next
/// invocation with nothing sent back: the longest an invocation may run.
const LONGEST_HOLD: Timeout = Timeout::seconds::<900>();

/// `Http` for the bases a config names: Lunarlight's reqwest egress, held
/// to the config's bounds, proxy and roots beside the Mozilla roots,
/// reaching only the origins of its [`Reach`] and following no redirect
/// (ADR-0007).
pub type NativeHttp = Reached<Egress<ReqwestHttp, SystemResolver>>;

/// Why an `Http` for a base URL could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    /// The base URL may not be reached.
    Reach(ReachError),
    /// The client could not be built.
    Build(BuildError),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reach(error) => error.fmt(f),
            Self::Build(error) => error.fmt(f),
        }
    }
}

/// A client reaching only `reach`, within `outbound`'s bounds, through its
/// proxy and trusting its roots beside the Mozilla roots.
///
/// # Errors
///
/// When TLS, the proxy or the client cannot be set up, as Lunarlight's
/// [`BuildError`] says.
pub fn native_http(reach: Reach, outbound: &Outbound) -> Result<NativeHttp, BuildError> {
    held(reach, outbound.policy())
}

/// A client reaching only the origins of `bases`, within `outbound`.
///
/// # Errors
///
/// When a base may not be reached, or the client cannot be built.
pub fn reaching<'a>(
    bases: impl IntoIterator<Item = &'a str>,
    outbound: &Outbound,
) -> Result<NativeHttp, ConnectError> {
    let reach = Reach::new(bases).map_err(ConnectError::Reach)?;
    native_http(reach, outbound).map_err(ConnectError::Build)
}

/// A client reaching only the origin of `base`, with no bound on how long
/// an answer takes as a whole, for an API that holds a request open until
/// it has something to answer, as Lambda's runtime API does: a request
/// given nothing back for longer than an invocation may run is given up on
/// as timed out.
///
/// # Errors
///
/// When `base` may not be reached, or the client cannot be built.
pub fn waiting(base: &str) -> Result<NativeHttp, ConnectError> {
    let reach = Reach::new([base]).map_err(ConnectError::Reach)?;
    let policy = Outbound::STANDARD
        .policy()
        .idle(LONGEST_HOLD)
        .without_total();
    held(reach, policy).map_err(ConnectError::Build)
}

/// A client reaching only `reach`, held to `policy`.
fn held(reach: Reach, policy: Policy) -> Result<NativeHttp, BuildError> {
    lunarlight_egress_reqwest::client(policy)
        .map(|client| Reached::new(client, Reaching::Base(reach)))
}

#[cfg(test)]
mod tests;
