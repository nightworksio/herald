# ADR-0099: herald keeps what it did with each event, never what the event said, and shows it to the operator alone

**Status:** Accepted; decision 1's refused inbound requests superseded in part by [ADR-0104](0104-refused-inbound-requests-are-counted-for-each-place-and-reason-apart-from-the-day-s-entries.md), under which they are counted apart from the entries and written at most once each `[store] activity.refusals_every`; decision 6's link key and sign-in, and decisions 1, 2 and 6 for the repository an event's entry names and a repository the forge finds none of at sign-in, amended in place on 2026-12-03, and for the sign-in's cookies by [ADR-0157](0157-the-status-page-s-sign-in-is-lunarlight-s-that-keeps-nothing-in-a-store.md); decision 1 extended by [ADR-0133](0133-a-run-writes-its-activity-once-a-poll-keeps-what-each-project-last-announced-once-stops-at-its-deadline-and-tells-each-source-as-it-finishes.md); its paths superseded by [ADR-0142](0142-every-path-herald-serves-lies-under-server-base-alone-with-no-herald-segment-of-its-own.md), under which none carries a `herald` segment of its own
**Date:** 2026-11-27

## Context

What a run did with each route (sent, already announced, held, gathered,
stopped and why) is told in its output and log and kept nowhere, so an
operator cannot see days later why a post did not appear. Peer requests
are already kept per peer and UTC day, at most 1000 a day with the rest
counted, for `keep_audit` (90 days, at most 365), shown by `herald peer
log` (ADR-0054 decision 5). herald's commands withhold private
repositories' rows unless their output is said private (ADR-0069).

## Decision

1. **An activity record, on by default.** A new `Activity` store port in
   every store that keeps records keeps one record per UTC day: each entry
   holds the time, the run (`announce`, `poll`, `round`, `server`,
   `merge`), the source, the event's identity, kind, project and
   visibility, the host and the full path of the repository it is of, or
   the package's name,
   where its source says, private repositories' too, and per route its
   id, its outcome (sent, already, held or gathered with when,
   quiet with until, stopped with the reason, skipped with why, refused
   with the rule that refused it, unrouted) and the steps landed. Chat
   presses (ADR-0098) and refused inbound requests (an unverified
   signature, a replay) are entries too.
2. **Never what the event said.** No title, body, private repository's
   URL, token or request body: the entry is a closed list of fields, and a
   test pins its keys. The repository's host and path are kept as the rest
   of the day is: sealed where the store has a `key`, and forgotten with
   the day.
3. **Bounds.** At most `activity.most` (2000 where absent) entries a day,
   the rest counted; `keep_activity` "14d" where absent, at most 365 days;
   `activity = false` turns it off. The markers store keeps none and says
   so.
4. **`herald status`** reads it: `--since`, `--route`, `--source`,
   `--outcome`, `--format text|json`, `--private` (private rows withheld
   and counted without it, ADR-0069); its exit code is 1 where a route
   stopped in the window. `--summary` writes the public rows alone to
   `$GITHUB_STEP_SUMMARY`, private ones counted.
5. **A status page on the server, off until `[status] serve = true`.**
   `GET /herald/status` (HTML) and `/herald/status.json` (versioned),
   rendered by a sans-IO `herald-pages` crate: server-rendered, no script,
   `Content-Security-Policy: default-src 'none'; style-src 'self';
   img-src 'self'; frame-ancestors 'none'`, herald's own stylesheet, no
   third-party font, image, script or analytics, `Referrer-Policy:
   no-referrer`, `Cache-Control: no-store`.
6. **Who may read it.** `[status] access`:
   - `"link"`, the default: `herald status --link` prints a link signed
     under a key of its own, for the status page alone, expiring in 15
     minutes. herald makes the key once and keeps it in its store, so
     nothing is set up: whoever can read the store can make links, but can
     already read everything the page shows. A command replaces the key,
     and every link signed under the key it replaces stops working. A store
     that keeps no records holds no key, and serves no page by link;
   - `"proxy"`: an authenticating proxy's identity header, taken only from
     the proxy's address the config names;
   - `"sign-in"`: the forge's OAuth sign-in, through the one GitHub or
     GitLab source `[status] sign_in = { source = "<name>", client_id =
     "..." }` names, at that source's own forge: a GitHub Enterprise
     Server, a GHE.com tenant or a self-managed GitLab is the source's
     `api`, its web root `sign_in.web` where it is not the API's.
     `sign_in.flows` lists the ways the page offers, `["device"]` where
     absent: `"device"` shows a code to enter at the forge and a Done
     button, each a POST form refused unless the browser says it is
     posted from the page's own site (`Sec-Fetch-Site`, else `Origin`),
     under `form-action 'self'`; `"redirect"` sends the viewer to the forge's
     authorize page with a `state` bound to the browser by the pending
     sign-in and a PKCE S256 challenge, and takes them back at
     `/herald/status/signed-in` under `[server] url`, which answers a page
     that opens the status page alone; its code is exchanged with the
     client secret, a herald secret reference, `sign_in.client_secret`.
     A pending sign-in (the device code, or the state and the PKCE
     verifier) waits between two requests in a cookie of its own sealed
     under a key derived from the link key, for as long as the forge's
     code lasts, or 10 minutes for the redirect, and nothing of it is kept
     in the store. Once signed in,
     herald reads with the viewer's own token, once, whether they hold
     `admin` on each repository the record names, then drops the token; a
     repository the forge answers 404 for is one they do not administer,
     and any other read that fails signs nobody in. The repositories they
     administer are kept in a session cookie sealed under a key derived
     from the link key for `sign_in.signed_in_for` ("1h" where absent,
     from "5m" to "24h"); each is a `__Host-` cookie, `HttpOnly` and
     `Secure`, the session's `SameSite=Strict` and a pending sign-in's
     `Lax`, as the forge's redirect back is a cross-site navigation. A signed-in viewer
     is shown the presses on pull requests of repositories they
     administer, and the events of such repositories that came through a
     GitHub or GitLab source of the config at the sign-in's forge, which
     reads the repository from the forge itself; an app or a peer writes
     its event's origin itself, so its events are not shown. They see no
     row that names no repository: no entry kept before entries named
     their repository, no refused request and no count of entries not
     kept. Replacing the key ends every such cookie too.
   A JSON reader uses a token hashed in the config as an app token is
   (ADR-0015), scoped to `status:read`.
7. **This extends** ADR-0013 (refused inbound requests are recorded,
   without their bodies) and ADR-0054 decision 5's audit model.

## Alternatives

| Option | Why not |
|--------|---------|
| **Off unless turned on** | The record is for the day a post went missing, which nobody plans for. |
| **Logs only, as JSON** | An operator would need a log store of their own to look back. |
| **Keep titles and bodies** | The record would hold what private repositories said. |
| **The proxy or sign-in as default** | Each needs more set up; a signed link needs nothing. |
| **The device flow alone** | Some operators want the forge's usual sign-in page; the redirect is offered beside it, at the cost of a client secret, and the device flow stays the default as it needs none. |
| **Reading `admin` at each view** | It needs a credential reading every repository; read once with the viewer's own token, a short cookie life bounds how stale it gets. |
| **A pending sign-in kept in the store** | A cookie sealed for its few minutes needs no write and leaves nothing behind. |
| **Showing rows that name no repository** | No forge permission says who may see them; hidden fails closed. |
| **Rewriting the entries kept before entries named their repository** | A project's name does not say its repository; they stay hidden from signed-in viewers until they expire. |
| **Showing an app's or a peer's event by the repository its origin names** | The app or the peer writes that origin itself, so it could name any repository. |
| **A 404 as a failed read that signs nobody in** | One repository the viewer cannot see, as one in another organization, would keep them from every other; the forge answers 404 to a viewer who may not see a repository. |

## Consequences

- "Why did this not post?" is answered by `herald status` for 14 days.
- A store that keeps records holds one day record more per day.

## Related

- [ADR-0013](0013-a-webhook-delivery-is-admitted-once-released-when-it-fails-and-kept-for-a-week.md): admitted deliveries; extended here
- [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md): hashed tokens
- [ADR-0054](0054-a-peer-pushes-into-a-herald-source-it-is-granted.md): the audit model
- [ADR-0069](0069-herald-s-commands-withhold-private-repositories-rows-unless-their-output-is-said-private.md): private rows
- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): presses recorded
