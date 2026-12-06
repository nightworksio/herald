//! The live checks, run as `cargo test -p herald-live --test live`, with a
//! filter such as `discord` to run one service's (ADR-0120).

use std::process::ExitCode;

fn main() -> ExitCode {
    herald_live::run()
}
