//! herald's live checks. Each runs the herald binary under test against a
//! real service and reads the outcome back through that service's own API.
//! A check whose credentials the environment does not hold is skipped, and
//! reported as skipped (ADR-0120).

mod check;
mod env;
mod events;
mod google;
mod harness;
mod herald;
mod hosts;
mod http;
mod mail;
mod records;
mod services;
mod wait;

pub use check::{Check, Failure};
pub use env::Env;
pub use harness::run;

/// Every live check, in the order they are listed.
#[must_use]
pub fn checks() -> Vec<Check> {
    services::ALL
        .iter()
        .flat_map(|checks| checks.iter().copied())
        .collect()
}
