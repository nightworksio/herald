//! `herald merge-queue`: each merge queue's entries read from its forge,
//! each with what the queue does next and why; a dry run that writes
//! nothing and reads no write credential, unless `--apply` takes the steps
//! (ADR-0087). Like `herald queue`'s rows, a private or internal
//! repository's entries are withheld and counted unless the output is said
//! private.

use std::collections::BTreeMap;
use std::io::Write;

use herald_compose::Hosting;
use herald_compose::told::why;
use herald_compose::told::{queue_lines, stepped};
use herald_config::{Config, Uses};
use herald_core::{Lines, Printed};
use herald_native::TokioTimer;

use super::output::{Logged, say};
use super::stores::composed;
use super::{Connect, DONE};

/// What prints what `herald merge-queue` withholds.
const PRIVATE_HINT: &str = "--private, or [cli] private, prints";

pub(crate) async fn merging(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    (asked, apply): ((Option<&str>, Printed), bool),
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Merges,
        "merge-queue",
    )
    .await?;
    let read = if apply {
        Box::pin(composed.merge_apply(asked, &TokioTimer)).await
    } else {
        Box::pin(composed.merge_queues(asked)).await
    }
    .map_err(|stop| why(&stop))?;
    if read.is_empty() {
        say(
            out,
            "no merge queue is configured; add a [merge_queues.<name>] table",
        );
    }
    for line in read.iter().flat_map(|read| queue_lines(read, PRIVATE_HINT)) {
        say(out, &line);
    }
    Ok(DONE)
}

/// `herald merge`: a merge round, each queue with `applied_by =
/// "rounds"` stepped with its own write credential, a private or internal
/// repository's entries stepped and withheld from what is said (ADR-0087).
pub(crate) async fn round(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut Logged<'_>,
) -> Result<u8, Lines> {
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Polls,
        "merge",
    )
    .await?;
    let read = composed.merge().await;
    if read.is_empty() {
        out.info("No merge queue has applied_by = \"rounds\", so the merge round took no step.");
    }
    out.all(read.iter().flat_map(stepped));
    Ok(DONE)
}
