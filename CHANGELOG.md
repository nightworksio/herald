# Changelog

Every release of nightworksio/herald. The layout is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions are
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.1] - 2026-12-12

### Fixed

- **federation:** WebFinger's answer for `acct:herald@<domain>` also links the actor named
  `herald`, where one is served and not gone, as `application/activity+json`, beside the
  discovery document, so Mastodon finds that actor (#309)
- **doctor:** A note never shows a placeholder's stand-in as the config's value; it names the
  key, still to fill (#309)

## [0.3.0] - 2026-12-11

herald answers the root of its base with a page of its own, serves every path
under `[server] base` alone, and speaks post-quantum TLS.

### Breaking

- **Paths.** Every path herald serves lies under `[server] base` (the root
  where absent), with no `herald` segment of its own (#289). The old paths
  answer 404, with no redirect:

  | Before | Now |
  | --- | --- |
  | `/herald/v1/…` (API, feeds, inboxes, static log pages) | `/v1/…` |
  | `/herald/store` | `/store` |
  | `/herald/status…` (page, sign-in, redirect) | `/status…` |
  | `/herald/round/<kind>` | `/round/<kind>` |
  | `/herald/pieces/` | `/pieces/` |

  `/healthz`, `/hooks/…`, `/interactions/…`, `/matrix/…`, `/api/projects/…`,
  `/hand-over/…`, `/inbox`, `/users/…` and `/.well-known/…` are unchanged.
  Every URL herald writes follows the new paths: discovery, feeds, actor ids,
  static log files, `herald status --link` and the status sign-in callback.

### Added

- **Root page.** `GET /` under the base answers herald's own page: the
  instance's feeds, its actors and their newest public announcements, with
  their notes (#289). `[server] root` sets it: `"page"` (10 entries, the
  default), `{ entries = N }` (0 to 80), `"none"` (404) or
  `{ redirect = "https://…" }` (303). The page carries no script and its
  style inline under a hash-pinned CSP. `herald doctor` says what `/`
  answers.
- **Release archive.** `<base>/releases/<name>` pages back through a feed's
  public announcements, and `/releases` shows the first feed (#289).
- **Mark.** `/mark.png` is the page's icon and every ActivityPub actor's
  avatar (#289).
- **`.well-known` under a base.** With a base set, discovery, WebFinger and
  NodeInfo stay under it; `herald doctor` notes that the site serving the
  host's root must forward them, and `.docs/federation.md` has nginx and
  Caddy examples (#289).
- **TLS.** Every native TLS client (HTTP, WebSockets, SMTP, PostgreSQL)
  takes AWS-LC's cryptography and offers the post-quantum hybrid
  X25519MLKEM768 first, then secp384r1, X25519 and secp256r1 (#305).

## [0.2.3] - 2026-12-10

0.2.2 was tagged but not published; this release holds its changes.

### Fixed

- **store:** A git-branch run reads each record it wrote at the commit its write made (#285)
- **worker:** Each store transaction reaches the Durable Object through a stub made in its own request, so a request after an isolate's first is answered (#286)
- **store:** The repo-variables store's App token is minted with actions_variables: write (#287)
- **doctor:** A GitHub source taking alerts is told to narrow alerts.tools only where it gives none (#290)
- **cli:** Each command reads the secrets its own work needs, so status --link runs with the store's alone (#292)
- **output:** Each secret is masked on Actions as its exact value, a tab or a format character included (#302)

## [0.2.1] - 2026-12-09

### Fixed

- **action:** Each use of the Action in a job downloads into a directory of its own (#278)

## [0.2.0] - 2026-12-08

herald hears more, waits out what may pass, and runs its merge queue and
its checks from more places.

### Added

- **Deployments.** A GitHub or GitLab source whose signals take
  `deployment` announces deployments as events of the shipped kind
  `deployment`, by webhook, Deployment Hook or `herald announce --from
  github`; `deployments` narrows them by environment and state, and
  `announce = "each"` edits one post through each state.
- **Registries.** `kind = "pypi"` reads a PyPI project. `unpublished =
  "wait"` lets a registry or `oci` source wait for its first version or
  tag, and `missing = "wait"` reads a forge repository answered 404 as
  nothing yet. A route's `versions` and `runs.workflows` take `regex` and
  `not`; public and private ghcr.io images are read through the registry
  with `packages_through = "registry"`; Docker Hub namespaces are read past
  100 repositories.
- **Polls.** A read answered with a server's failure, a timeout or no
  connection is sent again within the run (`[http] retries`, `retry_wait`,
  `retry_after`). A failed poll is a warning until `[run] failing_polls`
  polls in a row failed, and `herald status` names each failing source.
  `[run] deadline` bounds how long a poll takes work; a stop at it is a
  warning and the cursor stays. A reopened issue is heard, a signal taken
  later is first polled as a new source is, and `herald poll` prints each
  source's lines as that source finishes.
- **Config.** A route that names no template renders each event with
  `herald:<kind>`. `off = true` keeps a route, a board or a merge queue
  off. A value written `"<…>"` is a placeholder: `herald doctor` lists
  each and `herald doctor --strict` exits 1 while one is left. A value
  that is no secret may be `{ env = "NAME" }`. An entry of `quiet.urgent`
  may be a match table, a view selects by `author_association`,
  `[layers.<host>.store]` gives a host a store of its own, and a
  `[presets.<name>]` table takes any key a table the preset writes takes.
- **Apps.** `herald preview --event <file> --app <name>` checks and
  renders an app's event, and `mentions = { people = "<attribute>" }`
  mentions the person an event names.
- **Merge queues.** `applied_by = "rounds"` and `applied_by = "server"`
  let any host that pauses between reads take a queue's steps. A queue's
  `enter` is a list, and `{ rule = { ... } }` enters a pull request by the
  facts herald reads of it; the rule is judged again before each step.
- **The Action.** `command: merge-queue` and `command: doctor` join
  announce, poll and housekeep, and `args` runs any herald command.
  `release` takes a release line such as `v0.1` or `latest`, and a
  commit pin of the Action runs that commit's release. The Action deploys
  a Worker or a Deno Deploy app from the release's attested archive, puts
  herald on the `PATH`, and refuses a step that writes in a pull
  request's job.
- **`herald init`.** init reads the repository's workflows for the step
  that makes a release and picks its trigger from it: `release`,
  `dispatch`, `job` or `schedule`. init and `herald doctor --online` read
  whether the repository's Actions settings allow herald's Action.
- **`herald doctor`.** `--online` resolves the Discord permissions each
  route's steps need from the bot's roles and the channel's overwrites,
  opens each session a destination holds, and names the workflows and
  Apps that may write a signed-updates queue's branch. `--permissions
  --for actions` prints a config's `permissions:` block. On the worker
  layer doctor reads the Worker's `wrangler.toml`. A test message's line
  names the post's link.
- **Stores.** Each kind of store declares what it may do at its platform.
  The git-branch store makes its branch where it is missing, a
  repo-variables store writes with a Variables-only token minted as a
  GitHub App, and a Worker whose store is `d1` or `durable-object` serves
  `/herald/store` to a store token, where the CLI reaches its records.
- **Where it runs.** `spin-postgres` is a host of its own, shipped as
  `herald-component-spin-postgres.wasm`; on Spin a secret too long for a
  variable is joined from pieces in the key-value store. A Spin build
  reads Spin's application variables before its environment, Fastly
  Compute reads every setting from the Config Store `herald`, and `herald
  lambda` reads one Secrets Manager secret.
- **Releases.** A release ships the Worker's archives, attested.

### Changed

- An app's event that no route of the app takes is answered 422 and kept
  nowhere; `herald announce --event --app` refuses it.
- A 4xx answer to a poll, but 408 and 429, fails the run at once.
- The actions-cache store saves only from a run on the default branch and
  refuses writes where the job's cache is read-only.
- A run writes each UTC day's activity record once.
- An email part is cut where the message it is written as would pass
  `max_bytes`.
- `sha256-*` tags are moving tags by default.
- A release's gate mutates what changed since the nearest green scheduled
  run or release.

### Removed

- The Vercel and Netlify hosts. No release ships their functions.

### Fixed

- A released binary names its version: the release pull request writes it
  into the tree, and a release refuses a binary or SBOM that names
  another.
- A `Link` header is read as RFC 8288 writes links, so a listing no longer
  stops early on `rel="next last"`, an unquoted `rel` or other parameters
  around it.
- A Discord 50013 refusal names the step and the permissions it needs.
- A board's living route and report count for the Pin Messages permission.
- Each shipped kind's samples read as its own events, and a report's log
  line counts what its view shows of what it read.

### Security

- serde_json 1.0.157 closes RUSTSEC-2026-0649 and RUSTSEC-2026-0650.

## [0.1.0] - 2026-12-04

The first release of herald: it announces what happens on a forge,
a registry, a feed or an app to the places a team reads.

### Added

- **Sources.** GitHub, GitLab and Forgejo repositories and owners, by webhook
  or by poll: releases, tags, packages, CI runs, security alerts, pull
  requests, issues and milestones. Package registries, a namespace at a
  time; container images on ghcr.io and any OCI registry; feeds; and an
  app's own events through the CLI and the HTTP API.
- **Destinations.** Discord, Slack, Matrix, Microsoft Teams (a Workflows
  webhook or a Bot Framework bot), the Fediverse (the Mastodon client API,
  or herald's own ActivityPub actors, one per project where a route asks),
  and email through Amazon SES, Mailgun, Gmail, Microsoft Graph, Postmark,
  Resend and SMTP.
- **Routes.** A route matches events by source, kind, origin, attributes and
  the areas a pull request's paths fall in; groups events that share a key
  into one announcement; holds what comes in its quiet hours; edits a post
  for a late or edited release and withdraws one the forge deleted; and
  pins, threads, crossposts and mentions subscribers where its destination
  can.
- **Templates and kinds.** A kind is data with its own attributes and
  buttons; herald ships a template for each kind, and a route may give a
  dialect its own. `[presets.<name>]` adopts a shipped or local preset:
  review reminders, a small team's merge queue and private security alerts
  ship.
- **Where it runs.** The CLI and GitHub Action, `herald server`, a
  container image with a Helm chart, serverless hosts, and wasi:http hosts,
  Spin and Fastly Compute.
- **Stores.** Markers in the destination's own posts, the Actions stores, a
  branch of a GitHub, GitLab or Forgejo repository, SQLite, Postgres over
  TLS, and each serverless platform's own store; records may be sealed.
- **The queue.** A view shows whose turn each open pull request is, with
  failing checks triaged, predicted conflicts, CI capacity, review load per
  team and area, and a release's readiness against its milestones; a report
  announces it once a window or keeps one board post; rules nudge and alert.
  Areas come from path globs or each repository's CODEOWNERS file.
- **Deciders.** A view asks a model only what its rules cannot tell, and
  keeps every answer: Anthropic, Gemini and Bedrock by their own APIs, or a
  model the host runs.
- **Merge queues.** `herald merge-queue` reads a forge's queue or merge
  train and hands pull requests to it, or runs herald's own serial queue;
  `herald server` can take its steps.
- **Buttons.** Review, Re-run, Snooze, Queue and Dequeue on a post, each
  press signed in at the forge and confirmed as its route says; members ask
  herald by command in its channels.
- **Peers.** Instances sign with Ed25519, publish proved feeds and a key
  set, pull and push between each other through pinned keys, and a static
  host serves the feeds as a signed log. A CI run's ID token is its
  credential.
- **Operating it.** `herald init` writes a first config and the forge's
  workflow; `herald preview` renders every kind on every destination, and
  the wire requests with secrets by name; `herald doctor` names every gap,
  checks each destination online and lists the permissions a config needs;
  `herald import` reads existing chat subscriptions, hooks and workflows;
  `herald status` and a status page (by signed link, token or the forge's
  sign-in) show what herald did with each event; the log has a level and a
  format, and every secret is scrubbed from it.
- **Limits and settings.** Every bound, wait and retention is a setting
  beside what it bounds, untrusted input is read in bounded time and
  memory, and private events reach only the places a route names.
- **Releases.** Every release file is built with its SBOMs and attested;
  the image, the wasi:http component, its Spin build and the Helm chart are
  pushed, signed and attested; SECURITY.md holds the commands that verify
  each.

## [0.1.0-rc.1] - 2026-12-04

The first release candidate of herald: it announces what happens on a forge,
a registry, a feed or an app to the places a team reads.

### Added

- **Sources.** GitHub, GitLab and Forgejo repositories and owners, by webhook
  or by poll: releases, tags, packages, CI runs, security alerts, pull
  requests, issues and milestones. Package registries, a namespace at a
  time; container images on ghcr.io and any OCI registry; feeds; and an
  app's own events through the CLI and the HTTP API.
- **Destinations.** Discord, Slack, Matrix, Microsoft Teams (a Workflows
  webhook or a Bot Framework bot), the Fediverse (the Mastodon client API,
  or herald's own ActivityPub actors, one per project where a route asks),
  and email through Amazon SES, Mailgun, Gmail, Microsoft Graph, Postmark,
  Resend and SMTP.
- **Routes.** A route matches events by source, kind, origin, attributes and
  the areas a pull request's paths fall in; groups events that share a key
  into one announcement; holds what comes in its quiet hours; edits a post
  for a late or edited release and withdraws one the forge deleted; and
  pins, threads, crossposts and mentions subscribers where its destination
  can.
- **Templates and kinds.** A kind is data with its own attributes and
  buttons; herald ships a template for each kind, and a route may give a
  dialect its own. `[presets.<name>]` adopts a shipped or local preset:
  review reminders, a small team's merge queue and private security alerts
  ship.
- **Where it runs.** The CLI and GitHub Action, `herald server`, a
  container image with a Helm chart, serverless hosts, and wasi:http hosts,
  Spin and Fastly Compute.
- **Stores.** Markers in the destination's own posts, the Actions stores, a
  branch of a GitHub, GitLab or Forgejo repository, SQLite, Postgres over
  TLS, and each serverless platform's own store; records may be sealed.
- **The queue.** A view shows whose turn each open pull request is, with
  failing checks triaged, predicted conflicts, CI capacity, review load per
  team and area, and a release's readiness against its milestones; a report
  announces it once a window or keeps one board post; rules nudge and alert.
  Areas come from path globs or each repository's CODEOWNERS file.
- **Deciders.** A view asks a model only what its rules cannot tell, and
  keeps every answer: Anthropic, Gemini and Bedrock by their own APIs, or a
  model the host runs.
- **Merge queues.** `herald merge-queue` reads a forge's queue or merge
  train and hands pull requests to it, or runs herald's own serial queue;
  `herald server` can take its steps.
- **Buttons.** Review, Re-run, Snooze, Queue and Dequeue on a post, each
  press signed in at the forge and confirmed as its route says; members ask
  herald by command in its channels.
- **Peers.** Instances sign with Ed25519, publish proved feeds and a key
  set, pull and push between each other through pinned keys, and a static
  host serves the feeds as a signed log. A CI run's ID token is its
  credential.
- **Operating it.** `herald init` writes a first config and the forge's
  workflow; `herald preview` renders every kind on every destination, and
  the wire requests with secrets by name; `herald doctor` names every gap,
  checks each destination online and lists the permissions a config needs;
  `herald import` reads existing chat subscriptions, hooks and workflows;
  `herald status` and a status page (by signed link, token or the forge's
  sign-in) show what herald did with each event; the log has a level and a
  format, and every secret is scrubbed from it.
- **Limits and settings.** Every bound, wait and retention is a setting
  beside what it bounds, untrusted input is read in bounded time and
  memory, and private events reach only the places a route names.
- **Releases.** Every release file is built with its SBOMs and attested;
  the image, the wasi:http component, its Spin build and the Helm chart are
  pushed, signed and attested; SECURITY.md holds the commands that verify
  each.
