//! herald's ports implemented for native targets, which the CLI, the Lambda
//! and the server construct theirs from (ADR-0001).

mod http;
mod postgres;
mod public;
mod random;
#[cfg(test)]
mod serving;
mod socket;
mod sql;
mod stream;
mod timer;

pub use http::{ConnectError, NativeHttp, native_http, reaching, waiting};
pub use lunarlight_egress_reqwest::BuildError;
pub use postgres::Timeouts;
pub use public::{PublicHttp, public_http};
pub use random::random_secret;
pub use socket::{NativeSocket, NativeSockets};
pub use sql::NativeSql;
pub use stream::{NativeStream, NativeStreams};
pub use timer::TokioTimer;
