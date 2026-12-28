# ADR-0155: herald is a Moth application that every host answers through

**Status:** Accepted; amends [ADR-0014](0014-herald-server-answers-first-and-works-after-on-one-task-within-limits.md) decision 1, [ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md) and [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md)
**Date:** 2026-12-28

## Context

herald serves forge webhooks, chat commands, its ActivityPub actors, its API
and its pages on every host it runs on: `herald server`, AWS Lambda, Fastly
Compute, Spin and any `wasi:http` host, Cloudflare Workers, Deno, Node and
Bun. Each host turned its own request into herald's, and one hand-written
router read the path, the method and the parameters.

Moth, Lunarlight's framework, is an application apart from its hosts:
`lunarlight_moth::App` holds the routes, and `App::answer` takes an
`http::Request` and gives an `http::Response` on any of them. Read at
Lunarlight `feb8b30e0`:

- A handler's future is `Send` and borrows nothing. herald's ports promise
  futures that are `Send` ([ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md)).
- A route is a method and a path template. A path no route matches goes to one
  fallback, and a path routed for other methods is a `405`.
- The application writes the answer to each refusal, one its host makes among
  them.
- Request ids, security headers, gzip and a limit on a body are stages every
  answer passes.
- The work an application does after an answer belongs to the application: it
  has no bound on how much waits, and nothing releases what a stop leaves.
- Workers, Lambda, Spin, Fastly Compute and a native process have a host
  crate. Deno, Node, Bun and a plain `wasi:http` host have none.

## Decision

1. **herald is one Moth application.** `herald-app` builds it from a config
   and an engine, what answers a request once its route is found, and every host
   answers through it. No host reads a path, but the ones Azure Functions'
   timers post to. A composed herald is an engine. So is a channel to the one
   task of `herald server` and of the Lambda function, whose herald borrows its
   store and its connections, which a handler of Moth's cannot.
2. **The routes are data of the flows.** `herald-flows` lists each route, its
   method and its template, and answers a request by the route it came by.
   `herald-app` adds to the application those the config serves: a page, a
   store endpoint or a sign-in that is turned off has no route.
3. **A refusal is said in herald's words.** herald writes the answer to each
   refusal of Moth's, in the fixed sentence of its status, and the log says why
   ([ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md)).
4. **Every answer of the application has a request id and security headers**,
   and is packed with gzip where the client takes it. What Azure Functions'
   timers are answered, and the refusal of a path outside its prefix, are given
   before the application and have none. A header herald writes itself stands, so its
   pages keep their own policy. An answer that carries a digest is sent as it
   is, so what herald signs is what a peer reads.
5. **The work after an answer stays herald's**: the places `[server] jobs`
   gives, the `503` where none is left, the release of a delivery whose work is
   not done, and each host's limits (ADR-0014, ADR-0028).
6. **herald composes on its first request where its host builds it per
   instance.** Whether it is up, and its pictures, are answered before a store
   opens; a start that fails is answered `500` in herald's words, and the next
   request tries again.

## Differences

| What | Before | Now |
|------|--------|-----|
| A `HEAD` where a `GET` is answered | `405` | the `GET`'s answer without its body |
| The `Allow` of a `405` | the method served | `HEAD` beside `GET` |
| Every answer of the application | the headers herald writes | and `x-request-id`, `content-security-policy`, `referrer-policy`, `x-content-type-options` and `x-frame-options`, each where herald writes none |
| An answer of 1024 bytes or more, to a client that takes gzip, that holds nobody's secret and carries no digest | sent as it is | packed |
| A name in a path that is percent-encoded | compared as written, but in an app's, a feed's and an inbox's path | decoded everywhere |
| A method, a header or an address the `http` crate does not hold | routed, or the header left out | `400` |
| A path of an actor that is gone, for a method it does not take | `410` | `405` |
| A body that breaks off, on `herald server` | `413` | `400` |
| A path under `/v1` with no route, or a method a feed does not take | a signed `404` or `405` | the same with no signature |
| The log of a refused request | why | why, and the request's id |
| An answer with two cookies, on Deno, Node, Bun and a Worker | the last of them | both |

## Alternatives

- **Moth as the transport of `herald server` alone.** herald's router would
  stay for every other host, and be a second one there.
- **Each host a Moth host crate.** Four of herald's hosts have none, and one
  WebAssembly module serves the Worker, Deno, Node and Bun
  ([ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md)).
- **Moth's queue for the work after an answer.** It keeps messages in a table
  of a SQL database, which most of herald's stores are not.

## Consequences

- One router answers on every host, and a route is added in one place.
- A host is what turns its request into an `http::Request` and sends the
  answer: Moth's crate for it where there is one that fits, and a thin one of
  herald's otherwise.
- The status page's sign-in is herald's flow behind Moth's routes: Moth keeps
  a sign-in in a store that reads back its latest write, which not every store
  of herald's does.
