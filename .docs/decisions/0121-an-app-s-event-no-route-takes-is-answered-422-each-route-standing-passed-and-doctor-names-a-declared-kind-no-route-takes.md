# ADR-0121: An app's event no route takes is answered 422, each route standing passed, and doctor names a declared kind no route takes

**Status:** Accepted; extends [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md) decisions 4 and 5
**Date:** 2026-12-05

## Context

[ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)
decision 4 answers an app's first delivery of an event 202 and announces it
after the reply. The routes that announce it are those the app may announce
to whose filter takes it ([ADR-0038](0038-a-route-matches-each-event-by-its-origin.md),
[ADR-0050](0050-a-forge-source-announces-its-ci-runs-and-a-route-matches-by-attributes.md)),
whose place may take a private kind, and that may take an event as private
as its origin says (ADR-0029). An event of a kind the config declares that
none of them takes was still answered 202, admitted, and announced nowhere:
its sender counted it delivered, and nobody heard of it. `GET` of its
standing answers `pending` on each route, as for an event herald never had.

## Decision

1. **The answer to an event no route takes says so.**
   - Before an app's event is admitted, herald reads which of the routes the
     app may announce to take it, as an announcement reads them: the route
     may be reached by who may see the event, its filter takes it, and its
     place may take its kind.
   - Where none does, `POST /api/projects/<project>/events` is answered
     `422 Unprocessable Content`, `application/json`, in the shape `GET` of
     the event's standing answers: its `id`, its `project`, and each of the
     app's routes with `"standing": "passed"`. The event is neither admitted
     nor left to announce, so its next delivery is read afresh against the
     config then loaded. The reason is logged as a refusal's is.
   - `passed` is a standing of its own beside `pending`, `announcing`,
     `announced` and `stopped`; no ledger entry stands so, since herald keeps
     nothing of an event it does not announce, so `GET` answers `pending`
     for it as for any event herald never had.
2. **The CLI refuses it too.** `herald announce --event <file> --app <name>`,
   `--dry-run` included, stops with the same reason and sends nothing.
3. **Doctor names a declared kind no route takes.** For each kind
   `[kinds.<name>]` declares that no route takes, by its `kinds` or by every
   kind its sources announce, with a place that may take it, `herald doctor`
   notes that an app's event of it is answered 422 and announced nowhere.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **202, the standing read back by `GET`** | A sender that counts a 2xx delivered, as most do, still counts it delivered; and `GET` would need the store to keep the event herald never announces. |
| **A refusal's fixed text body** | It names no route, so the sender cannot tell an event no route takes from one it wrote wrong. |
| **Admitting it, so a repeat is answered 200** | The repeat would say herald has an event it never announced, and a route added later would never take it. |
| **Doctor naming each declared kind per app** | Every app may send every kind; a config of several apps, each sending its own kinds, would have each named for the others'. |

## Consequences

**A sender tells an event announced nowhere from one delivered** by its
status, and its body names each route that passed over it; a sender that
falls back to another channel on a non-2xx answer keeps the event.

**Matching by attributes or origin is read at delivery alone:** doctor
names a kind no route takes at all, and an event a route's `match` leaves
out is answered 422 when it comes.

## Related

- [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md): the HTTP API and `herald announce --event`
- [ADR-0018](0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md): declared kinds
- [ADR-0064](0064-a-ci-run-s-id-token-is-its-credential.md): a CI run's ID token, answered as a token is
