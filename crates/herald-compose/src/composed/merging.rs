//! `herald merge-queue` through a composed herald: each merge queue read
//! from its forge with its source's read credential, and, applied, each
//! pull request due handed to the forge's queue with the queue's own write
//! credential (ADR-0087).

use herald_core::Printed;
use herald_core::merging::AppliedBy;
use herald_flows::{
    Admission, Applier, BranchSaid, Handing, MergeQueueRead, Running, Stop, Wake, applied,
    merge_apply, merge_branch, merge_queues, merge_round, merge_served, served,
};
use herald_ports::{Keyring, Store};
use jiff::Timestamp;
use lunarlight_clock::{Clock as _, DynTimer, Timer};

use super::stepping::takes;
use super::{Composed, ServingOn, Started, Through};
use crate::counted::Counted;
use crate::host::Host;
use crate::hosting::Hosting;

/// The merge queue a name names, or every one, as printed.
struct Queues<'q>(Option<&'q str>, Printed);

impl<H: Host> Through<H> for Queues<'_> {
    type Done = Result<Vec<MergeQueueRead>, Stop>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        merge_queues(
            (serving.config, serving.connected, serving.ports),
            (self.0, self.1),
        )
        .await
    }
}

/// The base branch of the merge queue a name names, its failure as
/// printed.
struct Branch<'q>(&'q str, Printed);

impl<H: Host> Through<H> for Branch<'_> {
    type Done = Result<BranchSaid, Option<String>>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        merge_branch(
            (serving.config, serving.connected, serving.ports),
            (self.0, self.1),
        )
        .await
    }
}

/// The merge queue a name names, or every one, applied as printed.
struct Apply<'a, H: Host> {
    handing: &'a Handing<'a, Counted<H::Http>>,
    name: Option<&'a str>,
    printed: Printed,
}

impl<H: Host> Through<H> for Apply<'_, H> {
    type Done = Result<Vec<MergeQueueRead>, Stop>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        merge_apply(
            (serving.config, serving.connected, serving.ports),
            self.handing,
            (self.name, self.printed),
        )
        .await
    }
}

/// A merge round's steps, on the host serving herald's endpoint where
/// `serving` holds.
struct Round {
    serving: bool,
}

impl<H: Host> Through<H> for Round {
    type Done = Vec<MergeQueueRead>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        let flow = (serving.config, serving.connected, serving.ports);
        merge_round(flow, serving.merging, self.serving).await
    }
}

/// The steps of every queue a webhook wakes, as a host's own deferral
/// takes them after the webhook's answer.
struct Woken;

impl<H: Host> Through<H> for Woken {
    type Done = Vec<MergeQueueRead>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        let flow = (serving.config, serving.connected, serving.ports);
        merge_served(flow, serving.merging, None).await
    }
}

impl<'o, H: Host + 'o> Composed<'o, H>
where
    H: Send,
    H::Http: Send + 'static,
    H::Clock: Send + 'static,
    H::Sql: 'static,
    H::Kv: 'static,
{
    /// The merge queue `name`, or every one, read now, a private or
    /// internal repository's entries as `printed` says; nothing is written
    /// and no write credential is read (ADR-0087).
    ///
    /// # Errors
    ///
    /// Where no merge queue has the name.
    pub async fn merge_queues(
        &self,
        (name, printed): (Option<&str>, Printed),
    ) -> Result<Vec<MergeQueueRead>, Stop> {
        self.through(Admission::Once, self.started(), Queues(name, printed))
            .await
    }

    /// The merge queue `name`, or every one, read now as
    /// [`Composed::merge_queues`] reads it, and each pull request due
    /// handed to the forge's queue with the queue's own write credential,
    /// read from the host's secrets here alone, or stepped in herald's own
    /// queue, waiting with `timer` for a head its update has not moved yet
    /// (ADR-0087).
    ///
    /// # Errors
    ///
    /// Where no merge queue has the name.
    pub async fn merge_apply<T: Timer>(
        &self,
        (name, printed): (Option<&str>, Printed),
        timer: &T,
    ) -> Result<Vec<MergeQueueRead>, Stop> {
        let connect = self.connecting();
        let secrets = self.secrets();
        let handing = Handing {
            secrets: &secrets,
            connect: &connect,
            timer,
        };
        let apply = Apply::<H> {
            handing: &handing,
            name,
            printed,
        };
        self.through(Admission::Once, self.started(), apply).await
    }

    /// `work` done through everything composed, as `herald server` does
    /// it: where a merge queue's steps are the server's (`applied_by =
    /// "server"`), each round and each webhook of its source steps it, and
    /// where they are merge rounds' (`"rounds"`), each round does, with its
    /// own write credential, read from the host's secrets then alone,
    /// waiting with `timer` for a head its update has not moved yet
    /// (ADR-0087). Where none is, no write credential is reached.
    pub async fn serve<W: Through<H>, T: Timer>(&self, work: W, timer: &T) -> W::Done {
        if applied(&self.config, Applier::Round { serving: true }).is_empty() {
            return self.run(work).await;
        }
        let connect = self.connecting();
        let secrets = self.secrets();
        let handing = Handing {
            secrets: &secrets,
            connect: &connect,
            timer,
        };
        self.stepping(Admission::Once, self.started(), work, Some(&handing))
            .await
    }

    /// The base branch of the merge queue `name`, read now, with the
    /// methods its repository allows, or why the branch was not read, as
    /// `printed` prints failures; nothing is written and no write
    /// credential is read (ADR-0087).
    ///
    /// # Errors
    ///
    /// Where the branch was not read: why, where `printed` prints
    /// failures.
    pub async fn merge_branch(
        &self,
        (name, printed): (&str, Printed),
    ) -> Result<BranchSaid, Option<String>> {
        self.through(Admission::Once, self.started(), Branch(name, printed))
            .await
    }
}

impl<'o, H: Host + Send + 'o> Composed<'o, H> {
    /// A merge round, where none is running: the steps of every queue with
    /// `applied_by = "rounds"`, and, where this host serves herald's
    /// endpoint, of every one with `"server"`, each with its own write
    /// credential, read from the host's secrets then alone, within the time
    /// a round may run here (ADR-0087). None where herald takes no steps
    /// here, or no such queue is configured.
    pub async fn merge(&self) -> Vec<MergeQueueRead> {
        let Some((timer, serving, _running)) = self.rounding() else {
            return Vec::new();
        };
        self.handed((Admission::Once, self.lasting()), timer, Round { serving })
            .await
    }

    /// The timer a merge round pauses with, whether this host serves
    /// herald's endpoint, and the round marked running, where herald takes
    /// steps here, a queue's steps are a round's, and no round is running.
    fn rounding(&self) -> Option<(&dyn DynTimer, bool, Running<'_>)> {
        let hosting = self.hosting?;
        let serving = hosting.endpoint();
        let timer = self.host.pauser().filter(|_| hosting.steps())?;
        if applied(&self.config, Applier::Round { serving }).is_empty() {
            return None;
        }
        Some((timer, serving, Running::start(&self.merging)?))
    }

    /// The steps of every queue with `applied_by = "server"`, as the
    /// deferral a webhook woke takes them on this host, a Worker's Durable
    /// Object alarm among them, within the time it may run here (ADR-0087).
    /// None where this host takes no such steps.
    pub async fn wake(&self) -> Vec<MergeQueueRead> {
        let Some(timer) = self.woken() else {
            return Vec::new();
        };
        let started = self.lasting();
        self.handed((Admission::Once, started), timer, Woken).await
    }

    /// The timer a webhook's wake of the queues with `applied_by =
    /// "server"` pauses with, where this host takes their steps and a
    /// deferral of its own wakes them.
    pub(super) fn woken(&self) -> Option<&dyn DynTimer> {
        let hosting = self.hosting?;
        let wakes = takes(hosting, AppliedBy::Server)
            && hosting.wakes() != Wake::Rounds
            && !served(&self.config, None).is_empty();
        self.host.pauser().filter(|_| wakes)
    }

    /// Where a round starting now counts its outbound requests from, and
    /// when the time a round may run here ends, where the platform bounds
    /// it.
    fn lasting(&self) -> Started {
        let Started { from, kind, .. } = self.round_started();
        Started {
            from,
            until: self.hosting.and_then(Hosting::lasts).map(|lasts| {
                self.host
                    .clock()
                    .now()
                    .checked_add(lasts)
                    .unwrap_or(Timestamp::MAX)
            }),
            kind,
        }
    }

    /// `work`, admitted as `admission` from `started`, done with the merge
    /// queues' steps taken through `timer`.
    pub(super) async fn handed<W: Through<H>>(
        &self,
        (admission, started): (Admission, Started),
        timer: &dyn DynTimer,
        work: W,
    ) -> W::Done {
        let connect = self.connecting();
        let secrets = self.secrets();
        let handing = Handing {
            secrets: &secrets,
            connect: &connect,
            timer,
        };
        Box::pin(self.stepping(admission, started, work, Some(&handing))).await
    }
}
