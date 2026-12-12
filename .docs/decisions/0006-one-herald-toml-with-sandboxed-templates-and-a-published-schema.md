# ADR-0006: One `herald.toml`, with sandboxed templates and a published JSON Schema, validated before anything posts

**Status:** Accepted; decision 1's one file extended with preset tables by [ADR-0092](0092-a-preset-is-shipped-or-local-toml-a-table-adopts-by-name-and-overrides-key-by-key.md); decision 4's values read from the environment and decision 7's routes kept off and values still to fill amended in place on 2026-12-05; decision 7's secrets each command reads amended in place on 2026-12-10; decision 7's doctor naming the key a stand-in holds amended in place on 2026-12-11
**Date:** 2026-10-31

## Context

The same config runs as an Action, on a serverless platform and in a
container (ADR-0002), so it cannot live in any one of them. It cannot be
workflow inputs, a Worker's environment or a database table. It has to be a
file in the repository, reviewable in a pull request.

A config mistake found at post time is found in public: a broken template
renders in the channel, or a title over Discord's limit is refused after the
crosspost of the previous step. Everything that can be checked without
sending must be checked before anything is sent.

Templates are code, and the data they render is not herald's. A release body
is written by whoever can publish a release, and a feed entry by whoever runs
the feed. The template engine must not give either of them a way out of the
template.

## Decision

1. **One file, `herald.toml`.** The CLI reads `--config`, or `herald.toml` in
   the working directory. A serverless driver reads it bundled at deploy
   time, and the container from a mounted path. The first user's config is
   the documented example:

   ```toml
   #:schema https://raw.githubusercontent.com/nightworksio/herald/main/herald.schema.json
   version = 1

   [store]
   kind = "git-branch"
   key = { secret = "HERALD_STORE_KEY" }

   [destinations.discord]
   kind = "discord"
   token = { secret = "HERALD_DISCORD_TOKEN" }

   [sources.php-mutation-gate]
   kind = "github"
   repository = "nightworksio/php-mutation-gate"

   [[routes]]
   id = "php-mutation-gate-releases"
   sources = ["php-mutation-gate"]
   kinds = ["release"]
   destination = "discord"
   channel = "1566184281406177531"
   template = "package-release"
   crosspost = true
   thread = { name = "{{ event.project }} {{ event.version }}", archive_after = "14d" }
   mentions = { roles = ["<the php-mutation-gate role's id>"] }

   [templates.package-release]
   title = "📦 {{ event.project }} {{ event.version }}{% if event.prerelease %} · pre-release{% endif %}"
   body = "{{ event.body }}"
   ```

   - `[store]` chooses one store and its options (ADR-0005).
   - `[destinations.*]` name the places herald posts to and their
     credentials.
   - `[sources.*]` name what herald listens to (ADR-0003).
   - `[[routes]]` connect them: an `id`, a filter over sources, kinds and
     pre-releases, a destination, a template, and the destination's own
     options.
   - `[templates.*]` hold the templates a route names.
   - `[apps.*]` hold the HTTP API's app tokens, by hash (ADR-0007).
   - `[schedule]` holds the cadence of polling and housekeeping where the
     driver keeps its own schedule.

2. **The config is typed, and each destination owns its route options.** The
   options a route may give depend on its destination's kind: `channel`,
   `crosspost` and `thread` for Discord, `room` for Matrix. Each destination
   crate defines its options type, and `herald-config` reads a route's
   options into the type its destination names (ADR-0001). An option the
   destination does not have is an error, not a silent no-op.

3. **Every error names the key and the fix.** An error gives the file, line
   and column, the key's path, what is wrong and what to write instead. For
   example: `herald.toml:17:15 routes[0].destination: no destination is named
   "announcements"; the destinations are "discord"`. Every error in the file
   is reported in one pass, not the first alone.

4. **A secret is a reference, never a value.** Where a credential is
   expected, the config takes `{ secret = "NAME" }`, which `Secrets` resolves
   at run time: the environment on a runner, the platform's secrets on a
   serverless platform, and a mounted file or the environment in a container.
   A plain string where a secret belongs is refused, with the fix in the
   message (ADR-0007).

   A value that is no secret may be read from the host's environment,
   written `{ env = "NAME" }`: a repository variable of Actions, a Worker's
   variable, or the environment of a process. `NAME` is letters, digits
   and `_`, not starting with a digit. `{ env = "NAME" }` is read wherever
   `herald.toml` writes text or one of a key's fixed words, but at a
   `kind`, a secret, a secret's name and a preset's `use`; a preset's own
   tables are read as they are written. The variable's value is read as
   text, and checked as the key checks any text:
   - a secret's key refuses it, saying that a secret is never read from a
     variable;
   - a variable the config names as a secret, `{ secret = "NAME" }`
     anywhere, is refused, so no secret is read into a value herald
     prints;
   - a variable not set, or empty, is a value still to fill (decision 7),
     standing in as `<NAME>`, and its line names the variable;
   - a mistake in the value says the variable it is read from.

   `herald doctor` notes each value read from a variable set, and
   `herald preview` names each value read, set or not, on standard error.
   `herald.schema.json` lets each such key take `{ env = "NAME" }`.

5. **The JSON Schema is generated from the types and published.**
   - **The schemas.** `herald.schema.json`, for the config, and
     `herald-event.schema.json`, for an app's event (ADR-0003), are generated
     from the Rust types with `schemars`.
   - **Where they live.** Both are committed at the repository's root and
     attached to every release. CI fails when regenerating either changes it.
   - **Editor support.** The `#:schema` line gives an editor completion and
     validation as the file is written.

6. **Templates are minijinja, rendered in a sandbox.**
   - **Where a template comes from.** It is inline in the config, or in a file
     beside it (`file = "templates/release.md.j2"`) that the driver reads at
     load. minijinja itself has no filesystem: an `include` names another
     template in the config, and nothing else.
   - **Limits.** Rendering runs on a fuel limit, a recursion limit and a cap
     on output size. A template that loops forever runs out of fuel and
     fails at load, when it is dry-rendered.
   - **Undefined values.** Undefined is semi-strict, so `{{ event.release_notes }}`
     is an error at load, not an empty string in the channel. An undefined
     value may be tested, as in `{% if event.links.changelog %}`, `is
     defined` or `not`, and given a `default`; used as a value anywhere
     else, printed, iterated, joined, filtered or read into, it is an error.
   - **The context.** The context holds `event`, `route` and `herald`, the
     running version. It holds no secret, no environment variable and no
     config value beyond the route's own id.
   - **Markdown out.** A template renders Markdown, which the render step
     converts to each destination's dialect (ADR-0004). Event text is escaped
     for that dialect, so a release body cannot write a mention or break out
     of a code block.

7. **The config is validated before anything posts.** Loading the config:
   - parses it and resolves every name: sources, destinations, templates and
     roles;
   - compiles every template;
   - dry-renders every template against sample events of every kind the route
     admits, a pre-release and a long body among them;
   - checks the parts with fixed limits against the destination's `Profile`:
     titles, thread names and Mastodon's character limit for a single post;
   - checks that every secret the run will need is named, and resolves each
     one before the first request. A run reads the secrets its own work
     needs and no other: one that announces reads each destination's
     credential and the marker key, one that polls each source's token
     besides, and one that serves every secret the config names. A command
     that reads its sources and announces nothing (`herald queue`,
     `herald rerun`, `herald approve-token` and `herald setup merge-queue`)
     reads each source's token, or the private key of the GitHub App it
     reads as, and each model's key. A command that reads or writes what
     herald keeps, and reads no source and announces nothing
     (`herald status`, its `--link` and `--new-key` among them,
     `herald peer log`, `herald peer add` and `herald orphans`), reads no
     secret beside its store's, and each destination's credential and the
     marker key besides where its store is herald's own posts.
     `herald doctor` names each secret the config names that is not set.

   `herald preview` renders a route's templates against a sample event, or an
   event file, and prints them as each destination would show them.

   A route saying `off = true` is loaded and checked as though it were on,
   `herald doctor` names it, and no run announces through it; it is on
   where `off` is absent. A board
   ([ADR-0056](0056-a-board-keeps-one-post-of-a-report-and-a-rule-nudges-each-pull-request-past-its-stages.md))
   and a merge queue
   ([ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md))
   take `off` alike.

   A value still to fill is written as a placeholder: a whole string of
   `<`, one or more characters none of which is `<`, `>` or a control
   character, and `>`, such as `channel = "<the releases channel's id>"`.
   A string holding one inside other text is no placeholder, and
   `[templates]` holds none. The config loads with its placeholders:
   - where the platform issues the key's value and herald checks its
     shape (a channel, room, role, user, application or server id, a
     public key, a client id, a workspace, tenant or organization id, an
     email address), the kind that checks the key gives a value of its
     shape, and the config is checked with that value in the
     placeholder's place: one value for each placeholder text, so the same
     placeholder stands in as the same value and two apart as two;
   - elsewhere the placeholder is read as it is written, and a key that
     checks its shape refuses it as it refuses any other text.

   Each placeholder is listed with its key and what holds it: a route, a
   board, a destination with every route to it, or else the config as a
   whole. `herald doctor` lists each as a value still to fill
   ([ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md)),
   and never tells a value standing in for one as the config's: where a
   note, gap or mistake would tell it, doctor names the key it stands in
   at, still to fill, such as
   `sources.sites.approve_sign_in.client_id, still to fill`.
   A run (announce, poll, housekeep, serve) leaves out each route, board
   and destination holding one, each route to such a destination and each
   report only those routes took, and warns of each; a placeholder the
   config as a whole holds stops the run before anything posts, naming
   each.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **YAML** | Its implicit typing turns `on` into a boolean and `1.10` into a number, and both are plausible values here: a source named `on`, a version `1.10`. TOML has neither surprise, and Rust's tooling for it keeps spans for the errors. |
| **Config as workflow inputs** | It would exist only on Actions, and the same project on a Worker would describe its routes again. |
| **Tera or Handlebars** | Tera has no fuel limit. Handlebars is logic-less to the point that a pre-release marker becomes a helper written in Rust. minijinja is sandboxed by design, has fuel, and is the Jinja dialect adopters already know. |
| **Secrets inline, with a warning** | A token committed once is leaked forever, however loud the warning was. A reference is the only form the config accepts. |
| **A hand-written schema** | It would drift from the types that read the config. Generated and checked in CI, the two cannot disagree. |

## Consequences

**A config review is a pull-request review.** The file, its templates and
its routes are in the repository, and doctor validates them in CI
(ADR-0010).

**Template mistakes fail at load.** A typo in a field name, an endless loop
or a title over a limit is reported before the first request, never in a
channel.

**An editor knows the config.** Completion and validation come from the
published schema.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): `herald-config` and the render step
- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): the event schema
- [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md): dialects, profiles and route options
- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): secrets and app tokens
- [ADR-0010](0010-herald-announces-itself-with-itself.md): herald's own `herald.toml`
