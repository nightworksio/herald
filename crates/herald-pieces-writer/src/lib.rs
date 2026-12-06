//! The pieces writer (ADR-0017): a Spin component, deployed in herald's
//! application only while a secret is set up, that keeps a secret too long
//! for a variable in pieces in the key-value store herald joins them from.
//! It answers `PUT` and `DELETE` on `/herald/pieces/<NAME>` from a request
//! holding its own secret, and nothing else; herald itself writes no piece.

pub mod asked;
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
mod component;
