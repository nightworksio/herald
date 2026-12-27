<p align="center">
  <img alt="herald: a pixel-art crab blowing a golden trumpet beside the word herald" src="https://raw.githubusercontent.com/nightworksio/herald/main/.docs/brand/herald.svg" width="288">
</p>

<p align="center">
  <strong>Announce every release, version and feed entry to Discord, Matrix, Slack, Microsoft Teams, email and the Fediverse, from one <code>herald.toml</code>.</strong>
</p>

<p align="center">
  <a href="https://github.com/nightworksio/herald/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/nightworksio/herald/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/nightworksio/herald/actions/workflows/codeql.yml"><img alt="CodeQL" src="https://github.com/nightworksio/herald/actions/workflows/codeql.yml/badge.svg?branch=main"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/nightworksio/herald"><img alt="OpenSSF Scorecard" src="https://api.securityscorecards.dev/projects/github.com/nightworksio/herald/badge"></a>
  <a href="#licence"><img alt="Licence: MIT OR Apache-2.0" src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue"></a>
  <a href="Cargo.toml"><img alt="MSRV" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fnightworksio%2Fherald%2Fmain%2FCargo.toml&amp;query=%24.workspace.package%5B'rust-version'%5D&amp;label=MSRV"></a>
</p>

herald announces what happened to the places people gather. Each post is
formatted for its destination and threaded where the destination can thread,
and it is never posted twice. One `herald.toml` describes it all. The same
file runs as a GitHub Action, a serverless endpoint or a container, and
nothing long-lived is needed: a repository with a workflow and one secret is
enough to start.

> **In development.** No version is tagged, and herald is published to no
> registry. The first release is 0.1.0, tagged when every source,
> destination, store and layer below is built. The [status](#status) table
> says what is built today.

## What it does

**Four sources.**

- forge releases and CI runs from GitHub, GitLab and Forgejo or Gitea,
  from one repository or every repository an owner holds;
- package versions from Packagist, crates.io, npm, Docker Hub and PyPI,
  and image tags from ghcr and any OCI registry;
- entries in RSS, Atom and JSON Feed feeds;
- anything an app says, through the CLI or the HTTP API.

**Six destinations.**

- **Discord:** announcement, forum and text channels, with crossposting, a thread per announcement, and opt-in role pings pinned by `allowed_mentions`;
- **Matrix:** threaded messages in any room, from a bot account;
- **Slack:** Block Kit messages with threaded overflow, from a bot or an incoming webhook;
- **Microsoft Teams:** Adaptive Cards from a bot or a Workflows webhook;
- **Email:** one message per part, each later part a reply to the first, through an SMTP server, Amazon SES, Mailgun, Gmail or Microsoft Graph whole, or as its parts through Postmark or Resend;
- **the Fediverse:** posts from a Mastodon-API account, or from herald's own
  ActivityPub actor that people follow per project.

**Three layers**, each serving everything the one before it does:

| Layer | Runs as | Adds |
|-------|---------|------|
| Actions-only | the CLI in GitHub Actions | announcements from forge events, scheduled polling and thread housekeeping |
| Serverless | Cloudflare Workers or AWS Lambda | the HTTP API, verified webhooks, slash commands and buttons, Matrix commands, the ActivityPub actor |
| Container | a signed multi-arch image on GHCR, under Compose, Kubernetes or Helm | the same endpoint, with SQLite on a volume or Postgres |

`herald doctor` names every feature a config asks for that the layer it runs in
cannot serve, before anything posts, with the first layer that serves it.
`--layer` names the host to check for: `actions`, `server`, `lambda`, `azure`,
`worker`, `deno`, `node`, `wasi`, `spin`, `spin-postgres` or `fastly`. It
says what asks each host for rounds, and where `[schedule]` disagrees with the
cron its deploy files ship. `--format json` prints the same findings as one
JSON document in the shared doctor report format, version 1: each note, gap,
value still to fill and mistake is a check, and herald's own section, its
`extension`, is as [`herald-doctor.schema.json`](herald-doctor.schema.json)
describes. Both show the instance among other heralds
([federation](.docs/federation.md)). `--online` also reads every secret, asks each source what it checks of what it reaches (or says why no source is asked, such as a source's token that cannot be read), and
asks each destination, with nothing posted, whether it takes its credential and
grants what each route needs: a Discord bot's permissions in the route's
channel as Discord resolves them, a Slack bot token's scopes, a Matrix bot's power level in its room, a
Mastodon server's own character limit against the route's `limit`, and a Slack
incoming webhook by an empty post Slack refuses before anything reaches the
channel. It opens each session a destination holds once, Slack's Socket Mode
with the app-level token, Discord's gateway and a Matrix sync, and leaves it as
soon as the platform takes it up, so a wrong or scope-less `xapp-` token shows
before `herald server` starts. `--online --post` also posts one test message
to each route's destination, a plain post with no crosspost, thread, pin or
mention, kept in memory so no real announcement is held back by it, and names
the post's link, or its id where the destination answers no link. A
destination's interactions word it with `test_title` and `test_body`, which
`{{ route }}` names the route in.

**Never twice, never half-posted.** Each announcement has a deterministic
key, and every step that lands is recorded: the post, the crosspost, the
thread, each overflow chunk and the pin. A rerun finds the key and sends
nothing. An interrupted run is finished by the next one, which sends only
what is missing.

## Quick start

`herald init` writes a first `herald.toml` and the workflow that runs it from a few answers, each also a flag, names each secret to store and offers one test message ([a first run](.docs/first-run.md)); `herald import` writes one from what already announces: the GitHub app in Slack or Teams, a forge's chat webhooks or a workflow's announcing steps ([importing](.docs/import.md)). Every key `herald.toml` takes is listed, with its type and what it sets, in the [settings reference](.docs/settings.md), generated from the schema. The [gallery](.docs/gallery/README.md) shows each kind herald announces as each destination shows it, with the text `herald preview` prints and the requests the destination is sent, generated from the same renderers.

The snippets below show the configuration that [ADR-0006](.docs/decisions/0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md) and [ADR-0009](.docs/decisions/0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md) fix.

`herald.toml`, herald's own, announcing its releases and pre-releases into the NightWorksIO Discord's private `herald-test` channel, each with a thread and the newest pinned:

```toml
#:schema https://raw.githubusercontent.com/nightworksio/herald/main/herald.schema.json
version = 1

[store]
kind = "markers"

[markers]
key = { secret = "HERALD_MARKER_SECRET" }

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.herald]
kind = "github"
repository = "nightworksio/herald"

[[routes]]
id = "herald-releases"
sources = ["herald"]
kinds = ["release"]
destination = "discord"
channel = "1578866442697314354"
template = "package-release"
thread = { name = "{{ event.project }} {{ event.attributes.version }}", archive_after = "14d" }
pin = "markers"

[templates.package-release]
title = "📦 {{ event.project }} {{ event.attributes.version }}{% if event.attributes.prerelease %} · pre-release{% endif %}"
body = "{{ event.body }}"
```

`.github/workflows/announce.yml`, with the Action pinned by commit:

```yaml
on:
  release:
    types: [published]

permissions:
  contents: read

concurrency:
  group: herald-${{ github.ref_name }}

jobs:
  announce:
    runs-on: ubuntu-latest
    environment: announce
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: nightworksio/herald@<commit-sha>
        env:
          HERALD_DISCORD_TOKEN: ${{ secrets.HERALD_DISCORD_TOKEN }}
          HERALD_MARKER_SECRET: ${{ secrets.HERALD_MARKER_SECRET }}
```

The Action's `command` is `announce` where neither it nor `args` is given; `poll`, `housekeep`, `merge-queue` and `doctor` (with `online: true`, `--online`) run those commands, and `args` runs any of herald's, one argument to a line (inputs in [`action.yml`](action.yml)). The Action puts the binary's directory on the job's `PATH`, so a later step runs `herald`, and names it and its version as the outputs `binary` and `version`. `command: deploy` deploys a Cloudflare Worker or a Deno Deploy app from the release's attested archive, with the config, once `herald doctor` finds nothing it lacks on that host ([deploy](deploy/README.md#from-the-action)); Deno's documentation says Deno Deploy will be sunset in April 2027.

The `markers` store keeps herald's never-twice ledger in the posts herald
makes, so the run writes nothing to the repository. It has no compare-and-set,
so the release's own `concurrency` group keeps to one herald run at a time.
`[markers] key` names the secret every route's markers are keyed with; where it
is absent, a route's key is derived from its destination's credential, so a new
credential gives the route new markers. `herald token marker` prints a new
`HERALD_MARKER_SECRET`, once. A webhook, which cannot read its posts back,
keeps the ledger in the `actions-cache` store instead, saved from a run on the
default branch alone. [The first run](.docs/first-run.md#the-store) says how
far the `markers` store reads back, and shows the workflows the `actions-cache`
store runs in.

### herald's own ActivityPub actor

A `kind = "activitypub"` destination announces as an actor on your own
domain, which people follow per project. Each route names its actor:

```toml
[destinations.fediverse]
kind = "activitypub"
domain = "herald.example.org"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }

[[routes]]
id = "herald-notes"
sources = ["herald"]
destination = "fediverse"
actor = "herald"
template = "package-release"
```

The actor signs with an RSA private key of 2048 to 8192 bits in a PKCS#8
PEM. Make one (`--bits` 3072 or 4096 for more) in a file its owner reads:

```sh
herald activitypub keygen herald-activitypub.pem
```

The destination's `deliveries` (8) sets how many of an announcement's
followers' inboxes it delivers to at once, whichever command announces.

Store the file's contents as `HERALD_ACTIVITYPUB_KEY`. Every run loads the
key before it sends anything. `herald doctor` loads it too, wherever it is
set.

People find and follow the actor through `herald server`.

A route can announce each project as an actor of its own, named by a
template that reads `event.project`:

```toml
[[routes]]
id = "per-repository"
sources = ["lemonfiber"]
destination = "fediverse"
actor = "{{ event.project | lower | replace('.', '-') }}"
template = "package-release"
```

The route then serves an actor for each project its sources and apps name
and each repository its owner sources take, so `@plugin-sonarr@herald.example.org`
follows one repository. A project whose name is no actor's name (at most
30 lowercase letters, digits, `_` or a `-` within) is not announced on the
route; `herald doctor` names it. Each name is one actor's: a project
whose name a route's own actor holds, or that another project names too,
is not announced as it, and `herald doctor` names both. A repository that leaves its owner's
selection keeps its actor while it has followers, taking no new follows,
until its last follower leaves or `keep_members` passes; herald then
answers that the actor is gone.

### herald among other instances

`[federation]` names the domain herald serves on and its Ed25519 keys; a
`herald` destination publishes a signed feed of herald's own, and
`[federation.pages]` writes it as a signed log a static host serves;
`[peers.*]` pins the other heralds this one trusts, by the keys their
operators confirm with `herald peer add`; a `herald` source pulls a
peer's feed through those keys, and takes what the peers it grants
`push` send to its inbox, each request kept in the peer's audit of the
day for `herald peer log`; a `herald-push` destination pushes each event
to a peer's inbox. [.docs/federation.md](.docs/federation.md) covers each.

### herald server

`herald server` answers forge webhooks and serves herald's ActivityPub
actors, and polls and keeps house on `[schedule]`, until it is stopped. It
listens on `127.0.0.1:8080`, for a reverse proxy in front of it that
terminates TLS:

```toml
[sources.herald]
kind = "github"
repository = "nightworksio/herald"
webhook = { secret = "HERALD_GITHUB_WEBHOOK" }

[schedule]
poll = "30m"
housekeep = "12h"

[server]
listen = "127.0.0.1:8080"
```

- Point the repository's release webhook at `https://<your host>/hooks/herald`, with the secret stored as `HERALD_GITHUB_WEBHOOK`.
- herald answers each verified release with 202 and announces it after the reply.
- An ActivityPub actor is served at `/users/<actor>`, with its Notes, its inbox, the shared inbox `/inbox` and WebFinger.
- `/` answers herald's own page, which tells the newest entries the instance's feeds list and links only what the host already serves to anyone, with herald's crab at `/crab.png` and its mark, each actor's avatar, at `/mark.png`; `root = { entries = 0 }` keeps its links alone, `root = "none"` answers 404 there, and `root = { redirect = "https://…" }` sends it elsewhere ([.docs/federation.md](.docs/federation.md#the-page-at-the-root)).
- `--listen` or `HERALD_LISTEN` takes the place of `listen`.
- `busy_retry` ("30s") is how long a request whose work found no place is asked to wait, `read` ("30s") and `held` ("90s") how long a connection may take to send its headers and how long it is held at most, and `accept_pause` ("100ms") how long the server waits after a connection could not be accepted.
- `[server.sessions]` sets how a session a destination holds connects again: `first_wait` ("1s"), doubled up to `longest_wait` ("1m"), each wait between half of it and all of it unless `jitter = false`. The store keeps where a Matrix sync stands, so a sync taken up again answers the commands given while none was held, unless they are older than `stale` ("10m"). A session whose credential is refused stops.
- `base`, such as `"/herald"`, serves every endpoint under that path, for a reverse proxy that serves herald beside other things; the ActivityPub actors' ids, and the addresses `slack manifest` and `matrix registration` print, are under it too.
- `[server]` also sets `jobs` (how many pieces of work it does at once: announcements, activities and commands), `queue` (how many pieces of work may wait for a place, as many as `jobs` where absent), `connections`, `body`, `fetches`, `completions` (how many autocompletions a session answers at once) and `silence` (how long a session's connection may take to open, and, in the native binary, how long it hears nothing before it checks the connection), and `[server.keys]` sets where inbound activities' keys are kept (`cache = "memory"` or `"store"`), `refresh_after`, `reread_after`, `most` and `document` (the most of a key's document read) ([ADR-0014](.docs/decisions/0014-herald-server-answers-first-and-works-after-on-one-task-within-limits.md)).

`herald doctor --layer server` names what the config asks for that the
server cannot serve.

`[http]` sets how herald's own requests reach the services the config names:
`connect` ("10s"), `total` ("30s", or `HERALD_TIMEOUT_MS` in its place),
`proxy` (`"environment"`, the default, which honours `HTTPS_PROXY` and
`NO_PROXY` where the host does; `"none"`; or a proxy's URL), `ca_file`, a
PEM file of certificate authorities trusted beside the Mozilla roots, such as
a GitHub Enterprise Server's private CA, beside `herald.toml` or in a directory
`[files] allowed` names, as every file the config names is, and `body` ("32MiB", at most
"128MiB"), the most of a response herald reads. A proxy URL and `ca_file` are for the
native binary, the image and Lambda; other hosts refuse them, naming why. None
of it applies to the hosts herald reaches on others' behalf, which keep
ADR-0007's 5 and 10 seconds at most, read no more than "32MiB", go through no
proxy and trust the Mozilla roots alone. A read that failed in a way that may pass is sent again in the run, `retries` (2) times after `retry_wait` ("1s"), doubled, or its `Retry-After` up to `retry_after` ("1m"); a post never is ([ADR-0125](.docs/decisions/0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)).

`[server.inbound]` sets what a signed request may carry and still be
checked: `replay_window` ("5m"), `signatures` (4) and `covered` (16, the
headers one ActivityPub signature may name). `[render]` sets how far a
template may go: `fuel` (100000), `recursion` (16) and `output` ("256KiB").
Each of these, `[server] body`, `[server.keys] document` and `[http] body` may be at most four times its default,
and `herald doctor` names any set above it.

`[announce]` sets `lease` ("20m"), how long a run holds an announcement it
claimed before another may finish it, and `latest_attempts` (3), how often a
run writes what a project last announced again when another write lands
first.

`[run]` sets how many routes an event is announced to at once, `routes` (4),
and how many sources a poll reads at once, `sources` (4). 1 goes one after
another in the file's order. `failing_polls` (3, at most 12) sets how many of a source's polls in a row may fail, each a warning, before the run fails ([ADR-0125](.docs/decisions/0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)). On the `git-branch`, `forgejo-branch`,
`gitlab-branch`, `repo-variables`, `actions-cache` and `markers` stores, which
write one record at a time, routes and sources always go one at a time.

`[run] deadline` ("15m") sets how long after it starts a poll takes work, on
every host; set it below the job's or the host's own timeout. Once no more
than `[server.work] spare` of it is left, a poll takes no new source, event
or send: it finishes what it is sending, keeps its cursors and activity,
says "The poll stopped at its deadline", exits 0 and leaves the rest to the
next poll. `herald doctor` says the deadline.
It prints each source's lines as that source finishes, and writes its
activity record and what each project last announced once rather than
for each event ([ADR-0133](.docs/decisions/0133-a-run-writes-its-activity-once-a-poll-keeps-what-each-project-last-announced-once-stops-at-its-deadline-and-tells-each-source-as-it-finishes.md)).

Each source sets how a poll reads it: `backfill`, how many of the newest
releases, versions or entries the first poll announces, and the first poll of a signal a forge source takes later ([ADR-0127](.docs/decisions/0127-a-signal-a-source-takes-later-is-first-polled-as-a-new-source-is.md)), none where absent;
`page` (30), how many of the newest releases, versions or entries one page
a poll reads asks for; `pages` (4, at most 16), how many pages of a listing a later poll
reads back until a page holds what the poll before read, a poll stopped there named by
`herald status` and `herald doctor`; tags are read newest first on GitLab and Forgejo, through
GitHub's GraphQL API, newest tagged commit first, where a GitHub source has a token, and whole, every
page up to `pages` each poll with no `304` to spare it, where one has none, as GitHub's REST API lists
them by name ([ADR-0128](.docs/decisions/0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md)); `remembered`, how many its cursor remembers: 500, or where more, every identity one poll may list of items a listing tells by their identity alone (tags, image tags, runs, check suites, statuses, deployments, milestones and GitLab's releases), and at least `page` and that many. An item whose time its forge fixes (a GitHub or Forgejo release, a pull request, an issue, an alert, a package or registry version other than an image tag, a dated feed entry) is never announced once older than the newest of its signal the source's first poll of it found, or than `keep_ledger`; a store whose records are too small for the cursor lowers `pages`, then `most_packages` or `most_tags`, then `page` where the source names none, and `herald doctor` names the value ([ADR-0128](.docs/decisions/0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md));
and `parse` ("4MiB", "16MiB" on Packagist and "32MiB" on npm, and at most four times that), the most of an answer it parses. A `github`, `gitlab` or `forgejo` repository source's `missing = "wait"` reads its repository or project answered 404 as nothing yet, never a failed poll, and `herald doctor --online` names it ([ADR-0129](.docs/decisions/0129-a-source-may-wait-for-the-repository-it-names.md)).

Housekeeping also forgets what the store keeps past `[store]`'s
`keep_deliveries` (each webhook delivery's id, "7d", and at least "3d"),
`keep_ledger` (each ledger entry and its deliveries to followers' inboxes,
"90d" after a run last claimed it or marked it found again, which a poll does
at most once each half of it for an item a listing tells by its identity alone) and `keep_notes` (each Note herald's
actors published, "forever"). `keep_ledger` and `keep_notes` also take
`"forever"`; `keep_activity` ("14d") forgets each day of the activity record [`herald status`](.docs/status.md) reads.

Every store that keeps records also sets `attempts` (3, at most 12), how many times it tries a write
that lost a race to an unrelated write, or was unanswered and, read back, had not landed. The
`repo-variables` store sets how its lock is taken as abandoned:
`lock_lease` ("10m", at most "40m"), how long a lock holds by GitHub's
clock, and `lock_patience` (10, at most 40), how many times a lock with no
time to judge it by is found held and unchanged. The `fastly-kv` store sets
`tombstone` ("1h"), how long a deleted record's mark is kept before Fastly
expires it. `herald doctor` names each of `attempts`, `lock_lease` and
`lock_patience` set above its default.

### Every repository an owner holds

A forge source can name an `owner`, an organization, GitLab group or user,
in place of a `repository`. Each round lists the owner's repositories and
polls each one it takes on its own, with its own cursor. Which repositories
it takes, how it reads them as a GitHub App, and how a GitLab group's
members get webhooks are in [`.docs/owners.md`](.docs/owners.md).

### Where each event goes

Every forge and registry event carries `event.origin`: `forge` and `host`
(the source's `kind` and its host, so GitHub Enterprise Server, GHE.com and
self-managed GitLab name their own), `owner`, `repository` (the full path,
or the package's name), `id`, `topics`, `properties`, `visibility`, and
`source`, the source or app it came through. A registry's `owner` is the
package's scope, vendor or namespace, and its packages are public with no
topics or properties. Templates read it as `{{ event.origin.repository }}`;
a template reading it loads only on a route whose every source gives one.

A route's `match` narrows what its sources give; `sources` stays required.
Each list takes any of its values and every event where empty, and every
key must hold:

```toml
[[routes]]
id = "plugins"
sources = ["org", "registry"]
destination = "discord"
channel = "1566184281406177531"
template = "release"
match = { projects = ["plugin-*"], repositories = ["*/plugin-*"], owners = ["lemonfiber"], forges = ["github", "npm"], hosts = ["github.com"], topics = ["media"], properties = { team = ["core"] } }
```

`projects`, `repositories` and `owners` are case-insensitive globs.
`properties` needs every named property to hold one of its values (any
value where none is given), and `attributes` every named attribute of the
event's kind, compared as text ignoring case. `not`, written as a `match`
is, leaves out whatever it takes. An event with no origin, such as a
feed's, passes only a `match` that names projects and attributes alone.
A route whose `kinds` names a kind none of its sources announces is
refused, as is an attribute no kind it takes carries.

An owner's member can also name routes: `routes = ["plugins"]` under
`[sources.<owner>.repositories."<glob>"]` adds those routes for its events,
whatever sources they name, and `routes_only = true` makes them the only
ones. A route named so still narrows by its kinds, pre-releases, versions
and `match`. A route not declared private refuses such an override where
the owner takes private or internal repositories, as above. A route
announcing each project as an actor of its own serves only the projects
its `match` and its members' overrides take.

### Taking by name, less what `not` names

A route's `versions` and a source's `runs.workflows` choose by name the
same way: what they take, less what their `not` names, whatever the rest
takes.

A route's `versions` takes only the events whose version it matches
whole: a glob such as `"*.*.*"`, in which `*` stands for any run of
characters and `?` for any one, or a table of `glob` or `regex`, a regular
expression, with `not`, written as `versions` is, for what is left out
whatever the rest takes:

```toml
[[routes]]
id = "caddy-images"
sources = ["caddy"]
destination = "discord"
template = "package-release"
versions = { glob = "*.*.*", not = "*-*" }
```

That takes `2.8.4` and leaves out `2.8.4-alpine` and `latest`, as
`versions = { regex = '\d+\.\d+\.\d+' }` does. A route with `versions` takes
no event without a version and loads only where its kinds are versioned;
a `not` holding a `not`, `glob` beside `regex`, or a regular expression
herald cannot read or that compiles to more than 64 KiB does not load.

A source's `runs.workflows` takes the runs of the workflows its globs
name, every one where empty, or a table of `glob`, the globs taken (every
workflow where absent), and `not`, the globs left out:

```toml
[sources.app]
kind = "github"
repository = "acme/app"
signals = ["run"]
runs.workflows = { not = ["CodeQL", "stale"] }
```

That announces every workflow's runs but CodeQL's and stale's. A table
naming neither does not load.

### Presets

A `[presets.<name>]` table adopts a preset herald ships, or a local one beside `herald.toml`:
the tables it stands for, written as the config loads and overridden key by key ([`.docs/presets.md`](.docs/presets.md)).

### Releases, tags and pre-releases

A forge source announces each published Release by default. `signals`
chooses what it announces of each repository: `"release"`, `"tag"`, or
both:

```toml
[sources.train]
kind = "github"
owner = "lemonfiber"
signals = ["release", "tag"]
prerelease = "tag"
```

A tag and a Release of it share one identity, so a route announces the
version once, whichever comes first. Both are `release` events, and a
template tells them apart by `event.attributes.signal` (`"release"` or
`"tag"`). A tag's title is its name, its body its annotated message, and
its time the annotated tag's date, or else its commit's. Releases and tags
are each asked with their own `ETag`. On GitHub's REST API a new tag costs
up to two more requests to read its date and message; GitLab lists them in
full, and a GitHub owner polled through GraphQL reads them in its batch.
A webhook of a tag made (GitHub's and Forgejo's `create`, GitLab's tag
push) polls its source at once, so the tag is read in full and announced
or held like any tag a poll finds.
`herald announce --from <forge>` in a run pushing a tag, or for the tag
`--release` names or a GitLab tag pipeline is for, announces that tag where
its forge has no Release of it, and holds it where the source holds tags.

Where a repository's signals take both, `prefer = "release"` (the
default) holds a tag with no Release for `tag_window` ("1h", at most
"7d"), counted from when herald first sees the tag. A Release that arrives
in time is announced instead; otherwise the next poll or housekeeping round
after the window announces the tag. The held tag is kept in the store, so
the markers store, which keeps none, needs `prefer = "first"`, which
announces whichever comes first.

`prerelease` chooses how a pre-release is told: `"either"` (the forge's
flag, or a pre-release part in the version such as `v1.2.0-rc.1`; the
default), `"flag"` (the flag alone) or `"tag"` (the version alone). A tag
carries no flag, and neither does a GitLab release, so `"flag"` marks no
tag and does not load on GitLab.

### Packages

`signals = ["package"]`, beside or in place of the others, announces each
new version of the packages the forge's registry holds for the
repository, as a `package-version` event whose `signal` attribute is
`"package"` and whose `package` and `package_type` attributes name the
package and its type:

```toml
[sources.herald]
kind = "github"
repository = "nightworksio/herald"
token = { secret = "GITHUB_TOKEN" }
signals = ["release", "package"]
package_types = ["container", "npm"]
packages = ["herald*"]
```

`package_types` narrows the types (every type where absent; GitHub lists
npm, maven, rubygems, docker, nuget and container) and `packages` the
names, as globs. A container image announces each of its tags but those
`moving` names (`["latest", "sha256-*"]` where absent), each under the registry's
identity `<registry>/<owner>/<image>/<tag>`, so a registry source of the
same image shares it and a route announces it once. `registry` names the
registry's host where it is not the default: ghcr.io beside GitHub,
`containers.<host>` beside a GitHub Enterprise Server or a GHE.com tenant,
each image's own on GitLab, and the instance's on Forgejo. Other types
take `<forge host>/<type>/<owner>/<package>/<version>`.

GitHub and Forgejo list an owner's packages, of which the source keeps
those linked to its repository; GitHub answers only with a token that may
read packages. A GitHub repository source reads the images it names
through the registry instead, with no classic token, where
`packages_through = "registry"`: each of `packages`, an image's whole
name, the repository's owner's on `registry`, read as an `oci` source
reads one. On ghcr.io a source with a token sends it to ghcr.io's token
service alone, so a job's `GITHUB_TOKEN` with `packages: read` reads a
private image its repository may read; any other registry, and a source
with no token, is asked with an anonymous pull token:

```toml
[sources.herald]
kind = "github"
repository = "nightworksio/herald"
signals = ["release", "package"]
packages = ["herald"]
packages_through = "registry"
```

Its cursor remembers every tag of each image, so `most_tags` (10000, at
most 100000) bounds each image's listing, an image listing more refused
for the round; a store whose records cannot hold that many lowers it
where the source names none, and `herald doctor` names the value
([ADR-0128](.docs/decisions/0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md)).
A private image on a registry other than ghcr.io needs the packages API
and its token. `herald doctor --permissions` names which way each source
reads, and where its token goes. An owner source lists them once a round for all its
members, and polls each member the listing names even where it follows
the owner's events. A package is seen as the stricter of its own visibility
(GitHub's package visibility, the project's on GitLab, the owner's on
Forgejo) and its repository's, so a private package of a public
repository, and a public package of a private one, reach only `private`
routes under `[doctor] private_to_public = "refuse"`, the default.
`package_visibility = "package"` lets the package's own visibility
decide. GitLab lists a project's packages, and its container
images' tags. A listing reads at most `most_packages` entries (1000, at
most 100000) before it refuses the round, each package's versions are
asked with their own `ETag`, and a round keeps the newest `page` versions
of a repository's packages and each published since the newest the poll before read. A new source announces its newest `backfill`
versions, as it does releases; a source that already polled before it
took packages remembers the versions it first finds without announcing
them. GitLab's image tags carry no time in their listing, so a new source
remembers the tags it first finds without announcing any. GitHub's `registry_package` and `package` webhooks and Forgejo's `package` webhook poll the source at once.

### CI runs, alerts, pull requests, issues, milestones and deployments

A forge source's `signals` also take `run`, `alert`, `pull-request`, `issue`, `milestone` and `deployment`,
each announced with one vocabulary on every forge, narrowed per source and matched by a route's `match.attributes`:

- `run`: CI runs, from GitHub Actions, GitLab pipelines, Forgejo Actions,
  and GitHub's check suites and statuses. [`.docs/runs.md`](.docs/runs.md)
- `alert`: security alerts, from GitHub's code scanning, Dependabot and
  secret scanning, and GitLab Ultimate's vulnerabilities. It is a private
  kind, so a route taking it says `private = true` or, on purpose,
  `private = false`. [`.docs/alerts.md`](.docs/alerts.md)
- `pull-request`: pull requests and merge requests opened, readied for
  review and merged, with a `bot` attribute. [`.docs/pulls.md`](.docs/pulls.md)
- `issue`: issues opened, closed and reopened. [`.docs/issues.md`](.docs/issues.md)
- `milestone`: milestones closed, opened, reopened, deleted and overdue, overdue found only by a poll. [`.docs/milestones.md`](.docs/milestones.md)
- `deployment`: GitHub's and GitLab's deployments, in the state each reached; a `version` groups a release train into one post. [`.docs/deployments.md`](.docs/deployments.md)

### The queue

A `[views.<name>]` table names which open pull requests of repositories
or whole owners herald shows and whose turn each is, bots' bumps batched;
it reads them live, or kept, from records its webhooks keep current.
A `[reports.<name>]` table announces a view once a window, at a wall-clock
time in its own time zone, through the routes naming the report, and the
shipped `herald:queue` template renders it. A `[boards.<name>]` table, or
a route with `living = true`, keeps one pinned post of a report, edited
each window. A `[rules.<name>]` table nudges each pull request that waited
past one of its `stages`, once a stage and spell of waiting. `herald queue`
prints a view now ([`.docs/queue.md`](.docs/queue.md)); a view's `decide` asks
models only what its rules cannot tell ([`.docs/deciders.md`](.docs/deciders.md));
a `[merge_queues.<name>]` table merges what a writer queues, by `herald merge-queue --apply` or the Action's `command: merge-queue` with `apply: true` on a schedule ([`.docs/merging.md`](.docs/merging.md)).

### Registries

PyPI, a package not yet published (`unpublished = "wait"`), every
package of a namespace, an owner's container images on ghcr and an image
on any OCI registry: [`.docs/registries.md`](.docs/registries.md).

### Feeds

A feed whose URL carries a credential, such as a private feed's token,
names the secret that holds the URL, so the URL is sent as a secret and
printed nowhere:

```toml
[sources.mine]
kind = "feed"
url = { secret = "HERALD_PRIVATE_FEED" }
```

`herald doctor` notes a written URL with a user, or a query parameter
named for a credential (`token`, `feed_token`, `private_token`,
`access_token`, `api_key`, `key`, `secret`, `password`, `auth`, `sig` or
`signature`). An entry is named by the feed's host, a digest of its URL
and the entry's id, link or a digest of its title and date; a feed read
from a secret names each entry by a digest. Where any part of its URL
(the URL itself, each query value, each query name of 8 bytes or more or
with no value, its user, password or fragment, and its path as
`guard_path` says) is in an entry's link, written or percent-decoded and
in any case, the link shows its origin alone; a feed or entry title or a
body holding one is not shown; and where a query value, valueless name,
user, password or fragment is shorter than 8 bytes, every link shows its
origin alone and no title or body is shown. `guard_path` (true) guards
the path whole, and each segment of it and each part of a segment up to
one of its dots of 8 bytes or more; `guard_path = false` says the path is
only the feed's address and guards only the parts of it that look like a
token (8 bytes or more with a letter and a digit, or 20 or more). A
repository's feed authenticated by `?feed_token=` (GitLab) or `?token=`
(GitHub) shares its path with every entry it links, so it sets
`guard_path = false` to keep its titles and links, and `herald doctor
--online` notes one left unset; a repository or user named like a token,
such as `project2024`, still shows no title, body or whole link. A secret
in the path is told only where it is 8 bytes or more.
A cursor holding entries by the feed's URL is read under these names, so no entry is
announced again; an entry announced under its feed's URL is withdrawn
under that identity.

### Edits to a late or edited release

A Release that comes after its tag was announced edits the tag's post to
the Release: the post and each chunk are edited in place, extra parts are
posted as chunks, parts no longer needed are deleted, and a Discord thread
opened from the post is renamed. A route's `late_release` chooses this:
`"edit"` (the default; a destination that cannot edit posts the Release
anew), `"post"` (always anew) or `"skip"` (leave the tag's post).
`edits = "release"` on a route also edits a Release's post when its name
or notes change on the forge; it is off by default:

```toml
[[routes]]
id = "train"
sources = ["train"]
destination = "discord"
channel = "1566184281406177531"
template = "release"
edits = "release"
```

The forge's own edit event (GitHub's `edited`, Forgejo's `updated`,
GitLab's `update`) is announced as an edit, and a poll watches the newest
`edits_depth` Releases (30, at most `page`) of a source a route edits
for, by a digest of their name and notes. Discord (bot or webhook),
Slack's bot, Matrix, Mastodon and ActivityPub edit; a Slack incoming
webhook does not, and the markers store records nothing of what a post
shows, so it edits nothing. ActivityPub sends the Note's `Update` to each
follower its `Create` reached; one Note carries every part, so it sends no
`Delete`.

### One post for a release train

A route's `group` gathers the events that share a key into one
announcement, such as every repository a train tags with one version:

```toml
[[routes]]
id = "train"
sources = ["org"]
destination = "discord"
channel = "1566184281406177531"
template = "train"
group = { key = "{{ event.attributes.version }}", window = "30m", lead = ["lemonfiber"] }

[templates.train]
title = "{% if group %}Release {{ group.key }}{% else %}{{ event.title }}{% endif %}"
body = "{% for member in events %}- {{ member.project }} {{ member.attributes.version }}\n{% endfor %}"
```

`mode = "hold"` (the default) holds the members for `window` ("30m", at
most "7d", from the first member) and announces them as one post at the
next poll or housekeeping round. `until = "lead"` posts as soon as the
lead comes, `until = "calm"` once no member came for `calm` ("2m"), and a
route's [quiet hours](.docs/quiet.md) hold what comes in them until they
end. `mode = "edit"` posts the first member at once and edits the
post as the others come within the window, where the destination edits
a post. `lead` names, by project globs, whose event leads the post: the
first glob that matches a member wins, and the first member leads
otherwise. Templates read `events` (the members, lead first) and
`group.key`. Where an event is announced alone, `events` holds only that
event and `group` is none, so one template serves both.

A member that comes after its group was announced is posted alone
(`late = "post"`, the default), edited into the group's post
(`"edit"`), or left out (`"skip"`). A Release of a member the post shows
as a tag, or an edit of a member's Release, edits the group's post as
`late_release` and `edits` say. An event whose key renders empty or
longer than 256 bytes, or one past `most` (25, at most 100) or past what
the store keeps in a record, is announced alone. The markers store keeps
no groups, and a route to a herald feed or push, which carries each event as an envelope of its own, takes no `group`. `herald preview --group v1.2.0` renders a route's group of the samples of each kind it takes ([preview](.docs/preview.md)).

### A deleted release

`withdraw = "delete"` on a route withdraws a Release's posts once the
forge deletes the Release (GitHub's and Forgejo's `deleted`, GitLab's
`delete`); `"keep"`, the default, leaves them. Each message herald posted
is deleted, the route's pin is let go, a thread opened from the post is
archived where the route archives threads, ActivityPub sends each follower
the Note reached its `Delete`, a herald feed lists a tombstone, and a
herald push pushes one to the peer. A
grouped member leaves the group's post, which is deleted once it shows
none. What the project last announced falls back to its stable release. A
Release published again later is announced anew. A destination that edits
nothing, such as a Slack incoming webhook, deletes nothing, and the
markers store cannot record a withdrawal. A withdrawal a run could not
finish is finished by the next round.

`herald withdraw releases github.com/212613049/v2.103.3` withdraws a
release from one route whatever its `withdraw` says, `--every-route` from
every route, and `--dry-run` prints what each would remove. The identity
is the forge's host, the repository's id and the tag. Any event, a feed
entry among them, is named by its identity as `herald status` and the
activity record print it.

### An app's own events

Any app can announce through herald: a deploy script, a CI step, a service
of your own. A route names the app among its sources, and the app holds a
token herald keeps only the hash of:

```toml
[[routes]]
id = "deploys"
sources = ["ci"]
destination = "discord"
channel = "1566184281406177531"
template = "deploy"

[apps.ci]
tokens = ["sha256:50d858e0985ecc7f60418aaf0cc5ab587f42c2570a884095a9e8ccacd0f6545c"]
projects = ["herald"]
```

- `herald token new --app ci` prints a new token once, with the `tokens` line to keep. Add a second token before removing the first to rotate it. A CI run may present the ID token its CI issues instead: `oidc = [{ issuer = "https://token.actions.githubusercontent.com", claims = { repository_id = "123456" } }]` takes a token of that repository's runs meant for this herald, and `peers` lets those runs push into a herald source as the names it lists; [federation.md](.docs/federation.md#a-ci-runs-id-token-as-its-credential) says what each entry binds and how the issuer's keys are read.
- An app names at least one project, and at least one route names it among its sources, unless it only stands for `peers`; herald refuses a config where either is missing. A project is a case-insensitive glob: `projects = ["plugin-*"]` scopes the token to every plugin. Only a project named without a wildcard is the app's own, so a glob never withholds a member announcing as a matching project, and has no actor of its own.
- An event is herald's event JSON, as [`herald-event.schema.json`](herald-event.schema.json) describes it: `{"id": "7", "project": "herald", "title": "Deployed"}`, with `kind`, `body`, `links`, `attributes`, `occurred` and `origin` where there are any. An `origin` is checked as a forge's (`forge` a kind's name, `host` a host, `owner` and `repository` paths, an `id`), and herald names its `source` itself. Its kind is `message` where it names none. An app sends any kind the config knows: `release`, `package-version`, `feed-entry`, `message`, or one it declares. A declared kind names the attributes its events carry, and herald refuses an event whose attributes do not fit ([ADR-0018](.docs/decisions/0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md)):

  ```toml
  [kinds.deploy]
  description = "A deploy of a service."
  links = ["dashboard", { name = "status", label = "Status page" }]
  attributes = { region = { type = "text", required = true }, canary = { type = "flag" } }
  ```

  A template reads them as `{{ event.attributes.region }}`, and `herald doctor` names each attribute a template prints that a kind its route takes does not carry. A kind's links are its buttons, in order, each labelled by its `label`, by herald's wording for `release`, `changelog` and `entry`, or by its name ([ADR-0019](.docs/decisions/0019-a-kind-s-links-are-its-buttons-each-labelled-by-the-config-or-by-herald.md)).
- `herald announce --event deploy.json --app ci` announces it from a file, or from standard input with `--event -`. `herald preview --event deploy.json --app ci` checks it as the HTTP API would and shows what each of the app's routes that takes it would post, sending nothing ([preview](.docs/preview.md#an-apps-event)).
- `herald server` takes it at `POST /api/projects/herald/events` with `Authorization: Bearer <token>`: 202 for a new event, 200 for one it has already ([ADR-0015](.docs/decisions/0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)). An event no route of the app takes, by its kind, its attributes or who may see it, is answered 422 with each of the app's routes `"standing": "passed"`, and announced nowhere; `herald announce --event` refuses it, and `herald doctor` names each kind `[kinds]` declares that no route takes ([ADR-0121](.docs/decisions/0121-an-app-s-event-no-route-takes-is-answered-422-each-route-standing-passed-and-doctor-names-a-declared-kind-no-route-takes.md)).- `herald server` takes it at `POST /api/projects/herald/events` with `Authorization: Bearer <token>`: 202 for a new event, 200 for one it has already ([ADR-0015](.docs/decisions/0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)). An event no route of the app takes, by its kind, its attributes or who may see it, is answered 422 with each of the app's routes `"standing": "passed"`, and announced nowhere; `herald announce --event` refuses it, and `herald doctor` names each kind `[kinds]` declares that no route takes ([ADR-0121](.docs/decisions/0121-an-app-s-event-no-route-takes-is-answered-422-each-route-standing-passed-and-doctor-names-a-declared-kind-no-route-takes.md)). `GET /api/projects/herald/events/7`, with the same token, answers where its announcement stands on each of the app's routes: `pending`, `announcing`, `announced`, or `stopped` with the steps that remain. The project and the id are each one path segment, percent-encoded, so an id such as `deploy/7` is read back at `/api/projects/herald/events/deploy%2F7`.
- A route with `mentions = { people = "on_call" }` mentions the person the event's text attribute `on_call` names, one of `[people]`, by their id on the route's destination: `[people.ada] chat = { discord = "1423456789012345678", mail = "ada@example.org" }` pings them on Discord, alone beside the route's roles, and mails them a message of their own on an email destination. An event naming no one, someone `[people]` does not name, or someone with no id on the destination is answered 422 and announced nowhere ([ADR-0115](.docs/decisions/0115-a-route-mentions-the-one-person-an-attribute-of-its-event-names-by-their-id-on-its-destination-and-an-event-naming-one-it-cannot-is-refused.md)).

### Commands in your channels

Members ask herald in the channel it announces in: `subscribe` and
`unsubscribe` to be mentioned when a project announces, `latest` for what it
announced last, and `changelog` for its notes. Each announcement can carry a
button that subscribes.

```toml
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.discord.interactions]
application = "1566100000000000000"
key = "<the application's public key>"

[[routes]]
id = "releases"
sources = ["herald"]
destination = "discord"
channel = "1566184281406177531"
template = "release"
subscribe = { role = "1566190000000000001" }
```

- Each destination takes its commands every way it offers, set by `via` ([ADR-0016](.docs/decisions/0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md)):
  - Discord: `http`, posted to `/interactions/discord`, or `gateway`, held by `herald server` or a Cloudflare Worker's Durable Object.
  - Slack: `http`, posted to `/interactions/<destination>`, or `socket`, Socket Mode held by `herald server` or a Cloudflare Worker's Durable Object.
  - Matrix: `appservice`, pushed to `/matrix/<destination>`, or `sync`, as the bot, held by `herald server` or a Cloudflare Worker's Durable Object.
  - Microsoft Teams: the bot's Bot Framework activities, posted to `/interactions/<destination>`.
- A gateway connects only under `discord.gg` and Socket Mode only under `slack.com`; a resume or Socket Mode address elsewhere is refused. `domains = ["proxy.example"]` in the interactions adds domains, such as a proxy's.
- `herald discord commands` registers the commands. `herald discord roles --guild <id>` lists a server's roles, and `--create <name>` makes an opt-in role. `herald slack manifest --url https://<your host>` prints the Slack app's manifest. `herald matrix registration --url https://<your host>` prints the homeserver's registration with two new tokens, once, as the application service `herald-<destination>`, held to the homeserver's rate limits unless `rate_limited = false` in the interactions.
- On Discord, subscribing gives the route's opt-in role, which the route mentions. On Slack, Matrix and Microsoft Teams, it keeps the member in the store, for a route with `mentions = { subscribers = true }`.
- A command names a project, or acts on the only one announced in its channel; Discord completes the names.
- Answers to `latest` and `changelog` are the asker's alone unless `replies = "public"` or the asker adds `share`. `commands`, `prereleases` and `template` set which commands are answered and what they show.
- `herald doctor --layer server` names a transport a layer cannot carry.

## Status

What is built on `main`, and the decision each part follows:

| Part | Decided in | Built |
|------|-----------|-------|
| The workspace, its layering and CI | [ADR-0001](.docs/decisions/0001-a-sans-io-core-behind-ports.md), [ADR-0008](.docs/decisions/0008-every-line-is-covered-and-no-mutant-survives.md) | yes |
| The core: events, routes, rendering, dialects, chunking, the never-twice plan | [ADR-0001](.docs/decisions/0001-a-sans-io-core-behind-ports.md) | yes |
| The ports, fakes and the conformance suites every store, keyring, database, key-value store and host passes | [ADR-0001](.docs/decisions/0001-a-sans-io-core-behind-ports.md), [ADR-0005](.docs/decisions/0005-an-announcement-is-sent-once-and-finished-if-interrupted.md) | yes |
| `herald.toml` and its JSON Schema | [ADR-0006](.docs/decisions/0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md) | yes |
| Sources: forges, registries, feeds, apps | [ADR-0003](.docs/decisions/0003-every-source-becomes-one-neutral-event.md) | forge releases from GitHub, GitLab and Forgejo, by their event and by polling; package versions from Packagist, crates.io, npm, Docker Hub and PyPI ([ADR-0123](.docs/decisions/0123-a-pypi-source-reads-a-project-s-versions-through-the-simple-api.md)), one package or every package of a namespace ([ADR-0039](.docs/decisions/0039-a-registry-source-takes-every-package-of-a-namespace.md)), a GitHub owner's container images ([ADR-0040](.docs/decisions/0040-a-ghcr-source-announces-an-owner-s-images-as-their-repositories-projects.md)), and RSS, Atom and JSON Feed entries, by polling; an app's events, through `herald announce --event` and `herald server` ([ADR-0015](.docs/decisions/0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)) |
| Destination: Discord | [ADR-0004](.docs/decisions/0004-each-destination-gets-its-own-dialect-limits-and-features.md), [ADR-0011](.docs/decisions/0011-markers-count-only-on-herald-s-own-posts-a-route-keeps-one-pin-and-a-lock-archives.md) | yes, against reference fixtures until recorded ones replace them |
| Inbound requests verified before they are parsed | [ADR-0007](.docs/decisions/0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md) | the signatures of GitHub, GitLab and Forgejo webhooks, Discord interactions and Slack requests, with the replay window, the Bot Framework token of a Teams activity, checked against its cloud's keys, and the homeserver token of a Matrix transaction, each webhook delivery admitted once ([ADR-0013](.docs/decisions/0013-a-webhook-delivery-is-admitted-once-released-when-it-fails-and-kept-for-a-week.md)), and an ActivityPub activity's HTTP signature and digest against its actor's key, read from a public address on the key's own origin, with the activity's actor held to that key's owner |
| Destinations: Matrix, Slack, Microsoft Teams, email, Fediverse | [ADR-0004](.docs/decisions/0004-each-destination-gets-its-own-dialect-limits-and-features.md), [ADR-0036](.docs/decisions/0036-a-route-announces-each-project-as-an-actor-of-its-own.md), [ADR-0093](.docs/decisions/0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md), [ADR-0094](.docs/decisions/0094-an-email-destination-writes-one-mime-message-and-sends-it-by-smtp-or-a-provider-s-api.md) | the Fediverse through the Mastodon client API, Matrix through the client-server API, Slack by bot token or incoming webhook, with subscribers mentioned, and Microsoft Teams by Workflows webhook or as a bot in the public, GCC High and DoD clouds, and email through an SMTP server over TLS or required STARTTLS, signed in with a password or an XOAUTH2 token, on every host that opens connections, Amazon SES's API in every region AWS lists, FIPS and dual-stack endpoints included, Mailgun, Gmail and Microsoft Graph, and Postmark and Resend, each against reference fixtures; the ActivityPub actor's signed deliveries of each Note to its followers' shared inboxes, each follow kept and answered with a signed `Accept` and each undo forgetting its follower, and its key loaded by every run and by `herald doctor`; `herald server` serving its inbox, its Notes and the actor and WebFinger documents ([ADR-0014](.docs/decisions/0014-herald-server-answers-first-and-works-after-on-one-task-within-limits.md)); a route announcing each project as an actor of its own, a departed repository's actor kept while followed and gone after |
| Commands: `subscribe`, `unsubscribe`, `latest` and `changelog`, the subscribe button, and the buttons that act on the forge: re-run, queue, dequeue, snooze and Review | [ADR-0004](.docs/decisions/0004-each-destination-gets-its-own-dialect-limits-and-features.md), [ADR-0016](.docs/decisions/0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md), [ADR-0093](.docs/decisions/0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md), [ADR-0098](.docs/decisions/0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md), [ADR-0105](.docs/decisions/0105-a-route-sets-how-a-press-is-confirmed-where-its-platform-has-no-confirm-dialog-and-the-lengths-a-snooze-offers.md) to [ADR-0111](.docs/decisions/0111-a-gitlab-source-approves-as-herald-s-bot-by-default-for-a-confirmed-press-by-a-person-holding-the-role.md) | on Discord over HTTP interactions and the gateway, on Slack over HTTP and Socket Mode, on Matrix through an application service and a sync, and on Microsoft Teams as a bot; each project's latest announcement kept by every store but markers; each press acting only as the person the operator names for the presser, signed in at the forge or, for Review on GitLab, through a stored token of theirs or as herald's bot |
| Stores: SQLite, Postgres, D1, a Durable Object, DynamoDB, Deno KV, Fastly KV, markers, git branch, Actions cache, repository variables | [ADR-0005](.docs/decisions/0005-an-announcement-is-sent-once-and-finished-if-interrupted.md), [ADR-0026](.docs/decisions/0026-a-store-s-write-attempts-lock-and-tombstone-are-settings.md), [ADR-0119](.docs/decisions/0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md) | yes |
| The CLI, `herald doctor` and the Action | [ADR-0002](.docs/decisions/0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md), [ADR-0009](.docs/decisions/0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md), [ADR-0136](.docs/decisions/0136-the-action-deploys-a-worker-or-a-deno-deploy-app-from-the-release-s-attested-archive-and-puts-herald-on-the-path.md) | `announce`, `poll`, `housekeep`, `server`, `lambda`, `health`, `doctor`, `status`, `store`, `preview`, `init`, `queue`, `rerun`, `merge-queue`, `setup`, `orphans`, `preset`, `peer`, `followers`, `withdraw`, `approve-token`, `activitypub`, `token`, `discord`, `slack`, `matrix`, `hooks` and `import`, and the Action, with its deploy of a Worker or a Deno Deploy app |
| Serverless drivers and the container | [ADR-0002](.docs/decisions/0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md), [ADR-0009](.docs/decisions/0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md), [ADR-0014](.docs/decisions/0014-herald-server-answers-first-and-works-after-on-one-task-within-limits.md), [ADR-0135](.docs/decisions/0135-herald-lambda-reads-its-secrets-from-the-one-secrets-manager-secret-its-template-names.md) | `herald server`, the container's command, `herald lambda`, Azure Functions' custom handler, the wasm module on Cloudflare Workers, Deno, Node and Bun, the `wasi:http` component on wasmtime, Spin and Fastly, and the image with its Compose, Kubernetes and Helm templates, each run in CI ([deploy](deploy/README.md)) |
| herald announcing its own releases | [ADR-0010](.docs/decisions/0010-herald-announces-itself-with-itself.md) | its own `herald.toml`, checked by `herald doctor` in CI, the release workflow's `announce` job, which runs herald's Action at the release's tag, the scheduled `housekeep` workflow, the hourly `herald-ci` workflow watching the repository with `.github/herald/ci.toml` and writing its static signed log to `nightworksio/herald-log`, and CI's job running the Action from each pull request's commit |

## How it is designed

The design is recorded as decisions in [`.docs/decisions`](.docs/decisions/README.md),
listed by number, title and status in
[their index](https://nightworksio.github.io/herald/decisions.html).
Start with [ADR-0001](.docs/decisions/0001-a-sans-io-core-behind-ports.md):
a sans-IO core behind ports, so the same code that decides what to post runs
on a GitHub runner, in a Worker and in a container.

The bar is high and checked by CI on every change: 100% line coverage, no
surviving mutant, fuzzing of every parser, clippy pedantic as errors, and
every action pinned by SHA
([ADR-0008](.docs/decisions/0008-every-line-is-covered-and-no-mutant-survives.md)).

## Security

Secrets are named in the config and never written in it, redacted in every
log, error and dry run, and every inbound request is verified before it is
parsed ([ADR-0007](.docs/decisions/0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md)).
[`.docs/security.md`](.docs/security.md) names every permission, host and
record herald uses, and `herald doctor --permissions` those a config needs,
with `--for actions` as a GitHub Actions job's `permissions:` block.
Report a vulnerability privately, as [SECURITY.md](SECURITY.md) says.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) says what a contribution needs and how to
check one locally; everyone here keeps the [code of conduct](CODE_OF_CONDUCT.md).

## Licence

herald is licensed under either of

- the [Apache License, Version 2.0](LICENSE-APACHE), or
- the [MIT licence](LICENSE-MIT),

at your option. Copyright NightWorksIO.

herald's builds also link crates of
[Lunarlight](https://github.com/nightworksio/lunarlight), under the Hippocratic
License 3.0 (`LicenseRef-Hippocratic-3.0`): `lunarlight-activitypub`,
`lunarlight-aws`, `lunarlight-aws-lambda`, `lunarlight-backoff`,
`lunarlight-bytes`, `lunarlight-calendar`, `lunarlight-cbor`, `lunarlight-chat`,
`lunarlight-ci`, `lunarlight-clock`, `lunarlight-codeowners`,
`lunarlight-crypto`, `lunarlight-crypto-native`, `lunarlight-crypto-rustcrypto`,
`lunarlight-crypto-webcrypto`, `lunarlight-csv`, `lunarlight-doctor`,
`lunarlight-egress`, `lunarlight-egress-reqwest`, `lunarlight-egress-spin`,
`lunarlight-egress-tokio`, `lunarlight-egress-workers`, `lunarlight-encoding`,
`lunarlight-feed`, `lunarlight-files`, `lunarlight-forge`, `lunarlight-gateway`,
`lunarlight-gitconfig`, `lunarlight-glob`, `lunarlight-http`,
`lunarlight-ident`, `lunarlight-idna`, `lunarlight-ip`, `lunarlight-json`,
`lunarlight-lines`, `lunarlight-llm`, `lunarlight-llm-spin`,
`lunarlight-llm-workers`, `lunarlight-lock`, `lunarlight-mail`,
`lunarlight-markdown`, `lunarlight-named`, `lunarlight-native`,
`lunarlight-oauth`, `lunarlight-oci`, `lunarlight-pace`, `lunarlight-port`,
`lunarlight-rand`, `lunarlight-redact`, `lunarlight-schema`,
`lunarlight-secret`, `lunarlight-shown`, `lunarlight-signature`,
`lunarlight-slack`, `lunarlight-socket`, `lunarlight-store`,
`lunarlight-store-d1`, `lunarlight-store-deno-kv`,
`lunarlight-store-durable-object`, `lunarlight-store-dynamodb`,
`lunarlight-store-fastly-kv`, `lunarlight-store-js`,
`lunarlight-store-postgres`, `lunarlight-store-postgres-dialect`,
`lunarlight-store-spin`, `lunarlight-store-sqlite`,
`lunarlight-store-sqlite-dialect`, `lunarlight-token`, `lunarlight-toml`,
`lunarlight-unicode`, `lunarlight-units`, `lunarlight-url`,
`lunarlight-version`, `lunarlight-webhook`, `lunarlight-xml` and
`lunarlight-yaml`. Each build links those its own crates use.

Unless you explicitly state otherwise, any contribution you intentionally
submit for inclusion in herald, as defined in the Apache-2.0 licence, is
dual-licensed as above, without any additional terms or conditions.

The logo and its generator are in [`.docs/brand`](.docs/brand).
