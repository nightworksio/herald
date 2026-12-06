# Presets: tables herald writes for a config

A `[presets.<name>]` table adopts a preset: tables herald writes for it as
the config loads, each named `<name>-` and then as the preset names it
([ADR-0092](decisions/0092-a-preset-is-shipped-or-local-toml-a-table-adopts-by-name-and-overrides-key-by-key.md)).
The table gives the preset's parameters and any key a table it writes
takes: a key the preset writes is overridden, and another lands in the
tables whose section takes it, so a merge queue preset takes `updated`,
`wait`, `may_fail` or `vouches`, and a route's destination kind's options,
such as `channel`, land in its routes. A key the tables of two of its
sections take and none writes, such as `release` of a view and of a rule,
is refused; `herald preset eject` writes the tables out to give it in the
one meant. A key no table it writes takes is refused:

```toml
[presets.releases]
use = "herald:announce-releases"
destination = "discord"
sources = ["herald"]
channel = "1566184281406177531"
prereleases = "exclude"
```

herald ships four:

| Preset | What it writes |
|--------|----------------|
| `herald:announce-releases` | a route announcing each release of its sources, and its template |
| `herald:review-reminders` | a view of the open pull requests waiting on review, a rule nudging each past `2d` and `7d` at 09:00 UTC on weekdays, and a route of its nudges |
| `herald:merge-queue-small-team` | a [merge queue](merging.md) on one branch, entered by the label `herald:merge`, run by herald's own serial queue, which works on every forge and plan, and merging by squash |
| `herald:security-alerts-private` | a route of its sources' [alerts](alerts.md) to a place it states is private, `private = true`, and its template |

The [settings reference](settings.md#shipped-presets) lists each one's
parameters, the sections whose keys it takes besides, each destination
kind's route options for a preset writing a route, and the tables it
writes. `herald preset show <name>`
prints the tables a preset writes, and `herald preset eject <name>` writes
them into `herald.toml` in place of the `[presets.<name>]` table.

## Local presets

A local preset is a file inside `herald.toml`'s directory,
`use = "./presets/team.toml"`, reached through no link that leads outside
it. It declares `version = 1`, writes `routes`, `templates`, `views`,
`reports` and `rules` only, names no secret, and writes only the keys that
pick and shape what herald announces: a route's `id`, `sources`, `kinds`,
`prereleases`, `versions`, `match`, `area_paths`, `template`, `templates`,
`group`, `quiet`, `thread`, `pin`, `edits`, `withdraw`, `late_release`
and `mentions` and the route options its destination kind lists for a local
preset, such as `channel` or `room` (not Discord's `viewers`, and none
that says where a post goes on a route its adopting table states is
`private`, `vouch_unchecked` or seen by `viewers`, and quiet hours that take a
kind out of `urgent`: they keep urgent each kind the destination's quiet
hours do, or `alert` where it keeps none); a template's `title` and `body`; and of
views, reports and rules what they read and when. Every other key is
refused with why: which destination a route posts to, whether it posts at
all (`off`), what herald trusts of its place, acting on the forge, a view's overviews and models and a
rule's re-runs come from the adopting table. Only herald's native binary reads one.

A mistake in a preset's tables is told at the line of the table that
adopts it, and a local preset's with its own file, line and column.
