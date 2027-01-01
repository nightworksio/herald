# ADR-0005: An announcement is sent once, finished if interrupted, and kept in any of nine stores

**Status:** Accepted; decisions 5 and 7 superseded in part by [ADR-0011](0011-markers-count-only-on-herald-s-own-posts-a-route-keeps-one-pin-and-a-lock-archives.md); the stores extended by [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md); a read-back that fails extended by [ADR-0022](0022-a-read-back-that-fails-stops-the-step-and-pin-lookups-are-bounded.md); routes at once and session positions extended by [ADR-0025](0025-routes-and-sources-go-at-once-within-limits-and-a-session-keeps-where-it-stands.md); write attempts, the repo-variables lock and the fastly-kv tombstone made settings by [ADR-0026](0026-a-store-s-write-attempts-lock-and-tombstone-are-settings.md); the git-branch store's Forgejo counterpart, `forgejo-branch`, added by [ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md); its GitLab counterpart, `gitlab-branch`, added by [ADR-0103](0103-a-gitlab-project-keeps-herald-s-records-on-a-branch-as-numbered-versions-each-written-by-one-commit.md); the `d1` store, and ADR-0017's `durable-object`, reached from the CLI at the Worker's store endpoint under [ADR-0119](0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md); the `repo-variables` store's GitHub App tokens added by [ADR-0118](0118-a-repo-variables-store-writes-with-a-token-herald-mints-as-a-github-app-holding-variables-write-on-the-repository-alone.md); the `git-branch` store's reads after a run's own write amended in place on 2026-12-10; DynamoDB taken out of decision 5's stores that count writes on 2026-12-11 by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md); decision 3's complete entry marked found again, and its expiry, amended in place on 2026-12-13 under [ADR-0128](0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md); how a branch holds herald's records amended by [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) on 2026-12-14; the `git-branch` store kept in Lunarlight's branch store under [ADR-0156](0156-a-branch-keeps-herald-s-records-in-lunarlight-s-branch-store-and-herald-rewrites-what-an-earlier-herald-kept-there.md); the path of a record of a long name, and looking for it under both of its names, amended by [ADR-0159](0159-a-record-s-long-name-is-its-digest-and-a-record-kept-under-the-name-itself-is-still-found.md)
**Date:** 2026-10-31

## Context

An announcement posted twice is the failure everyone notices. Reruns are
routine: a workflow re-run after a flaky step, a webhook redelivered, a poll
that overlaps the last one, a serverless invocation retried by its platform.
Each of them must find that the announcement already happened.

An announcement half-posted is the failure nobody notices. On Discord an
announcement is a conversation: post, crosspost, open a thread, post the
overflow into it, pin. A run that dies after the post and before the thread
leaves a release with no thread, and no error anywhere.

The state that prevents both has to live somewhere, and herald needs nothing
long-lived (ADR-0002). An Actions-only adopter has no database. A Worker has
D1, a Lambda has DynamoDB, a container has SQLite. An adopter with no store at
all still has the destination, and the destination holds the posts.

## Decision

1. **Every announcement has a deterministic key.** The key is the SHA-256 of
   the route's `id` and the event's identity (ADR-0003), written in hex. A
   route's `id` is required and stable, so renaming a route's other settings
   changes no key.

2. **An announcement is a list of steps, and the ledger records each one that
   lands.** The plan for a route's destination lists the steps in order, for
   example: post the announcement, crosspost it, open its thread, post each
   overflow chunk, and pin it. For the ActivityPub actor there is also one
   step that delivers it to every follower's inbox. Each delivery is kept as
   its own record, under the announcement's key and the inbox, so an entry
   does not grow with the followers; the step lands once every delivery has.
   A landed step is recorded with what the destination answered: the message
   id, the thread id and the permalink.

3. **The plan reads the ledger.**
   - With no entry for the key, it plans every step.
   - With a partial entry, it plans the steps that have not landed, in order.
   - With a complete entry, it plans nothing. Where the event's time is
     not fixed, as a tag's or a run's, and the later of the entry's
     `claimed` and its `found` is older than half of `[store]
     keep_ledger`, the run writes `found` as now with a compare-and-set.
     Housekeeping forgets an entry `keep_ledger` after the later of the
     two, so an entry is kept while its source still lists the item
     ([ADR-0128](0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md)).

   It is a pure step in the core, and property tests hold it (ADR-0008).

4. **A run claims a key before it sends, and records each step before the
   next.**
   - **The claim.** The claim is a compare-and-set that writes a lease, whose
     expiry is read from `Clock`. A concurrent run sees the lease, sends
     nothing for that key, and says so.
   - **Each step.** Each landed step is recorded with a compare-and-set
     before the next step is sent.
   - **A run that stops part-way.** It exits non-zero. It names what landed
     and what remains, and the next run sends what remains.
   - **An expired lease with an unrecorded step.** The step may have landed
     before its run died. Before resending it, herald asks the destination
     where it can: a destination marker (decision 7), a Matrix transaction id,
     a Mastodon idempotency key, or a Discord `nonce` with `enforce_nonce`.

5. **The `Store` port holds four things, with a transactional
   compare-and-set** (ADR-0001):
   - the **ledger**: entries by key, with their steps and leases;
   - **cursors**: what each polled source has seen (ADR-0003);
   - **schedules**: housekeeping that falls due, such as a thread to archive
     after seven days;
   - **subscriptions**: Slack and Matrix subscribers, and ActivityPub
     followers. Discord's subscriptions are its roles, which Discord keeps.

   Every record carries a schema version, and a store reads the versions
   before its own.

   A store with no version of its own per record (the SQL stores) counts
   each record's writes. Each record draws a random epoch
   when it is made, so a record removed and written again never takes an
   earlier token back, and no write waits on any other record's.

   **Sealed records.** `git-branch`, `repo-variables` and `actions-cache` live
   where others can write: whoever can push to the branch, write variables or
   save a cache entry under the prefix. Each of these stores therefore names a
   store `key`, and every record is sealed with an HMAC-SHA256 under it, over
   the record's path and bytes. A record herald did not seal, or one moved to
   another path, reads as corrupt. A listing skips it and housekeeping names
   it. Every other store that keeps records seals them too when its options
   name a `key`. A seal does not tell an earlier record herald sealed at the
   same path from the current one, so whoever can write the store can still
   put back what herald wrote there before.

6. **Nine stores, each where it can run.**

   | Store | Kept in | Usable from | Compare-and-set by |
   |-------|---------|-------------|--------------------|
   | `sqlite` | a file, on a volume or a persistent disk | the container, and the CLI on a machine that keeps its disk | a transaction over `Sql` |
   | `postgres` | a Postgres database | the CLI, the Lambda and the container | a transaction with row versions over `Sql` |
   | `d1` | Cloudflare D1 | the Worker, through its binding | conditional statements in one batch over `Sql` |
   | `dynamodb` | an AWS DynamoDB table | the Lambda and the CLI | conditional writes, over `Http` with SigV4 |
   | `deno-kv` | Deno KV | the Deno driver | an atomic check of versionstamps over `Kv` |
   | `markers` | the destination's own posts | every layer | the destination's own idempotency |
   | `git-branch` | one directory per record on a `herald-state` branch (ADR-0156) | Actions, and the CLI anywhere with a token that may push | a write naming the blob it replaces, whose stamp no other write has, which the contents API refuses once the file has changed |
   | `actions-cache` | generations of the Actions cache | Actions | creating the next generation, which the cache service refuses if it exists |
   | `repo-variables` | repository variables | Actions, with a token that may write variables or one herald mints as a GitHub App (ADR-0118) | a lock variable, whose creation the API refuses if it exists |

   A claim is one only where a read is of the last write. A `postgres` whose
   server is a standby is refused. A `dynamodb` table is one every herald
   reaches in one region, or a global table with multi-Region strong
   consistency (MRSC); DynamoDB does not say which it is, so `herald doctor`
   says what it needs.

   SQLite, Postgres and D1 stores are written over the `Sql` port, Deno KV over
   `Kv`, and the rest over `Http`. The driver supplies the connection
   (ADR-0001).

   The `git-branch` store makes its branch. Before its first write a run
   reads the branch. Where there is none, it makes one commit with no
   parent, holding only a `README.md`, and names it by creating the
   reference. GitHub refuses a
   reference that exists, so of two runs making the branch at once one
   names it and the other writes on that one's branch. GitHub makes no
   reference in an empty repository, so there a first commit on any branch
   comes before herald's first write.

   GitHub may answer a read of the branch with a record as it was before
   a write it has just taken, while it checks each write against the
   branch's head. So where the branch answers a record as it was before the
   run's own last write of it, the run reads the record at the commit that
   write made, and a directory it lists holds what it wrote. A record
   another run wrote since is still refused at the run's next write of it.
   A write that made no commit, refused or not answered, sends the record's
   next read to the branch.

   Every write to `actions-cache` uploads every record it keeps, and each
   generation counts against the cache's quota. So by default it keeps only
   the ledger, cursors, schedules and deliveries. Its `keeps` setting adds any
   of subscriptions, pins, notes, latest and keys. The config refuses, and
   doctor names, a feature that needs a kind the store does not keep.

   The Actions cache keeps what a run saves for runs on its ref, and every
   run restores what a run on the default branch saved; a run on one tag
   never restores what a run on another saved
   ([GitHub](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#restrictions-for-accessing-a-cache)).
   A generation a release's run saved on its tag would be lost to every
   later run, and the default branch's polls would announce that release
   again. So `actions-cache` saves a generation only from a run on the
   repository's default branch (`saves = "default-branch"`, where absent):
   herald's Action hands on the default branch, which the event's
   repository names or, for a scheduled run, the API answers, and a run on
   a tag, a pull request or another branch reads the records and refuses
   every write, saying the ref it is on and to announce from the default
   branch. A release's workflow announces it by dispatching herald's
   workflow on the default branch (`gh workflow run <workflow> --ref
   <default branch>`), a `workflow_dispatch` run GitHub starts even where
   the run's own token dispatches it. `saves = "each-ref"` lets a run on
   any ref save, for a job that reads back only what runs on its own ref
   saved, as CI's dogfood job does; doctor warns that records then split
   per ref.

   GitHub gives a job read-only access to the cache for a trigger someone
   outside the repository can fire, or where the workflow sets
   `cache-mode: read`, and names the access in `ACTIONS_CACHE_MODE`
   ([GitHub](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching)),
   which herald's Action hands on. Where it is `read`, the store reads its
   records and refuses every write, saying why, rather than losing the save
   it was given. Where it is `write-only` or `none`, which restore nothing,
   the store does not open, as it reads its records before each write.

7. **The `markers` store reads the destination's own posts.**
   - **Where the key goes.** Each announcement carries its key in the most
     invisible place the platform keeps (ADR-0004).
   - **The ledger.** The store finds the key among the destination's recent
     posts. It reads which steps landed from the post itself: whether it was
     crossposted, whether it has a thread, and whether it is pinned. A rerun
     is therefore safe with no store but the destination.
   - **What it cannot hold.** It holds no cursors and no herald-kept
     subscriptions, because a destination has nowhere to keep them.
   - **Schedules.** It derives schedules from the threads the destination
     lists.
   - **What doctor names.** A config that polls or keeps subscribers on
     `markers` alone is named by doctor (ADR-0002). So is a destination that
     cannot read back its posts, such as a webhook.

8. **One conformance suite holds every store.**
   - **Where it lives.** The suite is in `herald-testing`. The `Store` port
     has one narrow trait per kind of record (the ledger, cursors,
     schedules, subscriptions, pins, admitted deliveries, Notes, what each
     project last announced, and deliveries to followers' inboxes), and one
     accessor per kind that answers `None` where the store keeps none. A
     store holding its records itself is a `Keeper`, which says which kinds
     it holds. A store names `Unkept` for a kind it never keeps, and
     implements nothing for it. The suite runs the cases of every kind a
     store answers.
   - **What passing means.** Every store passes every case for every kind
     it answers, and the fake store passes all of them.
   - **Where it runs.** In CI the suite runs against each store's real
     backend or the platform's local emulator: SQLite in process, Postgres in
     a service container, DynamoDB Local, D1 and Deno KV in their local
     runtimes. The GitHub-backed stores run against a fake of the API that
     holds the API's refusals, and live in herald's own workflows
     (ADR-0010).

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **A random id per announcement** | A rerun cannot recompute it, so the ledger could never say "already sent". |
| **Recording an announcement as one unit** | A run that dies between the post and the thread would either repeat the post or leave the thread missing. Recording each step lets the next run finish exactly what is left. |
| **No claim, only the ledger** | Two overlapping runs would both read "not sent" and both post. The claim makes one of them wait. |
| **One store for every layer** | No single store exists on a runner with no service, in a Worker and in a container. Nine stores over one port and one suite let each layer use what it has. |
| **Workflow `concurrency` instead of compare-and-set for the GitHub-backed stores** | It serialises runs of one workflow and not runs of two, and herald may be called from several. Each GitHub-backed store uses the one atomic operation its API offers. |
| **Markers as the only never-twice mechanism** | A webhook cannot read back its posts, a poll needs a cursor, and subscriptions need somewhere to live. Markers are the store of last resort, and a check before resending. |

## Consequences

**Reruns are free.** A redelivered webhook, a re-run workflow and an
overlapping poll all find the key and plan nothing.

**Interruptions heal.** The run after a failure finishes the thread, the
chunks or the deliveries, and sends nothing twice.

**A store is chosen by where herald runs.** The conformance suite makes the
choice one of capability, not of correctness.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): the `Store`, `Sql`, `Kv` and `Markers` ports
- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): identities and cursors
- [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md): steps, markers and each platform's idempotency
- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): property tests for the plan, and the conformance suite in CI
- [ADR-0011](0011-markers-count-only-on-herald-s-own-posts-a-route-keeps-one-pin-and-a-lock-archives.md): markers count only on herald's own posts, a route keeps one pin, and a lock archives
