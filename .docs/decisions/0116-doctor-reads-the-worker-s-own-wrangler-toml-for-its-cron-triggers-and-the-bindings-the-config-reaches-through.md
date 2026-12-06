# ADR-0116: Doctor reads the Worker's own wrangler.toml for its cron triggers and the bindings the config reaches through

**Status:** Accepted; extends [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md)
**Date:** 2026-12-05

## Context

On the worker layer, doctor says what asks the Worker for rounds and
holds `[schedule]` to it ([ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md)
describes each host once). It read that from the `wrangler.toml` herald
ships in `deploy/worker/`, while an operator deploys with a
`wrangler.toml` of their own: other crons, another D1 binding, no Durable
Object or no `[ai]` binding. Doctor then compared the config with a file
the Worker never ran, and an operator matched herald's shipped crons to
keep it quiet.

## Decision

1. **On the worker layer, doctor reads the Worker's own `wrangler.toml`**:
   the file `--wrangler <path>` names, or else `wrangler.toml` beside the
   config. Where neither is given and none stands beside the config, it
   reads the shipped file, as before, and notes that it did. A file
   `--wrangler` names that cannot be read, a file that is not TOML, or
   `--wrangler` on another layer stops doctor with exit 2.
2. **Rounds as its crons ask for them.** The cron `[vars]
   HERALD_HOUSEKEEP_CRON` names keeps house and every other cron polls, as
   the Worker's shim runs them. Doctor reads a period from a cron that runs
   every so many minutes, every so many hours or daily, evenly through the
   hour or the day, and otherwise names the cron; it holds `[schedule]` to
   a period it read. A `HERALD_HOUSEKEEP_CRON` no trigger runs is noted, as
   the Worker then never keeps house.
3. **Each binding the config reaches through that the file does not
   declare is noted:**
   - the D1 database a `d1` store reaches, by `[store] binding`, among
     `[[d1_databases]]`;
   - the Durable Object a `durable-object` store keeps records in, among
     `[[durable_objects.bindings]]` with `class_name = "HeraldObject"`;
   - the Durable Object holding sessions, by `HERALD_SESSIONS_BINDING` or
     `HERALD`, where a destination takes commands over a session;
   - each Workers AI model's binding, as `[ai] binding`
     ([ADR-0059](0059-a-model-is-asked-through-its-provider-s-own-api-or-the-binding-of-the-host-that-runs-it.md)).

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **`--wrangler` alone** | An operator keeping `herald.toml` beside `wrangler.toml`, as `deploy/README.md` lays a Worker out, would give the path on every run. |
| **The file beside the config alone** | A Worker deployed from another directory could not be checked. |
| **A gap for an undeclared binding** | A gap names a feature the layer cannot serve; the Worker can, once its file declares the binding. |

## Consequences

**Doctor checks the Worker the operator deploys**, its crons and bindings,
without network access or Cloudflare credentials.

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): doctor
- [ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md): each host described once
- [ADR-0059](0059-a-model-is-asked-through-its-provider-s-own-api-or-the-binding-of-the-host-that-runs-it.md): a model asked through a binding
