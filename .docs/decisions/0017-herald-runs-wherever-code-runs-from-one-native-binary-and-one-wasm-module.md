# ADR-0017: herald runs wherever code runs, from one native binary and one wasm module

**Status:** Accepted; `Hosting` extended to every host, its stores derived from what it offers, by [ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md); the `Limits::asked` it names is `Limits::timers`; decision 5's `d1` and `durable-object` stores extended by [ADR-0119](0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md), under which the CLI reaches them at the Worker's store endpoint; Vercel and Netlify dropped from the hosts of decision 2 by [ADR-0132](0132-herald-serves-no-vercel-or-netlify-function-and-a-release-ships-no-archive-for-either.md); decision 1's AWS Lambda extended to read its secrets from Secrets Manager by [ADR-0135](0135-herald-lambda-reads-its-secrets-from-the-one-secrets-manager-secret-its-template-names.md); Deno Deploy's sunset named in decision 2, decision 3's Fastly settings read from the Config Store, its Spin build without SQLite or models, and a Spin secret kept in pieces in the key-value store by the pieces writer, in place on 2026-12-06; its paths superseded by [ADR-0142](0142-every-path-herald-serves-lies-under-server-base-alone-with-no-herald-segment-of-its-own.md), under which none carries a `herald` segment of its own; the `dynamodb` row of decision 5 amended in place on 2026-12-11 by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md); decision 3's Spin databases kept through Lunarlight's Spin stores, amended in place on 2026-12-15 by [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md)
**Date:** 2026-11-06

## Context

ADR-0001 names a driver per serverless platform: `herald-worker` on
workers-rs, `herald-lambda`, and thin `herald-vercel`, `herald-netlify` and
`herald-deno` entry points around a wasm build. ADR-0005 names the stores
those platforms keep records in, and ADR-0009 the artefacts that carry them.

What sets herald apart is how many ways it runs (ADR-0002). Five platforms
leave out hosts that run the same kinds of code: Azure Functions, any
JavaScript runtime such as Node or Bun, the WebAssembly component hosts of
`wasi:http`, and Fastly Compute. A driver per platform would also write the
same composition, of config, stores, ports and serving, once each.

A serverless request is answered before its work is done (ADR-0014), and
each platform finishes that work differently: a Worker, Vercel and Netlify
let a request's work outlive its answer, a Lambda freezes once it answers,
and Azure's timers call the function to poll.

## Decision

1. **One native binary runs every native host.** The CLI is the driver for
   GitHub Actions and any CI, for `herald server` on a host or in the
   image, for Azure Functions, and for AWS Lambda:
   - **Azure Functions** runs `herald server` as its custom handler.
     `herald server` listens on `FUNCTIONS_CUSTOMHANDLER_PORT`, and Azure's
     timer functions `poll` and `housekeep` ask for a round by posting to
     `/poll` and `/housekeep`. Outside HTTP is served under the app's route
     prefix, `api` by default, so no request from outside reaches those
     paths; with an empty prefix herald runs no round there. A host's own
     timers ask for rounds through `Limits::asked`, and each kind of round
     runs one at a time.
   - **AWS Lambda** runs `herald lambda` as its custom runtime. It answers
     each request to the function's URL at once, and hands the work a
     request leaves to the function again as an event invocation. That
     invocation answers the request again, its delivery admitted again
     (`Admission::Again`), and does the work. Where the function cannot
     hand it on, it does the work before answering. A scheduled event
     polls, keeps house and forgets the keys read longest ago.

2. **One wasm module runs every JavaScript host.** `herald-wasm` is built
   with wasm-bindgen behind a host interface: `fetch`, Web Crypto,
   secrets, `Sql`, `Kv`, `waitUntil` and WebSockets. A thin JavaScript shim
   in `deploy/` adapts each host to it:
   - **Cloudflare Workers**, with D1, and a Durable Object that holds the
     Discord gateway and Slack's Socket Mode sessions and can keep the
     records in its own storage;
   - **Vercel and Netlify**, and **Deno** with Deno KV. Deno Deploy runs
     the Deno shim too, and the Action deploys it there, until the
     sunset in April 2027 that Deno's documentation names;
   - **Node and Bun**, with SQLite or Postgres through the host's own
     client.

   It signs and verifies with the host's Web Crypto. The native binary
   keeps ring. `herald_compose::Hosting` names each JavaScript host and the
   store kinds it keeps records in, and the shim names its host to the
   module. Where a host resolves names itself, it connects on others'
   behalf only where every address a name resolves to is public. Where it
   resolves them out of herald's sight, as `wasi:http`, Spin and Fastly do, it
   connects on others' behalf only once `HERALD_EGRESS_GUARDED` says its own
   egress refuses private addresses.

3. **`wasm32-wasip2` and Fastly Compute get a driver each.** `herald-wasi` is
   a `wasi:http` component, serving `wasmtime serve`, wasmCloud and any other
   `wasi:http` host with the stores that need only `Http`. Built with its `spin`
   feature it also keeps records in the SQLite and Postgres Spin offers, through
   Lunarlight's Spin stores, reads Spin's variables and key-value store
   through `herald-spin`, which holds their generated bindings apart from
   the code that forbids `unsafe`, and asks Spin's models through
   Lunarlight's `lunarlight-llm-spin`. Built with its `spin-postgres` feature in place of
   `spin`, it reads Spin's variables and keeps records in Postgres alone, and
   imports neither Spin's SQLite nor its models interface, for a Spin host
   that offers neither, as Akamai Functions. `herald-fastly` serves Fastly
   Compute on Fastly's own ABI, with its KV Store. Both sign with
   `herald-crypto`, on `ring`. Neither has a timer, so each runs a round when
   an HTTP request holding `HERALD_ROUND_SECRET` asks; with the secret unset no request does. Every other host answers
   that request too, at `POST /herald/round/<kind>`.

   **On Spin, a variable or a secret is first a Spin application variable.**
   The `spin` build reads each through Spin's `variables` interface
   (`fermyon:spin/variables@2.0.0`), named in lower case, as Spin names its
   variables: `HERALD_DISCORD_TOKEN` is `herald_discord_token`. Where the
   component is given no variable by that name, or an empty one, it reads
   its environment, as every `wasi:http` host does: the component's
   `environment` in `spin.toml`, or `spin up --env`. A secret whose
   variable Spin's provider cannot read is a secret that could not be read,
   never one taken from the environment; a setting whose variable cannot be
   read is read from the environment. A secret is declared with
   `secret = true` in `spin.toml`'s `[variables]`, given to the component in
   `[component.herald.variables]`, and set by `spin up --variable`,
   `SPIN_VARIABLE_<NAME>`, a Vault or Azure Key Vault provider, or the
   platform's own command, so it never sits in the manifest a platform is
   sent. A secret too long for a variable, as a GitHub App's PEM key on
   Akamai Functions, whose variables hold at most 1024 bytes, is kept in
   pieces in Spin's key-value store `default`: where the component is given
   no variable by its name, or an empty one, the Spin build reads
   `<spin name>.1`, `<spin name>.2` and on, joined in order up to the first
   missing key, before its environment. A secret is kept in at most 16
   pieces, and one in more, or whose pieces do not join into UTF-8 text, is
   a secret that could not be read. A component not given the store reads
   no pieces.

   **The pieces writer writes them, and herald writes none.** It is a Spin
   component of its own, `herald-pieces-writer`, shipped in each release
   beside the other components. A key-value store belongs to one
   application, so the writer is deployed in herald's, at
   `/herald/pieces/<NAME>`, only while the pieces are set up, then deployed
   away. It authenticates its one kind of request by a secret of its own,
   the Spin variable `herald_pieces_secret`, a fresh random value of at
   least 32 characters given at the deploy that adds it: a request must
   carry it as `Authorization: Bearer`, compared in constant time, and with
   the variable unset or shorter the writer answers nothing. `PUT` keeps the
   body, UTF-8 text no longer than 16 pieces of 1024 bytes hold, as `NAME`'s
   pieces: it sets each in order, then deletes every later key up to
   `<spin name>.17`, so nothing of a longer value written before is joined
   and the key herald reads to refuse a 17th piece is never left. `DELETE`
   removes every piece up to the 17th.

   **On Fastly Compute, a setting is an item of the Config Store.** A
   Compute service has no environment of its own, so each setting herald
   reads from the environment on another host, such as `GITHUB_REPOSITORY`,
   `HERALD_LOG_LEVEL` or `HERALD_EGRESS_GUARDED`, is the item of that name in
   the Config Store `herald`, read when herald asks for it; an empty item is
   unset. Its secrets are items of the Secret Store `herald`.
4. **Every driver shares one composition.** `herald-compose`, a layer of
   its own between flows and native, holds the `Host` trait a platform
   implements: its `Http`, secrets, clock, signer and verifier, its
   variables, the databases and key-value stores it offers, and a timer
   where it can pause, which a merge queue's steps wait with between reads
   of a head they updated (ADR-0087): the native binary's, the JavaScript
   hosts' and the component's; Fastly Compute offers none. Over a
   host it reaches the store the config names, of the kinds the driver
   serves, and `Composed` answers each request, does the work a request
   leaves, polls and keeps house. Where a platform offers no database or
   key-value store, it names `Unoffered`. The native binary reaches its
   stores through it too, and keeps the Actions cache, which only a
   workflow run reaches, to itself. It caps the requests sent to
   ActivityPub servers with `lunarlight-pace`'s `AtOnce`, which runs on no
   runtime.

   **Sessions are a flow.** `herald_flows::Sessions` holds the gateway,
   Socket Mode and a Matrix sync over `Sockets`, `Http` and a `Timer` port,
   handing each command's work to a `Taker`: `herald server`'s queue, or
   the Durable Object. Flows may name `futures-util`, which runs on no
   runtime of its own.

5. **Five stores join ADR-0005's.**

   | Store | Where | Compare-and-set |
   |-------|-------|-----------------|
   | `d1` | Cloudflare D1, through the Worker's binding | conditional statements in one batch over `Sql` |
   | `durable-object` | the storage of herald's Durable Object | a transaction of the object's storage over `Sql` |
   | `dynamodb` | an AWS DynamoDB table, for the Lambda, the CLI and the server | conditional writes over `Http`, signed with Signature Version 4, each naming the versionstamp it replaces, through Lunarlight's DynamoDB store over `Kv` |
   | `deno-kv` | Deno KV | an atomic check of versionstamps over `Kv` |
   | `fastly-kv` | a Fastly KV Store | a generation match over `Kv` |

   `Kv` deletes a key only against its versionstamp. Every DynamoDB
   credential is hidden by name, whether the config names it or leaves the
   one AWS sets.

## Options considered

| Option | Why it lost |
|--------|-------------|
| **A `herald-lambda` crate, as ADR-0001 had** | It would compose the stores, secrets and connections the CLI already composes, and ship a second native binary to sign. |
| **workers-rs for the Worker, and a wasm module for the rest** | Two Rust drivers would cover the same ground: one for the Worker's bindings, one for every other JavaScript host. |
| **Pure-Rust crypto in the wasm module** | The `rsa` crate carries the Marvin timing advisory for signing (RUSTSEC-2023-0071). Web Crypto is constant-time, audited, and in every host. |
| **Doing a Lambda's work before answering** | Discord waits three seconds for a command's answer, and GitHub ten for a webhook's. |
| **Serializing a job between Lambda invocations** | Every type a job holds would need a wire form, its secrets included. The request is already one. |

## Consequences

**herald runs in more places than any one platform list names.** One
binary and one module cover the native hosts and the JavaScript ones, and a
host that is neither runs the WASI component.

**`herald doctor --layer lambda` names what a Lambda cannot serve**: a
session, and SQLite on a file system that does not outlive the function.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): the drivers, superseded in part here
- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): the layers each driver serves
- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the stores, extended here
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the artefacts that carry each driver
- [ADR-0014](0014-herald-server-answers-first-and-works-after-on-one-task-within-limits.md): answering first and working after
- [ADR-0016](0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md): the sessions the Durable Object holds
- [ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md): every host described once, and every driver composed through `Composed`
- [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md): the timer a merge queue's steps pause with
- [ADR-0132](0132-herald-serves-no-vercel-or-netlify-function-and-a-release-ships-no-archive-for-either.md): no Vercel or Netlify function
- [ADR-0135](0135-herald-lambda-reads-its-secrets-from-the-one-secrets-manager-secret-its-template-names.md): the Lambda's secrets, read from the one Secrets Manager secret its template names
