//! A person's GitLab Approve token stored from standard input, or deleted,
//! by the operator (ADR-0110).

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use herald_compose::{Host, Hosting, ServingOn, Through};
use herald_config::{Config, Uses};
use herald_core::{Lines, SourceName};
use herald_flows::{Handed, approve_token_by_operator, approve_token_shaped};
use herald_ports::{Keyring, Store};
use lunarlight_secret::Secret;

use super::cli::Tokening;
use super::output::say;
use super::stores::composed;
use super::{Connect, DONE, place};

/// What the operator asks of a person's token: stored, where it is given,
/// or deleted.
struct TokenRequest<'a> {
    source: SourceName,
    person: &'a str,
    token: Option<Secret<String>>,
}

impl<H: Host> Through<H> for TokenRequest<'_> {
    type Done = Result<Handed, String>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        approve_token_by_operator(serving, (&self.source, self.person), self.token.as_ref()).await
    }
}

/// The token the operator gives on `input`: its first line.
///
/// # Errors
///
/// Where it cannot be read or is no token.
fn token_read(input: &mut dyn BufRead) -> Result<Secret<String>, String> {
    let mut line = String::new();
    input
        .read_line(&mut line)
        .map_err(|error| format!("standard input could not be read: {error}"))?;
    approve_token_shaped(&line)
}

/// Answers `tokening`: the token read from `input` stored for its person,
/// or the one kept deleted, saying what was done.
///
/// # Errors
///
/// Where the token cannot be read, the store or the source cannot be
/// reached, or storing or deleting failed.
pub(crate) async fn tokening(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    (tokening, input): (&Tokening, &mut dyn BufRead),
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    let (source, person, token) = match tokening {
        Tokening::Store { source, person } => (source, person, Some(token_read(input)?)),
        Tokening::Delete { source, person } => (source, person, None),
    };
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Reads,
        place(vars),
    )
    .await?;
    let asked = TokenRequest {
        source: SourceName::new(source),
        person,
        token,
    };
    let done = composed.run(asked).await?;
    let said = match done {
        Handed::Stored(None) => {
            format!("herald keeps {person}'s Approve token for {source}, sealed.")
        }
        Handed::Stored(Some(ends)) => format!(
            "herald keeps {person}'s Approve token for {source}, sealed; GitLab says it ends at {ends}."
        ),
        Handed::Deleted => format!("herald keeps no Approve token of {person}'s for {source}."),
    };
    say(out, &said);
    Ok(DONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_operator_s_token_is_the_first_line_given_and_must_be_one() {
        let read = token_read(&mut "  glpat-approve \nmore\n".as_bytes()).unwrap();
        assert_eq!(read.expose(), "glpat-approve");
        for given in ["", "\n", "two words\n"] {
            assert_eq!(
                token_read(&mut given.as_bytes()).err(),
                Some(herald_flows::APPROVE_TOKEN_UNSHAPED.to_owned())
            );
        }
        let unread = token_read(&mut &b"\xff\n"[..]).err().unwrap_or_default();
        assert!(unread.starts_with("standard input could not be read"));
    }
}
