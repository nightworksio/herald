# ADR-0119: The CLI reaches a store a Worker keeps through the Worker's store endpoint, with a store token

**Status:** Accepted; extends [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md) decision 5's `d1` and `durable-object` stores and [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md)'s doctor; its paths superseded by [ADR-0142](0142-every-path-herald-serves-lies-under-server-base-alone-with-no-herald-segment-of-its-own.md), under which none carries a `herald` segment of its own
**Date:** 2026-12-06

## Context

A Worker keeps its records in a D1 database or in the storage of
herald's Durable Object, each reached through a binding only the Worker
holds. The CLI, on the actions layer, reached neither, so `herald queue`,
`herald status`, `herald rerun --apply` and `herald peer log` read none
of a Worker's records.

Cloudflare's D1 REST API (`/accounts/{account_id}/d1/database/{database_id}/query`
and `/raw`, read 2026-12-05, pages dated 2026-11-30) takes several
statements in one `sql` and says only that they are "executed as a
batch"; no page says the batch is one transaction, and its schema types
`params` as strings. The Worker binding's `batch()` runs its statements
in order in one SQLite transaction, none of their changes taking effect
if one fails
([D1 Database API](https://developers.cloudflare.com/d1/worker-api/d1-database/)).
herald's SQL records remove a record with two statements and lay their
tables out with four, each set one transaction, so the REST API cannot be
shown to keep their compare-and-set.

## Decision

1. **A Worker serves the database of its store at `/herald/store`**,
   under `[server] base`, where the store is `d1` or `durable-object` and
   its `[store] tokens` holds a token; with none, that path is no page.
   - A request is `POST`, `Authorization: Bearer <token>`, and a JSON body
     holding one transaction: each statement's SQL, its parameters (an
     integer, text or `null`) and whether it answers rows or a count.
   - Each statement must be one herald keeps its records with; a request
     holding any other runs nothing and is answered 422. A body that is no
     transaction is answered 400, a request without a token `[store]
     tokens` holds 401, and a transaction the database refuses 503.
   - The transaction runs in the Worker's own database as the Worker's own
     store runs it: `batch()` on D1, `transactionSync` in the Durable
     Object. The answer holds each statement's rows and the rows it
     changed, uncached.
2. **The store token is a token of its own.** `[store] tokens` holds the
   SHA-256 of each, written `sha256:` and 64 lowercase hex digits, as
   `herald token store` prints it, as `[apps]` and `[status]` tokens are
   kept ([ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)).
   Whoever holds one reads and writes every record the store keeps,
   sealed ones as sealed, as a run of herald does, and so reaches what
   those four commands reach. A config listing one token under `[store]
   tokens` and under `[status] tokens` or an app's `tokens` is refused: a
   `[status]` token reads the status page's JSON and opens nothing at the
   store endpoint. `.docs/security.md` states each token's scope.
3. **The actions layer keeps records in `d1` and `durable-object`**,
   reaching the database at `[server] url` followed by `/herald/store`,
   each transaction one request, with the store token in the secret
   `[store] token` names, `HERALD_STORE_TOKEN` where it names none. herald's
   records run the same statements, sealed the same way, on either side,
   so the compare-and-set is the database's own; the store and keyring
   conformance suites pass over a SQLite database reached this way. A run
   on the actions layer whose config sets no `[server] url` does not open
   the store, saying so.
4. **Doctor says whether the endpoint is on and how the CLI reaches it.**
   On the Worker's layer it says the Worker serves the store at
   `/herald/store` and what a store token opens, or that `[store] tokens`
   holds none and the endpoint is off. On the actions layer it names the
   endpoint and the secret, or that `[server] url` is not set, or that
   `[store] tokens` holds none, each with the commands that then read none
   of the records. On a layer whose store the CLI reaches no way, as
   `deno-kv` and `fastly-kv` are, it names the store and those commands.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **D1's REST API from the CLI** | Its batch is not documented as one transaction, so a record's removal could be half done; it reaches no Durable Object; and it needs a Cloudflare API token with D1 write in the CLI. |
| **Every store operation one SQL statement, over D1's REST API** | It changes every SQL store's statements for one host's API, a layout stays four statements, and it still reaches no Durable Object. |
| **An endpoint per record operation (read, list, write, remove)** | The Worker would run herald's records itself while the CLI ran its own over the answers; one transaction carried whole keeps one code path on both sides. |
| **The `[status]` token** | A reader of the status page's JSON would read, write and remove every record herald keeps. |
| **Any statement the database takes** | A token holder could drop the tables or write a row herald never writes; herald's own statements alone keep the records as herald keeps them. |

## Consequences

**A Worker's records are the CLI's too**, without Cloudflare credentials:
the commands that read the store work against a Worker as against any
other store. A store token is as strong as the store it opens: it is
rotated, and kept, as a store credential is. A transaction's request is
bounded by the Worker's `[server] body`.

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): the layers and doctor
- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the stores and their compare-and-set
- [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md): hashed tokens
- [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md): the `d1` and `durable-object` stores
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the status page and its token
- [ADR-0116](0116-doctor-reads-the-worker-s-own-wrangler-toml-for-its-cron-triggers-and-the-bindings-the-config-reaches-through.md): doctor reading the Worker's bindings
