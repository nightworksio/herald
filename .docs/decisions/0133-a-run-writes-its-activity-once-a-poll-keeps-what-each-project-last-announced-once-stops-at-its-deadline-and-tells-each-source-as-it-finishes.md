# ADR-0133: A run writes its activity once, a poll keeps what each project last announced once, stops at its deadline, and tells each source as it finishes

**Status:** Accepted; extends [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md) decisions 1 and 4, [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md) decision 1, [ADR-0025](0025-routes-and-sources-go-at-once-within-limits-and-a-session-keeps-where-it-stands.md) decision 3 and [ADR-0028](0028-work-keeps-within-its-host-s-limits-and-starts-no-send-it-cannot-finish.md) decision 4
**Date:** 2026-12-06

## Context

A run kept each activity entry (ADR-0099) by reading the whole of its UTC
day's record and writing it back with compare-and-set, once for each
event. On a `git-branch` store (ADR-0005) every write is one commit through
the Contents API and every read downloads the whole file, so a poll of N
events rewrote a growing file N times. A poll also wrote what each project
last announced (ADR-0016) once for each route of each event.

On `lemonfiber/.github`, poll run 47640295046 made 614 commits on its
`herald-state` branch between 10:47:14Z and 11:07:30Z on 2026-12-06: 473
to `activity/2026-12-06.json`, 68 to the ledger, 54 to cursors, 17 to
what projects last announced and 2 to listings. That day's activity file
reached 497 KB. The job reached its 20-minute timeout and was cancelled,
so no cursor it had not yet written was kept, the next poll found the
same events again, and nothing the run had done was printed: the CLI
told every source's lines only at its exit.

Run limits already exist for hosts that stop work: `[server.work]` sets
how long the work a request leaves may run and how many requests it may
make (ADR-0028), checked before each source and each step. A poll on the
CLI had no limit. GitHub Actions gives a job no variable naming its
timeout; GitLab CI names it in `CI_JOB_TIMEOUT`.

## Decision

1. **A run gathers its activity entries and writes them once.** An entry
   is held in memory until the run ends: a CLI command, a request answered
   or the work it leaves, or a scheduled round. Then the record of each
   UTC day its entries fall on is read and written once, with ADR-0099's
   compare-and-set as often as `[store] attempts` says. `activity.most`
   and the store's room for one record bound the entries one by one, as
   before. A run that crosses midnight writes each day's entries to that
   day's record. An entry not kept is heard and told once, as before.
   Refused requests are still counted and written as ADR-0104 says.
2. **A poll also writes its entries at a checkpoint.** Where its time or
   requests run out (decision 4), the entries gathered so far are written
   before it stops taking sources or events, so a poll the host stops
   later still keeps what it did.
3. **A poll keeps what each project last announced once for each source
   it polls.** Once a source's or an owner's member's events are
   announced, each project they name is read and written once, every
   event's routes folded in. This happens before the cursor is written.
   Where it cannot be kept, the cursor stays where it was and says why, so
   the next poll offers those events again. `herald announce`, a webhook's
   work, a group and a route's quiet hours keep it as each route answers.
4. **A poll stops taking work at its deadline, `[run] deadline` after it
   starts: "15m" where absent.** The deadline is the run's time in
   ADR-0028's budget, on every host and in every driver. No source starts,
   no event is taken and no step is sent once no more than
   `[server.work] spare` is left; a deadline no longer than `spare` is a
   mistake in the config. herald reads no CI's job timeout for it. A route
   stopped by the limit stops the poll's other events too. A step already
   sent finishes. The source's cursor stays where it was, its activity is
   written, and the next poll takes the rest. The ledger keeps every
   landed step, so nothing is sent twice. The deadline is the `until`
   that bounds a wait before a read is sent again
   ([ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)
   decision 1).
5. **A poll stopped by its limit is a warning, not a failure.** A stop at
   the run's limit, of a source, of a route or of a cursor, is told as a
   warning, and the CLI exits 0 unless another stop failed. It is no
   failed poll (ADR-0125 decision 4): a source the limit stopped before
   it was read stands as it did, its count of failed polls neither
   raised nor cleared. Where the
   deadline was reached, the CLI also says "The poll stopped at its
   deadline, <deadline> after it began; the rest waits for the next
   poll.", as a `::warning` annotation on GitHub Actions. `herald doctor`
   says how long a poll takes work.
6. **A poll tells each source as it finishes.** The CLI prints a source's
   lines, and an owner member's, as soon as that source or member is
   done, not at the run's exit. A cancelled poll has told everything it
   finished. A sweep that failed is told once the round is over and how
   its source stands is kept, so its line names how many of its polls in
   a row failed and whether that fails the run (ADR-0125).
7. **Each other write stays where it is.** The ledger's claim, attempt
   and landing are written around each step, in ADR-0005's order, which
   makes a send happen once. A cursor is written as its source or member
   finishes, so a stopped run keeps each source it finished. An owner's
   listing and memberships, held tags, groups and quiet holds are written
   as each changes, as later steps in the run read them.

## Alternatives

| Option | Why not |
|--------|---------|
| **Batch on `git-branch` alone** | Every store paid one read and one write per event; a run's entries batch the same way on all of them. |
| **Write a run's cursors at its end** | A run stopped before its end would keep no cursor, and the next would find every event again. |
| **One commit holding every record a run changed** | It needs a multi-file commit in every branch store's port, and the ledger must still be written around each step. |
| **Advance a stopped source's cursor past the events it took** | A cursor holds validators and listings for its whole answer; a part of one cannot be kept apart. The ledger makes the events taken cost a read on the next poll. |
| **Read the deadline from the job's timeout** | GitHub Actions does not expose it, and a deadline read from GitLab's `CI_JOB_TIMEOUT` alone would differ from host to host. |
| **A fixed deadline** | A job's timeout and a host's limit are the operator's to set, and the deadline must stay below them. |
| **A stop at the deadline exits 1** | Nothing failed, and a red run each time a backlog drains hides the runs that did fail. |
| **Print every source at the run's end** | A run cancelled by its job's timeout prints nothing. |

## Consequences

- A poll writes one activity commit for each UTC day it ran on, and one
  for each project a source announced, rather than one for each event
  and route.
- Entries a run gathered are lost where the process is killed before its
  end or its checkpoint. A poll stops at its deadline well before a job's
  usual timeout, so this needs a kill from outside.
- A backlog larger than one poll can take drains over several polls, each
  one green.

## Related

- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the ledger's order, kept
- [ADR-0016](0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md): what each project last announced
- [ADR-0025](0025-routes-and-sources-go-at-once-within-limits-and-a-session-keeps-where-it-stands.md): what a project last announced kept route by route, extended here for a poll
- [ADR-0028](0028-work-keeps-within-its-host-s-limits-and-starts-no-send-it-cannot-finish.md): the run's budget, extended here with a poll's deadline
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the activity record, extended here
- [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md): a wait before a read is sent again, and the count of failed polls, extended here
- [ADR-0104](0104-refused-inbound-requests-are-counted-for-each-place-and-reason-apart-from-the-day-s-entries.md): refused requests, unchanged
