# ADR-0125: A read that may pass is sent again in the run, and a source fails the run only after its polls fail in a row

**Status:** Accepted; extends [ADR-0026](0026-a-store-s-write-attempts-lock-and-tombstone-are-settings.md), whose `attempts` also bound a write settled by reading it back; extended by [ADR-0128](0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md), under which a poll cut short is recorded as `cut`; decision 4 extended by [ADR-0129](0129-a-source-may-wait-for-the-repository-it-names.md), under which a poll of a source that waits for what it names, answered as not found, is no failed poll; decisions 1 and 4 extended by [ADR-0133](0133-a-run-writes-its-activity-once-a-poll-keeps-what-each-project-last-announced-once-stops-at-its-deadline-and-tells-each-source-as-it-finishes.md), whose poll deadline bounds a wait and whose stop at that deadline is no failed poll
**Date:** 2026-12-05

## Context

A scheduled poll of lemonfiber/.github failed its run on one 502: GitHub
answered a read of the open pull requests with it, the source stopped,
and the run exited 1. The same run could not keep its activity record,
as a store write was answered with 502 too. A forge's 5xx, a 429 and a
read that timed out are answers that may not come again a second later,
and a red run for each turns a scheduled workflow's history into noise
that hides the failures that last.

GitHub answers a rate limit reached with 403 or 429, and its guidance
for them is that "if the `retry-after` response header is present, you
should not retry your request until after that many seconds has
elapsed"; where `x-ratelimit-remaining` is 0, not before
`x-ratelimit-reset`; and otherwise at least a minute later
([best practices](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api),
[rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api#exceeding-the-rate-limit)).
It gives no rule for a 5xx. herald already stops a poll on a rate limit
reached as one, naming when it resets.

A destination's post is not a read: sending it twice may post twice.
herald already finishes an interrupted announcement from its ledger and
reads a destination's posts back before it sends a step again
([ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md),
[ADR-0022](0022-a-read-back-that-fails-stops-the-step-and-pin-lookups-are-bounded.md)),
so a post that failed is taken up by the next run, not repeated blind.

## Decision

1. **A read that may pass is sent again within the run.** Every
   connection herald makes sends a `GET`, and a GraphQL query, again
   where it was answered with a server's own failure but 501, or with no
   answer in time or no connection. `[http] retries` (2, at most 8) says
   how many more times; the first wait is `[http] retry_wait` ("1s", at
   most "4s"), doubled before each time after. An answer's `Retry-After`
   is waited out in place of that, up to `[http] retry_after` ("1m", at
   most "4m"); one asking longer is not sent again. A 403 or 429 is sent
   again only where its `Retry-After` says when, within `retry_after`;
   one that says no `Retry-After` stops the poll as a rate limit, as
   before, so herald never asks a forge again sooner than it says. Each sending counts against the host's request limit as every
   request does. A host that gives herald no timer, a `wasi:http`
   component, sends each request once. `retries = 0` sends each once.
   A wait that would not end before the `until` of a run under way, the
   time its host stops its work ([ADR-0028](0028-work-keeps-within-its-host-s-limits-and-starts-no-send-it-cannot-finish.md)),
   is not taken: the answer stands as the request's own. Connections are
   shared by the runs a server holds at once, so the earliest `until`
   among them bounds each wait.
2. **A post, a mutation or any other write is never sent again by this
   layer.** The ledger and the read-back of ADR-0005 and ADR-0022 decide
   whether a step is sent again, in the next run.
3. **A store write answered as unreachable is settled by reading it
   back.** A record store reads the record again: where it holds what was
   written, the write landed; where it is unchanged, the write is made
   again, within `[store] attempts`; where another run changed it, the
   write lost the race as any conflict does. A write made again that is
   refused as lost fails as the write before it did: the read-back saw
   no other write, so what refuses it may be that write's own unfinished
   part, such as the Actions cache entry it reserved. A removal is
   settled the same way.
4. **A source fails the run only after its polls fail in a row.** The
   store keeps, in one record under the cursors, how many of each
   source's polls in a row failed and since when. A failed poll, or a
   report round whose cursor could not be kept, is a warning that names
   the count while it is under `[run] failing_polls` (3, at most 12); the
   poll that reaches it fails the run, and each after it does until a
   poll of that source succeeds and clears it. Where the record cannot be
   read or kept, the failure fails the run, as the count is not known. A
   route that stopped still fails the run, as before.
   A poll its source's forge, registry, feed or peer answered with a 4xx
   but 408 and 429, such as 401, 403 without a rate limit, 404 or 410,
   fails the run at once, however few polls failed before it: the same
   read is refused again until the config or its token changes. It is
   counted as every failed poll is, the standings keep the status it was
   refused with as `refused` until a poll of the source is not so
   refused, and its line says that the run fails at once. A 403 or 429 that is a rate limit stops the poll as one, as
   before.
5. **`herald status` names each failing source** after its entries:
   how many polls in a row failed, since when, and whether that fails
   its runs; where the last was refused for good, the status it was
   refused with and that its runs fail at once. `--format json` adds
   `sources`, each with its `refused` where it has one, and
   `failing_polls`; it exits 1 where a source's count reached
   `failing_polls` or its last poll was refused for good.

## Alternatives

| Option | Why not |
|--------|---------|
| **Retry inside each source** | Each of the dozens of listings would repeat the rule; the connection every source, store and peer shares applies it once. |
| **Retry every request, posts too** | A post answered with 502 may have landed; sending it again blind posts twice, which ADR-0005 forbids. |
| **A run never fails on a source** | A source that is gone, or a token that was revoked, would never be seen in a scheduled workflow's history. |
| **Count failures in the run's own memory** | Each scheduled run starts fresh; only the store spans runs. |
| **Count a refusal as any other failure** | A revoked token or a renamed repository is refused on every later poll; waiting `failing_polls` runs to say so only delays a failure no poll can pass. |
| **Keep the count in each source's cursor** | Owner members, report rounds and pulled sources keep other records or none; one small record covers every source and is read once by `herald status`. |

## Consequences

| Threat | What holds |
|--------|------------|
| A post sent twice | Only a `GET` or a request marked as a query is sent again; every post goes through the ledger |
| A run waiting for long on a forge that asks to | One wait is at most `retry_after`, and a request at most `retries` more times |
| An integration banned for asking while rate limited | A rate limit is asked again only after the `Retry-After` it gave |
| A host's request limit spent on retries | Each sending is counted on the same count the budget reads before each send starts |
| A lasting failure hidden as a warning | The run fails once `failing_polls` polls in a row failed, and `herald status` names the source from the first |
| A source refused for good hidden as a warning | A 4xx but 408 and 429 fails the run at its first poll |
| A retry wait outlasting the run's host | A wait that would not end before the earliest `until` of a run under way is not taken |
| Two runs counting the same source at once | The record is written with compare-and-set, tried again within `[store] attempts` |

## Related

- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): an announcement is sent once
- [ADR-0022](0022-a-read-back-that-fails-stops-the-step-and-pin-lookups-are-bounded.md): a read-back that fails stops the step
- [ADR-0026](0026-a-store-s-write-attempts-lock-and-tombstone-are-settings.md): the store's `attempts`, extended here
- [ADR-0028](0028-work-keeps-within-its-host-s-limits-and-starts-no-send-it-cannot-finish.md): the host's limits
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): `herald status`
