# ADR-0157: the status page's sign-in is Lunarlight's that keeps nothing in a store

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-signin`; amends [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md) decision 6 for the sign-in's cookies
**Date:** 2026-12-30

## Context

A viewer of the status page signs in at a GitHub or GitLab source's forge,
by its device flow or its web redirect (ADR-0099 decision 6). herald asked
the forge, drew the state and the PKCE verifier, and sealed and signed the
one cookie that held a pending sign-in or a signed-in viewer itself.

`lunarlight-signin` signs a person in at a provider. Read at Lunarlight
`288a0e1b0`:

- `Sessions` and `Provider` ask for a store whose reads are never old, which
  not every store herald keeps its records in promises.
- `IrrevocableSessions` and `ReplayableProvider` keep nothing in a store: a
  session and a pending sign-in are each sealed in the browser's own cookie.
  A session ends at its time, or once the key is replaced.
- `ReplayableProvider` answers a page that waits with a wait and a cookie,
  and not with the code the viewer enters.
- It takes a page to enter the code at on any host, over https.

## Decision

1. **Both flows and the session are Lunarlight's**, sealed under the link key
   herald keeps, so `herald status --new-key` still ends every session.
2. **Which repositories a viewer administers stays herald's**, read once with
   their own token, which is then dropped. Their session holds the forge's
   host and those repositories.
3. **A page to enter the code at is on the sign-in's own web root**, or
   herald shows none. The Done form carries the code and that page, to show
   them again, and herald checks the page each time.
4. **A form is refused unless it is posted from the page's own site**, as
   ADR-0099 says.

## Differences

| Of the sign-in | Before | Now |
|----------------|--------|-----|
| A viewer signed in as herald is upgraded | | signs in once more |
| The session's cookie | signed, so the browser could read its repositories | sealed |
| A pending sign-in | in the session's cookie | in a cookie of its own |
| The Done form | carried a token of the pending sign-in's | carries none: it answers the browser's own sealed cookie alone |
| Done pressed before the forge's interval passed | asked the forge | shows the code again |
| A device's code | held 15 minutes at most | as long as the forge says |
| `sign_in.web` with a path, at a GitHub | asked below that path | refused at each sign-in: a GitHub Enterprise Server has a host of its own |
| A session's cookie sent twice in one request | the first was read | signed out |
| Why a sign-in was refused, in the log | the forge's own error, or why it could not be reached | Lunarlight's sentence for it |

## Alternatives

- **Keep herald's sign-in.** It is a second implementation of flows that
  Lunarlight tests for every application.
- **`Sessions` in herald's store.** It would end one viewer's session at
  once, on the stores alone that promise a read is never old; the sign-in
  works on every store that keeps records.

## Consequences

- herald holds no code that seals, signs or parses a cookie of the sign-in.
- A session cannot be ended alone before its time: `signed_in_for` bounds it,
  and replacing the key ends them all, as before.
- `herald-kinds`, `herald-sources-forge` and `herald-flows` name
  `lunarlight-signin`, the forge sources `lunarlight-oauth` for each forge's
  addresses, and the flows `http` for the headers a sign-in reads, which
  holds types and does no I/O; `herald-arch` allows each to its layer.
