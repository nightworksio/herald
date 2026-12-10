# ADR-0095: Preview renders every kind as its destination sends it, reading nothing, and a gallery is generated from it

**Status:** Accepted; how the gallery shows herald's version extended by [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md); extended by [ADR-0114](0114-preview-checks-an-app-s-event-as-the-http-api-does-and-renders-it-on-each-of-the-app-s-routes-that-takes-it.md), under which `--app` reads an app's event; decision 3's shipped templates rendering a route that names none amended in place on 2026-12-05; decision 6's site holding the decisions' index, by [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decision 8, amended in place on 2026-12-10
**Date:** 2026-11-27

## Context

`herald preview` renders each route's templates as its destination would
show them, resolving no secret and sending nothing; the dialect and limits
come from the config and the markers are placeholders. It renders release
events alone: the config's release samples, or a release event given with
`--event` and `--from`. Its output is herald's neutral announcement (title,
thread, each part's body in the dialect), not the request a destination
sends. `herald announce --dry-run` prints every request a first
announcement sends, secrets redacted, but needs a real run event and reads
the secrets of what the run does. herald's docs are the repository's
Markdown; it has no website.

## Decision

1. **Every kind.** `--kind <kind>` renders a kind's samples; without it,
   every kind a route takes. `--event <file>` takes any payload a forge
   sends that a source maps, `-` reading stdin: each source of the config
   reads it as its webhook reads a delivery, and each route renders the
   event of a source it takes. `--event-name <name>` names the event as the
   forge's event header does (`pull_request`, `Merge Request Hook`), the
   forge's release event (`release`, GitLab's `Release Hook`) where absent;
   `--from` names the forge. Where no source maps the file, preview says
   what each source made of it, naming neither the path given, the name
   given nor anything the file holds. `--sample <name>` picks a shipped
   sample payload; `--report <name>` renders a report's template against a
   sample view built from fixtures. Each kind herald ships has samples
   written as its source or rule writes its events: a run's title names its
   workflow, how it ended and its branch, and its `workflow`, `conclusion`
   and `number` hold values a run carries; a pull request's title names its
   number and what it did. A kind a config declares has a sample of each of
   its attributes under a title naming the kind.
2. **Three formats.** `--format text` (the default, today's output);
   `wire`, the exact request body each destination's own request builder
   writes (Block Kit, embed, Matrix event, Adaptive Card, MIME message),
   each secret as `«secret:NAME»` and each URL as the configured base;
   for a route to one of herald's own ActivityPub actors, feeds or pushes
   to a peer, the document herald publishes (the actor's Note, the
   envelope) marked as served rather than sent, its proof and every
   signature left out and the key that makes them named alone;
   `json`, for tools and the gallery.
3. **No config needed.** `--destination <kind>` previews a sample against
   that kind's default profile: a destination of the kind reached the way
   its first run recommends (the ActivityPub actor, which has no first
   run, by its domain and key), each question answered by its default or
   its example, and a route of each kind herald announces naming that
   kind's template. A kind whose routes render no template (`herald`,
   `herald-push`) is not one it takes. herald ships one template for each kind
   it announces, named `herald:<kind>`, which `--destination` and the
   gallery render with, any route may name, and a
   `[templates."herald:<kind>"]` table replaces. A route that names no
   `template`, and no template for its destination's dialect in
   `templates`, renders each event with `herald:<kind>` of the event's
   kind; one taking a kind herald ships no template for does not load, and
   the error names each such kind.
4. **Preview reads nothing.** It resolves no secret and opens no
   connection on any path; a test runs it with ports that fail the test
   when called. Private repositories' events print as `(private)` unless
   `--private` or `[cli] private` (ADR-0080): each route the event
   reaches prints its name, its destination and `(private)` alone, in
   every format. Reading the forge stays with
   `announce --dry-run`.
5. **The gallery is generated.** For each destination, kind and sample,
   an entry shows the message as text, the destination's own format (the
   `wire` output) and a drawing of how it looks: an SVG approximation
   drawn from the wire output by herald's own code, holding no script, no
   remote resource and no font but the reader's. Each entry is generated
   by `cargo run -p herald-compose --example gallery`, into
   `.docs/gallery/`, through the renderers `herald preview` prints with,
   and a test fails where the committed pages differ from what it writes,
   as for the settings reference: the committed pages are the golden
   files. A block longer than 40 lines, or a line longer than 600
   characters, is cut before the word it would split, naming the
   `herald preview` command that prints it all.
6. **The gallery is published twice.** As the Markdown pages in the
   repository, and as a GitHub Pages site built from those same pages by a
   workflow: a build job on every pull request that touches them, and a
   deploy job on `main` through GitHub's own Pages actions, on each push
   to `main` that touches them and on a manual run of the workflow on
   `main`, with `pages: write` and `id-token: write` on that job alone,
   which runs only where the repository variable `HERALD_PAGES` is set,
   so `main` stays green until Pages is switched on. The site holds
   only generated pages and herald's own stylesheet: no script, no
   analytics, no third-party asset. Beside the gallery it holds the index
   of the decision records, `decisions.html` (ADR-0008 decision 8), which
   the site's front page links at its end, and the workflow builds and
   deploys on a change to the records as on one to the gallery's pages.

## Alternatives

| Option | Why not |
|--------|---------|
| **A new command beside preview** | Preview already renders as the destination would; a second command would render a second way. |
| **Screenshots from test workspaces** | Taken by hand, stale after any change. |
| **Text and platform format only** | A newcomer judging a chat wants to see the shape of the message. |
| **Markdown in the repository only** | A site is where a newcomer looks first. |
| **The site from its own sources** | Two sources would drift; the site is built from the tested pages. |

## Consequences

- Every kind can be seen before anything posts, on every destination.
- A change to a destination's output changes its golden files, its
  gallery entry and the site in one pull request.
- The site is served once the repository's Pages source is set to GitHub
  Actions and `HERALD_PAGES` is set, both repository settings, and the
  deploy job has run since: a manual run of the workflow on `main`
  deploys the committed pages at once.

## Related

- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the decisions' index on the site
- [ADR-0006](0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md): validated before anything posts
- [ADR-0045](0045-a-route-gathers-the-events-that-share-a-key-into-one-announcement.md): `herald preview --group`
- [ADR-0080](0080-a-poll-announces-a-milestone-overdue-by-its-own-clock-and-poll-and-announce-name-private-events-where-said-private.md): private events named "(private)"
- [ADR-0091](0091-herald-init-writes-a-first-config-and-its-workflow-and-posts-one-test-message.md): the test post previews first
- [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md): herald's version in the gallery
