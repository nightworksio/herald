//! Records an earlier herald kept on the branch, moved to where the store
//! keeps them.

use herald_core::Attempts;
use herald_ports::StoreError;
use lunarlight_forge::{Error, MOST_TEXTS};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_store::{FailedKind, Kv as _};
use lunarlight_store_forge::{Moved, Moving};

use super::BranchRecords;
use super::old::Old;

/// How many records are read and moved at once: as many as one query of a
/// forge's GraphQL API reads. A rewrite that stops keeps what it moved.
const AT_ONCE: usize = MOST_TEXTS;

/// What the store says of a forge's `error`: unavailable where it may
/// answer otherwise later, and refused where it would refuse again.
pub(super) fn failed(error: Error) -> lunarlight_store::StoreError {
    if error.transient() {
        lunarlight_store::StoreError::unavailable(error)
    } else {
        lunarlight_store::StoreError::refused(error)
    }
}

impl<H: Http + Send, R: Random> BranchRecords<H, R> {
    /// Moves every record an earlier herald kept on the branch to where the
    /// store keeps it, tried `attempts` times where another run writes the
    /// branch meanwhile or the forge does not answer.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer what is on the branch, or a record
    /// could not be moved: what was moved stands, and the next run moves the
    /// rest.
    pub(super) async fn rewritten(&self, attempts: Attempts) -> Result<(), StoreError> {
        for _ in 1..attempts.get() {
            if self.none_kept().await? {
                return Ok(());
            }
            match self.moved(attempts).await {
                Err(error) if error.failed() == FailedKind::Unavailable => {}
                moved => return moved.map_err(|error| self.unfinished(&error)),
            }
        }
        if self.none_kept().await? {
            return Ok(());
        }
        self.moved(attempts)
            .await
            .map_err(|error| self.unfinished(&error))
    }

    /// Whether the branch holds no record as an earlier herald kept them.
    async fn none_kept(&self) -> Result<bool, StoreError> {
        let old = Old::at(&self.branch.repository, &*self.http, &self.branch.name);
        Ok(old.kept().await?.is_empty())
    }

    /// Moves every record an earlier herald kept at the branch's head, as
    /// one read of it finds them, some at a time.
    async fn moved(&self, attempts: Attempts) -> Result<(), lunarlight_store::StoreError> {
        let old = Old::head(&self.branch.repository, &*self.http, &self.branch.name).await?;
        for some in old.records().await?.chunks(AT_ONCE) {
            let moves = old.read(some).await?;
            if !moves.is_empty() {
                self.settled(moves, attempts).await?;
            }
        }
        Ok(())
    }

    /// Moves `moves`: where the store holds a record already, which a herald
    /// that knows only the old files wrote again, the store's stands and the
    /// old files go.
    async fn settled(
        &self,
        mut moves: Vec<Moving>,
        attempts: Attempts,
    ) -> Result<(), lunarlight_store::StoreError> {
        for _ in 0..=attempts.get() {
            let answers = self.kv.moving(moves.clone()).await?;
            let mut held = Vec::new();
            for (mut moving, answer) in moves.into_iter().zip(answers) {
                if matches!(answer, Moved::Made(_) | Moved::Same(_)) {
                    continue;
                }
                match self.kv.get(&moving.pair.key).await {
                    Ok(standing) => {
                        if let Some(standing) = standing {
                            moving.pair.value = standing.value;
                        }
                    }
                    Err(error) if error.failed() == FailedKind::Foreign => {
                        return Err(lunarlight_store::StoreError::refused(format_args!(
                            "{} is kept where a file herald did not write stands",
                            moving.pair.key.join("/")
                        )));
                    }
                    Err(error) => return Err(error),
                }
                held.push(moving);
            }
            if held.is_empty() {
                return Ok(());
            }
            moves = held;
        }
        Err(lunarlight_store::StoreError::unavailable(
            "records kept changing while herald moved them",
        ))
    }

    /// Why the branch's records could not all be moved, and what mends it.
    fn unfinished(&self, error: &lunarlight_store::StoreError) -> StoreError {
        StoreError::unavailable(format_args!(
            "the branch {branch} of {repository} holds records as an earlier herald kept them, which herald rewrites before it reads any, and the rewrite stopped: {reason}; give the store a token that may write the branch and run herald again, which goes on from what is rewritten",
            branch = self.branch.name,
            repository = self.branch.repository.path(),
            reason = error.reason()
        ))
    }
}
