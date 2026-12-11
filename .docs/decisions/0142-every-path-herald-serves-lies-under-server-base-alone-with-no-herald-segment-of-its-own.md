# ADR-0142: Every path herald serves lies under `[server] base` alone, with no `herald` segment of its own

**Status:** Accepted; supersedes in part [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md), [ADR-0044](0044-an-instance-is-found-by-its-discovery-document-and-federation-holds-its-identity.md), [ADR-0046](0046-a-herald-feed-publishes-each-public-event-as-a-proved-envelope-and-the-api-signs-every-answer.md), [ADR-0054](0054-a-peer-pushes-into-a-herald-source-it-is-granted.md), [ADR-0055](0055-a-report-announces-a-view-of-open-pull-requests-once-a-window.md), [ADR-0060](0060-a-static-host-serves-the-feeds-as-a-signed-log.md), [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md), [ADR-0096](0096-a-route-holds-what-comes-in-its-quiet-hours-and-announces-it-as-one-when-they-end.md), [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md) and [ADR-0119](0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md), for the paths they name
**Date:** 2026-12-10

## Context

`[server] base` places every endpoint under one path, for an operator who
serves herald beside other things on one site; where it is absent, herald
answers at the root of its own domain. Several endpoints also carried a fixed
`herald` segment of their own beneath the base: the API and feeds at
`/herald/v1`, the store endpoint at `/herald/store`, the status page at
`/herald/status`, the rounds at `/herald/round/<kind>` and the pieces writer at
`/herald/pieces/`. On an instance on its own domain the segment says nothing
the domain does not; on a shared site the base already says it, so a shared
site's API sat at `/herald/herald/v1`. The rounds were matched on the request's
whole path, outside the base.

The owner's decision (2026-12-10): the path is configurable like the domain,
the base the one setting; the default is the instance's own domain with no
segment.

## Decision

1. **No path herald serves carries a fixed `herald` segment.** Under
   `[server] base`, which stays the one setting and the root where absent:
   - the API at `/v1`: a feed at `/v1/feeds/<name>`, a source's inbox at
     `/v1/inbox/<name>`, a static log's pages at `/v1/pages/<name>/<page>`;
   - the store endpoint at `/store`;
   - the status page at `/status`, its JSON at `/status.json`, its stylesheet
     at `/status.css`, and its sign-in at `/status/device`,
     `/status/device/done`, `/status/redirect` and `/status/signed-in`;
   - the rounds at `/round/poll`, `/round/report`, `/round/merge` and
     `/round/housekeep`, now under the base as every other path is;
   - herald's mark at `/mark.png` and the page's crab at `/crab.png`
     ([ADR-0141](0141-the-root-of-herald-s-base-answers-a-page-linking-only-what-the-host-serves-to-anyone-a-redirect-or-nothing.md)).

   The pieces writer, a component of its own, answers at `/pieces/`.
   `/healthz`, `/hooks/…`, `/hooks/app/…`, `/interactions/…`, `/matrix/…`,
   `/api/projects/…`, `/hand-over/…`, `/inbox` and `/users/…` stay where they
   were under the base.
2. **`/.well-known/…` stays where it is**, under the base as before: this
   decision moves no `.well-known` document. Where a base is set, the site
   serving the host's root forwards `/.well-known/herald`,
   `/.well-known/webfinger` and `/.well-known/nodeinfo` to herald, as
   `herald doctor` notes and `.docs/federation.md` shows.
3. **Every URL herald writes follows**: the discovery document's `api` and
   feed URLs, actor ids, WebFinger, NodeInfo, a static log's files, a
   `herald-push` destination's inbox, `herald status --link`, the store
   endpoint the CLI reaches, the redirect URL a status sign-in names, and
   each host's documentation, Helm chart and checks.
4. **The old paths answer as any path herald does not serve.** herald is
   before 1.0; no redirect is kept.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Keep the segment, and let `base` hold the rest** | A shared site's API stays at `/herald/herald/v1`, and an instance on its own domain carries a segment its domain already says. |
| **Redirect each old path for a release** | The instances serving the old paths are the owner's own, deployed again with the release; a redirect would be code kept for no one. |
| **A setting of its own for the segment** | `base` already places every endpoint; a second setting for part of them would let the two disagree. |
| **Move `/.well-known/…` to the host's root under any base** | It changes where a shared site's discovery document is found, a decision of its own. |

## Consequences

- Breaking: a peer's `[sources.<name>] url` naming `/herald/v1/feeds/…`, a
  scheduler posting to `/herald/round/…`, a status sign-in application's
  callback at `/herald/status/signed-in`, a CLI reaching `/herald/store`, and
  a static log already published under `herald/v1/` each need the new path.
  The release carrying it is 0.3.0.
- A round asked on a host with a base lies under it, as every other path
  does.

## Related

- [ADR-0141](0141-the-root-of-herald-s-base-answers-a-page-linking-only-what-the-host-serves-to-anyone-a-redirect-or-nothing.md): the page at the root of the base
