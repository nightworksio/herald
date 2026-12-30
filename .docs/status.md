# What herald did: the activity record and `herald status`

Every store that keeps records keeps one record a UTC day of what herald
did ([ADR-0099](decisions/0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)):
each event a run announced and what each route did with it and each press
of a button that acts ([pulls](pulls.md#buttons-that-act)) as entries, and,
apart from them, how many requests to a source's or a GitHub App's webhook,
an app, a destination's interactions or herald's inbox were refused because
their signature did not hold or they replayed one already taken
([ADR-0104](decisions/0104-refused-inbound-requests-are-counted-for-each-place-and-reason-apart-from-the-day-s-entries.md)). A peer's
requests are kept in its own audit, which `herald peer log` reads
([federation](federation.md)).

## What an entry holds

An entry is a closed list of fields, and herald refuses to read one that
holds any other:

| Entry | Fields |
|-------|--------|
| every entry | `at`, the time; `run`: `announce`, `poll`, `round` (a scheduled round a server or host runs), `server` or `merge` (`herald merge-queue`) |
| an event | `source`, `identity`, `kind`, `project`, `visibility` where the source says, `origin` (`host`, `repository`: the forge's or registry's host and the repository's full path or the package's name) where the source says, and for each route its `route`, `outcome` and `steps`, how many steps that run landed |
| a press | `destination`, `workspace`, `chat` (the presser's id), `verb`, `login` (the presser's login the operator names), `pull` (`host`, `repository`, `number`, `head`) and `answer` |

The day's `refused` list holds, for each place and reason, `to`, the
config's name for where the requests were sent, `why` (`unverified` or
`replay`), `count` and `last`, the time of the last counted. A refused
request takes no entry's place, and nothing it carried is kept: no body,
header, token or address. A run counts the requests it refuses and writes
those of one place and reason at most once each `[store]
activity.refusals_every` ("1m" where absent, from "1m" to "1h"), with the
next one refused after that; a run that ends first leaves the count of
its last period unwritten.

A route's outcome is `sent`, `already`, `unedited`, `skipped` with `why`,
`gathered` with `due`, `held` with `until` (another run holds it), `sealed`
with `stopped`, or `stopped` with `reason`, the kind of stop alone:
`retry-after`, `refused`, `unreachable`, `unread`, `store`, `template`,
`marker`, `offer`, `proof`, `source`, `rate-limited` or `limit`. An event
no route took holds no route. A press's answer is `given`, `unknown`,
`destination`, `workspace`, `post`, `expired`, `unpeopled` or
`unavailable`.

No entry holds an event's title, body or links, what a destination
answered, a token or a request's body. A skipped route's `why` is cut to
256 bytes. An event's `origin` and a press's `pull` name private
repositories too; they are kept as the rest of the day is, sealed where
the store has a `key` and forgotten with the day. An entry kept before
entries named their repository has no `origin`, and still reads.

## Its bounds

- `[store] activity = { most = N }` keeps at most N entries a day (2000
  where absent, from 1 to 10000), and the rest are counted. A day also
  keeps no more than one record of the store holds: an entry of an event
  one route took takes about 390 bytes in a sealed record, so a
  `repo-variables` record holds about 120, `deno-kv` about 170,
  `dynamodb` about 1000, a branch about 2550 and `d1` or a Durable Object
  about 5100; `herald doctor` says where a store's records hold fewer than
  `most`.
- `[store] keep_activity` keeps each day for this long, "14d" where
  absent and at most "365d"; housekeeping forgets older days.
- `[store] activity = false` keeps none. The `markers` store keeps none.

A run holds its entries until it ends, then writes the record of each UTC
day they fall on once; a poll stopped at its deadline writes them before
it stops ([ADR-0133](decisions/0133-a-run-writes-its-activity-once-a-poll-keeps-what-each-project-last-announced-once-stops-at-its-deadline-and-tells-each-source-as-it-finishes.md)).
An entry that cannot be written, as the store refused it or the day kept
changing past `[store] attempts`, does not stop the run: what the run sent
stands, and its output and log say once that the entry was not kept.

## `herald status`

`herald status` prints each entry newest first, one line for each route of
an event:

```text
2027-01-15T08:00:00Z poll gate release github.com/1/v1.2.0 of widget: chat sent (1 landed)
2027-01-15T08:00:00Z poll gate release github.com/1/v1.2.0 of widget: mail stopped: unreachable
2027-01-15T09:00:00Z server review pressed on team by U0123456789 of github.com/acme/widget#7: given
```

- `--since` takes a day (`2027-01-15`), a time in RFC 3339 or a length of
  time ago (`7d`).
- `--route`, `--source` and `--outcome` narrow what is printed: a route
  or a source shows events alone, and `--outcome` takes any outcome above,
  `unrouted` for an event no route took, a press's answer, or `unverified`
  or `replay`.
- `--format json` prints `{"entries": [...], "withheld": N, "uncounted": N, "refused": [...], "sources": {...}, "failing_polls": N}`.
- The refused requests are printed after the entries, one line for each
  place and reason, summed over the days in the window; `--route` and
  `--source` leave them out.
- An event of a private or internal repository, one whose visibility is
  not known, and every press are withheld and counted unless `--private`
  or `[cli] private` says the output is private
  ([ADR-0069](decisions/0069-herald-s-commands-withhold-private-repositories-rows-unless-their-output-is-said-private.md)).
- `--summary` also appends the public entries to `$GITHUB_STEP_SUMMARY`
  as a table, each shown literally, the rest counted, within the 1 MiB a
  step's summary holds: the last rows that do not fit are left out and
  counted.
- Each source whose last polls failed is printed last, with how many in a
  row failed, since when, and whether that fails its runs, as `[run]
  failing_polls` says
  ([ADR-0125](decisions/0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md));
  `--source` narrows them too, and `sources` in the JSON holds each one's
  `failed` and `since`:

  ```text
  sources.gate: 2 of its polls in a row failed, the first at 2027-01-15T08:00:00Z; its runs fail once 3 do.
  ```

  Where its forge refused the last with a 4xx but 408 and 429, as it
  refuses each later poll until the config or its token changes, the line
  names the status and that its runs fail at once, and `sources` in the
  JSON holds it as `refused`:

  ```text
  sources.gate: 1 of its polls in a row failed, the first at 2027-01-15T08:00:00Z; its forge refused the last with 404, as it refuses each later poll until the config or its token changes, so its runs fail at once.
  ```

- Each source whose last poll stopped at the most pages one poll reads
  before it reached what the poll before had read is printed there too,
  and `sources` in the JSON holds when, as its `cut`
  ([ADR-0128](decisions/0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md)).
  Such a poll does not fail a run; `herald doctor` names the source as
  well:

  ```text
  sources.gate: its last poll, at 2027-01-15T08:00:00Z, stopped at the most pages one poll reads before it reached what the poll before had read; raise sources.gate.pages, or poll it more often.
  ```

- It exits 1 where a route stopped in what it printed or withheld, or a
  source's polls failed as many times in a row as `failing_polls`, or its
  last was refused for good.
- `--link` prints a link to the status page in place of the entries, and
  `--new-key` replaces the key links are signed under first; either takes
  no other flag (see below).
- It reads no secret beside its store's, with or without `--link`,
  `--new-key` or `--format json`: a destination's credential or a source's
  token that is not set where it runs does not stop it
  ([ADR-0006](decisions/0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md)
  decision 7). Where the store is herald's own posts, it reads each
  destination's credential and the marker key as its store's.

## The status page

Every host answering herald's requests serves the record as a page where
`[status] serve = true`, off where absent
([ADR-0099](decisions/0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)):

- `GET /status` is the page, server-rendered HTML with no script;
  `GET /status.json` its JSON, `{"version": 1, "at": ..., "entries": [...], "unshown": N, "uncounted": N, "refused": [...]}`;
  `GET /status.css` its stylesheet. Each lies under `[server] base`,
  takes `GET` alone, and answers as no page where `serve` is off.
- It shows the newest `[status] most` entries (200 where absent), private
  ones among them, one row for each route of an event. A press is shown by
  its verb, destination, pull request and answer; the presser's chat id,
  workspace and logins are on neither the page nor the JSON.
- Every reply carries `Content-Security-Policy: default-src 'none';
  style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri
  'none'; form-action 'none'`, `Referrer-Policy: no-referrer`,
  `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`,
  `X-Frame-Options: DENY` and `Cross-Origin-Resource-Policy: same-origin`.
  The page names no third-party font, image, script or analytics.
- The page is read by link where `access` is `"link"` or absent:
  `herald status --link` prints `[server] url`, the page's path and a
  query naming when the link ends, 15 minutes on, and its HMAC-SHA256
  signature under the status page's link key. herald makes that key the
  first time it is asked for and keeps it in its store, so nothing is set
  up: whoever can read the store can sign a link, but can already read
  everything the page shows. `herald status --new-key` replaces the key,
  and every link signed under the key it replaces no longer opens the
  page. A request whose link has ended, ends more than 15 minutes on, or
  is not signed under the key the store keeps is refused with 403 before
  the record is read. A store that keeps no records holds no key, and
  serves no page by link; `herald doctor` names that gap under
  `status.access` on the markers store.
- The page is read with `access = "proxy"`: an authenticating proxy, such
  as oauth2-proxy, names the signed-in viewer in `[status.proxy] header`,
  and herald reads that header only from a request whose peer address is
  one of `[status.proxy] from`. A request from elsewhere, or naming no
  viewer, is refused with 403 before the record is read. `herald server`
  names each request's peer address; a host that names none refuses the
  page and serves the JSON alone, and `herald doctor` names that gap
  under `status.access` on every layer `herald server` does not run on.
- The page is read with `access = "sign-in"`: the viewer signs in at the
  forge of the one GitHub or GitLab source `[status.sign_in] source`
  names, through the GitHub App, OAuth application or GitLab application
  whose `client_id` it gives; a GitHub Enterprise Server, a GHE.com
  tenant or a self-managed GitLab is the source's `api`, and `web` names
  the forge's web root where it is not the API's. A private GitHub
  repository needs a GitHub App: its user token reads what the App may
  read. A request with no signed-in viewer is answered with a page
  offering the ways to sign in `flows` lists, `["device"]` where absent:
  - `"device"`: the forge's device flow, needing no client secret. The
    page shows a code to enter at the forge and a Done button. Each is a
    POST form, refused with 403 unless the browser says it is posted from
    the page's own site (`Sec-Fetch-Site: same-origin`, else an `Origin`
    naming the host asked). Done pressed before the interval the forge
    names has passed shows the code again without asking the forge.
  - `"redirect"`: the forge's own sign-in page, asked with a `state` the
    pending sign-in holds and a PKCE S256 challenge. The forge sends the
    viewer back to `/status/signed-in` under `[server] url`, the
    callback URL the application names; herald checks the state, exchanges
    the code with the verifier and the client secret `client_secret` names,
    and answers a page that opens the status page alone. It needs `[server]
    url` and `client_secret`.

  A pending sign-in, the device code or the state and verifier, waits in a
  cookie of its own sealed under a key derived from the link key, for as
  long as the forge's code lasts, or 10 minutes for the redirect;
  nothing of it is kept in the store. Once signed in, herald
  reads with the viewer's own token, once, whether they hold `admin` on
  each repository on the source's forge that the record's presses, and
  the events of its GitHub and GitLab sources there, name, then drops the
  token. A repository the forge answers 404 for is one they do not
  administer; any other read that fails, a 403 among them, signs nobody
  in. The repositories they administer are kept in a session cookie
  sealed under a key derived from the link key, which the browser cannot
  read, for `signed_in_for` ("1h" where absent, from "5m" to "24h");
  `herald status --new-key` ends it too. herald makes the link key the
  first time a viewer signs in where the store keeps none. The session's
  cookie is `__Host-herald-status`, `SameSite=Strict`; a pending
  sign-in's is `__Host-herald-status-sign-in` or
  `__Host-herald-status-device`, `SameSite=Lax`, as the forge's redirect
  back is a cross-site navigation. Each is `HttpOnly`, `Secure` and
  `Path=/`. A signed-in viewer
  is shown the presses on pull requests of repositories they administer,
  and the events of such repositories that came through a GitHub or
  GitLab source of the config at the sign-in's forge; an app's or a
  peer's event names the origin it wrote itself, so it is not shown.
  They see no row that names no repository: no entry with no `origin`,
  no refused request and no count of entries not kept. Every reply at
  the page's paths carries `form-action 'self'` in place of `'none'`.
  The host's secrets are read for the sign-in as for a press; a store
  that keeps no records holds no key, and `herald doctor` names that gap
  under `status.access`.
- The JSON is read with a token scoped to `status:read`: `herald token
  status` prints one with the line `[status] tokens` keeps, its SHA-256
  alone, and the reader sends it as `Authorization: Bearer <token>`. A
  request with no such token is refused with 401 before the record is read.
- A `[status]` token opens nothing else: a Worker's store endpoint takes
  only the tokens `[store] tokens` holds
  ([ADR-0119](decisions/0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md)).

```toml
[status]
serve = true
access = "proxy"
tokens = ["sha256:..."]

[status.proxy]
header = "X-Forwarded-User"
from = ["10.0.0.2"]
```

```toml
[status]
serve = true
access = "sign-in"

[status.sign_in]
source = "gate"
client_id = "Iv23li..."
client_secret = { secret = "HERALD_STATUS_CLIENT_SECRET" }
flows = ["device", "redirect"]
signed_in_for = "1h"
```
