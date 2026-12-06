# ADR-0132: herald serves no Vercel or Netlify function, and a release ships no archive for either

**Status:** Accepted; amends [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decisions 3 and 7, [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md)'s wasm build, [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md) decision 2 and [ADR-0094](0094-an-email-destination-writes-one-mime-message-and-sends-it-by-smtp-or-a-provider-s-api.md) decision 6
**Date:** 2026-12-06

## Context

The wasm module runs behind a shim per JavaScript host (ADR-0017), and a
release attaches one archive per platform (ADR-0009), Vercel's and
Netlify's among them. Deployed as shipped, neither runs:

- `herald-wasm-vercel.tar.gz`'s `vercel/api/herald.mjs` imports
  `@vercel/functions`, and the archive holds no `package.json`, so Vercel
  installs nothing for it. With `vercel/` as the project's root,
  `vercel.json`'s `includeFiles` `pkg/**` names `vercel/pkg`, while the
  archive keeps `pkg/` beside `vercel/`. Vercel's Hobby plan refuses the
  five-minute and hourly crons `vercel.json` sets.
- `herald-wasm-netlify.tar.gz`'s `netlify.toml` resolves `included_files`
  and its functions directory from `netlify/`, while `pkg/` and `host.mjs`
  lie one level up.

Each platform would need an archive laid out for it alone, with a
`package.json` pinning the platform's package and its own copy of `pkg/` and
the shared modules, and a check against the live platform on every release.
Node and Deno, which run the same module, already serve what both platforms
offered herald: Postgres, outbound connections and every HTTP store.

## Decision

1. **herald runs on no Vercel or Netlify function.** `deploy/` holds no shim
   for either, and `Hosting` names neither, so `herald doctor --layer` and
   `herald init --host` refuse `vercel` and `netlify`, naming the hosts
   herald runs on.
2. **A release attaches no `herald-wasm-vercel.tar.gz` or
   `herald-wasm-netlify.tar.gz`.** The module's archives are Deno's and the
   Worker's (ADR-0131).
3. **CI starts neither entry point.** Coverage excludes the serverless entry
   points of the Worker, the Lambda and Deno alone, and the smoke tests run
   those (ADR-0008 decisions 3 and 7).
4. **SMTP is offered on the hosts that remain** (ADR-0094 decision 6):
   doctor names port 25 as blocked on Workers, Lambda and Azure, and a port
   rule as not documented on Deno Deploy.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **An archive per platform that deploys as shipped** | Two more layouts, each with its own `package.json`, copies of the shared modules and a live check per release, for hosts whose stores and connections Node and Deno already serve. |
| **Document the steps that make the archives deploy** | The operator rearranges files by hand, and the attestation then covers a layout no one deploys. |

## Consequences

- An operator on Vercel or Netlify moves herald to another host, such as
  Node behind `deploy/node/` or Deno Deploy behind `deploy/deno/`.
- Two fewer release files, each with its SBOMs and attestations.

## Related

- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the coverage gate's exclusions and the smoke tests
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the wasm build and its archives
- [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md): the hosts the wasm module runs on
- [ADR-0094](0094-an-email-destination-writes-one-mime-message-and-sends-it-by-smtp-or-a-provider-s-api.md): SMTP per host
- [ADR-0131](0131-a-release-ships-the-worker-s-archive-and-one-archive-of-it-built-with-the-models-feature.md): the Worker's archives
