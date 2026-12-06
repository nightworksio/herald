# ADR-0127: A signal a source takes later is first polled as a new source is

**Status:** Accepted; extends [ADR-0003](0003-every-source-becomes-one-neutral-event.md) decision 4, whose quiet first poll also holds for each signal a source takes later
**Date:** 2026-12-05

## Context

Under [ADR-0003](0003-every-source-becomes-one-neutral-event.md) decision
4, the first poll of a new source records what is there and announces
only its newest `backfill`. Whether a poll was a source's first was read
from its cursor alone: a source with a cursor announced every event its
poll found that the cursor had not seen. So a forge source that announced
releases and then took `issue`, `pull-request`, `run`, `alert` or
`milestone` as well announced, on its next poll, every issue, pull
request, run, alert or milestone the listing named, up to its `page`: a
flood the first poll of a new source exists to prevent.

[ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md)
decision 8 already keeps a source that takes packages later quiet, by
whether its cursor keeps the validators of a package listing. No other
signal had such a mark, and the listings of runs, alerts, pull requests,
issues and milestones keep their validators under their own names.

## Decision

1. **A cursor keeps the signals its source's last poll asked**, as
   `polled`: a forge source's `signals`, a repository source's and each
   member's of an owner source alike. A webhook delivery leaves them as
   they were. A source that asks no signals, a registry, a feed or
   another herald, keeps none.
2. **A signal a poll asks that its cursor does not name is begun.** Of
   the events of a begun signal, a poll announces only the newest
   `backfill` its cursor has not seen, none where absent, as the first
   poll of a new source does. The events of every other signal are
   announced as before: each the cursor has not seen, and each edited
   Release it watches. A source with no cursor has its first poll, as
   before.
3. **A cursor written before it kept them names no signal.** A poll
   reads a signal as polled before where its cursor keeps what a poll
   of the signal leaves: the validators or watched notes of the release
   listing, the validators of the tag, package or run listing, or of a
   listing of check suites, statuses, alerts, pull requests, issues or
   milestones. It also reads it so where the poll found nothing of the
   signal, or where the cursor has seen something of it the poll found.
   Otherwise the signal is begun. So a cursor kept before this decision
   announces as before, and from its next poll on names the signals. A
   member an owner polls together with the others through GraphQL keeps
   no validators of its releases, so one whose cursor names no signal is
   read as having polled the releases.
4. **A member that joins an owner after its first listing** announces
   what it published since it joined, as before
   ([ADR-0029](0029-an-owner-source-polls-each-repository-it-takes-on-its-own.md));
   a member a poll reads with a cursor begins a signal as a repository
   source does.
5. **The poll's line names the signals it began**: `<source>: 3 found, 0
   new; first poll of issue, whose events are announced as backfill
   asks`.
6. **Package versions keep [ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md)
   decision 8**: a source that takes packages later remembers the
   versions it first finds without announcing them, whatever its
   `backfill`.

## Alternatives

| Option | Why not |
|--------|---------|
| **Mark each signal by validators it keeps, as packages do** | The listings of runs, alerts, pull requests, issues and milestones keep their validators under names of their own, some under several. One set of the signals a poll asked names them all alike, by what it asked rather than by what each listing answered. |
| **Treat a cursor that names no signal as polling every signal for the first time** | Every source with a cursor kept before this decision would go quiet for one poll, and drop what was published since its last poll. |
| **Announce every event of a signal taken later** | A repository's open issues, pull requests and recent runs, up to `page` of each, posted at once. |
| **Ask the operator to clear the cursor when adding a signal** | Clearing it makes the next poll a new source's first, so a release published since the last poll goes unannounced; and a change that floods unless a step is remembered is no default. |

## Consequences

- Adding a signal to a source posts nothing of what is already there,
  or its newest `backfill`, and announces what comes after.
- Removing a signal and adding it again later begins it again: what it
  published in between is not announced, beyond `backfill`.
- The first poll of a tag signal taken later reads in full each tag its
  listing names that the cursor has not seen and no Release names, as a
  source with a cursor reads its tags; only a new source's first poll
  reads no more than its newest `backfill`.
- A cursor kept before this decision whose poll finds only events of a
  signal it has not seen, and that keeps no validators of it, begins that
  signal once. The releases of an owner's member read through GraphQL
  are not begun so: each new one is announced.
- The cursor holds the names of the signals its source asks, a few bytes.

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): a new source's first poll starts quiet, decision 4 extended here
- [ADR-0029](0029-an-owner-source-polls-each-repository-it-takes-on-its-own.md): an owner polls each repository on its own, and a member that joins later
- [ADR-0031](0031-a-source-announces-releases-tags-or-both-and-tells-a-pre-release-by-its-own-rule.md): a source announces releases, tags or both
- [ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md): a source that takes packages later stays quiet, decision 8
- [ADR-0126](0126-a-poll-hears-an-issue-reopened-by-the-state-its-cursor-last-listed-it-in.md): what a poll's cursor keeps of the issues it lists
