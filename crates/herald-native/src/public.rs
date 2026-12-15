use herald_compose::{Reached, Reaching};
use herald_ports::Outbound;
use lunarlight_egress::{Egress, Outward};
use lunarlight_egress_reqwest::{BuildError, ReqwestHttp, SystemResolver};

/// `Http` for the hosts herald reaches on others' behalf, an `ActivityPub`
/// actor's key and a follower's inbox: Lunarlight's reqwest egress, reaching
/// any public HTTPS origin whose host stands for public addresses alone,
/// connected to at the addresses it checked, through no proxy, trusting the
/// Mozilla roots alone and following no redirect (ADR-0007).
pub type PublicHttp = Reached<Egress<ReqwestHttp, SystemResolver>>;

/// The client reaching public HTTPS origins within `outbound`'s bounds,
/// which never pass ADR-0007's ceilings, whatever proxy and roots `outbound`
/// names. A special-use name is looked up and judged by the addresses it
/// stands for, as any other name is.
///
/// # Errors
///
/// When the client cannot be set up, as Lunarlight's [`BuildError`] says.
pub fn public_http(outbound: &Outbound) -> Result<PublicHttp, BuildError> {
    let policy = Reaching::Public
        .policy(outbound, Outward::Only)
        .special_use_looked_up();
    lunarlight_egress_reqwest::client(policy).map(|client| Reached::new(client, Reaching::Public))
}

#[cfg(test)]
mod tests;
