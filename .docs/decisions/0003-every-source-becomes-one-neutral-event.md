# ADR-0003: Every source becomes one neutral event, parsed without I/O

**Status:** Accepted; the `kind`, `version` and `prerelease` fields superseded by [ADR-0018](0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md), under which a kind is data and an event carries its kind's attributes; the registry and forge host in an identity extended by [ADR-0023](0023-urls-are-read-one-way-in-the-core-text-is-escaped-one-way-and-a-registry-names-its-events-by-its-kind.md); a forge source that names an owner extended by [ADR-0029](0029-an-owner-source-polls-each-repository-it-takes-on-its-own.md); a forge source's tags and its pre-release rule extended by [ADR-0031](0031-a-source-announces-releases-tags-or-both-and-tells-a-pre-release-by-its-own-rule.md); decision 4 extended by [ADR-0127](0127-a-signal-a-source-takes-later-is-first-polled-as-a-new-source-is.md), under which a signal a source takes later is first polled as a new source is; `page` extended by [ADR-0128](0128-a-poll-reads-a-listing-back-until-it-reaches-what-the-poll-before-read.md), under which a poll reads a listing back until it reaches what the poll before read; a route's `versions` taking a regular expression and `not` amended in place on 2026-12-05; a forge source's deployments extended by [ADR-0130](0130-a-forge-source-announces-its-deployments-in-one-vocabulary-each-state-ending-in-a-post-or-editing-one.md); feed entries read from JSON Feed too and an entry's HTML read within bounds, amended in place on 2026-12-11 by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md); a feed entry's identity naming its feed by its host and a digest of its URL, and what a feed whose URL a secret holds shows of its entries, amended in place on 2026-12-13
**Date:** 2026-10-31

## Context

herald announces four families of things:

- **forge releases** on GitHub, GitLab and Forgejo or Gitea;
- **package versions** on Packagist, crates.io, npm and Docker Hub;
- **feed entries** from RSS, Atom and JSON Feed;
- **anything an app says**, through the CLI or the HTTP API.

Each family arrives in its own shape: a webhook payload, a CI's event file, a
registry's JSON, or a feed's XML. Routes, templates and the never-twice key
must not care which shape an announcement came from. A template written for a
GitHub release should render a Forgejo release unchanged.

## Decision

1. **Every source produces an `Event`, and nothing else reaches the core.**
   An `Event` carries:

   | Field | Holds |
   |-------|-------|
   | `identity` | What makes this event this event, stable across reruns and polls (decision 3) |
   | `kind` | `release`, `package-version`, `feed-entry` or `message` |
   | `project` | The project's name, as the route and the template read it |
   | `version` | The version, where the kind has one |
   | `title` | A one-line title |
   | `body` | Markdown, converted from the source's own format |
   | `links` | Named links: the release page, the changelog, the comparison, the download |
   | `prerelease` | Whether this is a pre-release, read from the source's own flag or the version's pre-release part |
   | `occurred` | When it happened, as the source says |

2. **One crate per family, each a pure parser.**
   - **`herald-sources-forge`** parses each forge's release webhook, each CI's
     own event, and each forge's releases API:
     - GitHub's `release` event and GitHub Actions' event file;
     - GitLab's release hook and a GitLab CI tag pipeline;
     - Forgejo's and Gitea's `release` event and Forgejo Actions' event file.

     A release event announces a published release only: GitHub's and
     Forgejo's `published`, and GitLab's `create`. A draft never announces,
     nor does a release GitLab's API calls upcoming.
   - **`herald-sources-registry`** parses Packagist's `p2` metadata, crates.io's
     versions API, the npm registry's packument, and Docker Hub's tags API.
     A poll reads a package's 30 newest versions. A yanked crate and an
     unpublished npm version are not versions. A route's `versions` takes only
     the versions it matches whole, so a Docker Hub tag that moves, such as
     `latest`, stays quiet; doctor notes a route that takes Docker Hub tags
     without one. It is a glob, such as `"*.*.*"`, or a table of `glob` or
     `regex`, a regular expression, beside `not`, written as `versions` is
     and holding no `not` of its own, which leaves out what it matches
     whatever the rest takes, so `{ glob = "*.*.*", not = "*-*" }` leaves out
     variant tags such as `2.8.4-alpine`. Each regular expression compiles,
     within 64 KiB, as the config loads, and a route whose `versions` names
     nothing, gives `glob` beside `regex`, or nests a `not` does not load.
   - **`herald-sources-feed`** parses RSS 2.0, RSS 1.0, Atom 1.0 and JSON
     Feed 1.1. An entry's HTML is converted to Markdown: paragraphs,
     headings, emphasis, code, lists, quotes and links to the web or mail
     are kept, scripts, styles and every other element are dropped with what
     they hold, and its text is escaped so that nothing in it reads as
     markup. An entry whose HTML is longer than the feed's parse bound or
     nests more than 128 deep shows as its text on one line. An entry
     that gives no time of its own takes the time of the answer, and its
     link is the event's `entry` link.
   - **`herald-sources-app`** parses herald's own event JSON, published as a
     JSON Schema beside the config's (ADR-0006). The CLI reads it from a file
     or standard input, and the HTTP API from a request body.

   Where a source must ask the outside world, as polling must, it returns the
   description of the request. The flow sends that request through `Http`, and
   the source parses the response it is handed back (ADR-0001). Every request
   carries a `User-Agent` naming herald, its version and its repository, as
   crates.io requires.

3. **Identity is stable under the renames that happen.**

   | Source | Identity |
   |--------|----------|
   | GitHub, GitLab, Forgejo | the forge's host, the repository's numeric id, and the tag |
   | Packagist, crates.io, npm | the registry, the package, and the version |
   | Docker Hub | the repository and the tag |
   | RSS, Atom, JSON Feed | the feed's host and a digest of its URL, and the entry's `guid` or `id`. Without either, its link. Without a link, a digest of its title and date. For a feed whose URL a secret holds, a digest of that entry part |
   | An app | the app's name, from its token or the CLI's config, and the `id` the app gives |

   A repository renamed on its forge keeps its numeric id, so its earlier
   releases are not announced again.

   No feed identity holds its feed's URL, so a token the URL carries is
   in no cursor, ledger or record. A feed whose URL a secret holds looks
   for each part of it in what its entries show: the URL as written and as
   WHATWG writes it; each query value, each query name with no value, its
   user, its password and its fragment, whatever their length; each other
   query name of at least 8 bytes; and of its path, as `guard_path` says,
   true where absent: the path, and each segment and each part of a
   segment up to one of its dots, of at least 8 bytes; or with `guard_path
   = false`, which says the path is only the feed's address, only such a
   part that looks like a token, of at least 8 bytes holding a letter and
   a digit or of at least 20. Each is looked for as written and decoded, in
   any case, anywhere in a link, the feed's or an entry's title, or a
   body, raw or percent-decoded, by Lunarlight's redaction `Gate`. A link
   holding one shows its origin alone, or nothing where that holds one
   too; a title or body holding one is not shown, a feed's title giving
   way to its host. A URL whose query value, valueless name, user,
   password or fragment is shorter than 8 bytes, which a text holds by
   chance as often as by a leak, shows every link as its origin alone, or
   nothing where the origin holds a part, and no title or body. A secret
   in the path is told only where it is at least 8 bytes long. A
   repository's feed shares its path with every entry it links, as
   GitLab's `/gitlab-org/gitlab-runner.atom` links
   `/gitlab-org/gitlab-runner/-/merge_requests/…`, so one authenticated by
   GitLab's `?feed_token=` or GitHub's `?token=` sets `guard_path = false`
   to keep its titles and links; a repository or user named like a token,
   such as `project2024`, still shows no title, body or whole link. `herald
   doctor --online` notes a secret feed whose URL carries a query value of
   at least 8 bytes and leaves `guard_path` unset.

4. **Polling remembers what it has seen, and starts quiet.** Each polled
   source keeps a `Cursor` in the store: the newest identities seen, and the
   validators the server returned (`ETag`, `Last-Modified`). Each request is
   conditional, so an unchanged source costs one `304`. The first poll of a
   new source records what is there and announces nothing, so adding a feed
   with ten years of entries does not post ten years of entries. `backfill =
   N` on the source announces its newest *N* on that first poll instead.

5. **How each family reaches herald, by layer** (ADR-0002):
   - **Forge releases.** On Actions, `herald announce --from github` reads the
     run's event, as does `--from forgejo` on Forgejo Actions. On a GitLab CI
     tag pipeline, `--from gitlab` asks the releases API for the pipeline's
     tag with the job's token, and names the project from the pipeline's
     variables. At layer two and up, a verified webhook reaches the
     endpoint (ADR-0007). At every layer, a scheduled poll of the releases
     API reaches repositories that are not the workflow's own.
   - **Registries and feeds** are polled on a schedule at every layer.
   - **An app** announces with `herald announce --event` at every layer, and
     through the HTTP API at layer two and up.

6. **Parsers are bounded and refuse what they cannot read.** Each parser caps
   the size it reads, and herald reads no response body past 32 MiB. The XML
   parser expands no entity it does not know, and keeps an unknown reference
   as text.
   Malformed input becomes an error naming the source and the field, never a
   panic. Every parser is fuzzed (ADR-0008).

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Templates written against each source's payload** | Every template would have to know whether it was reading a GitHub or a GitLab payload, and a route could not take two sources. |
| **One crate per source** (a crate for GitHub, another for GitLab) | Within a family the parsers share most of their shape: three forges' releases and four registries' version lists. Splitting them would repeat that shared part, or move it into the core, where it does not belong. |
| **Identity by repository name** | A rename on the forge would make every earlier release new again, and a poll would announce them all. |
| **Announce everything on the first poll** | Adding a source would flood the channel with its history. Starting quiet, with an explicit `backfill`, makes the flood opt-in. |
| **Registry webhooks** | Docker Hub's are unsigned, and Packagist, crates.io and npm offer none to third parties. A conditional poll costs one `304` when nothing changed, and works at every layer. |

## Consequences

**A route can take several sources.** "Every release of these three
repositories, on any forge" is one route with one template.

**Adding a source is a parser and its fixtures.** The core, the routes and
the destinations do not change.

**The parsers are the inbound attack surface, and they hold no I/O.** That
makes them the code fuzzing reaches best.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): sources as pure parsers
- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the key built from the identity
- [ADR-0006](0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md): the event schema and what templates read
- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): verifying webhooks before parsing them
- [ADR-0023](0023-urls-are-read-one-way-in-the-core-text-is-escaped-one-way-and-a-registry-names-its-events-by-its-kind.md): the registry and forge host in an identity, extended
