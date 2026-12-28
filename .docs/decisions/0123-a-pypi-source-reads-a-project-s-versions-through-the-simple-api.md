# ADR-0123: A PyPI source reads a project's versions through the Simple API

**Status:** Accepted; decisions 1 and 2 amended by [ADR-0154](0154-herald-asks-a-package-registry-through-lunarlight-and-keeps-which-versions-it-announces.md)
**Date:** 2026-12-05

## Context

herald announces package versions from Packagist, crates.io, npm and
Docker Hub (ADR-0003), and none from Python's index. PyPI serves each
project two ways. The JSON API, `GET /pypi/<name>/json`, is Warehouse's
own and names each release's files with their upload times. The Simple
repository API, `GET /simple/<name>/` asked with `Accept:
application/vnd.pypi.simple.v1+json`, is the standard every Python index
serves (PEP 503, PEP 691); from version 1.1 its JSON names the project's
`versions` and each file's `upload-time` and `yanked` (PEP 700, PEP 592).
On 2026-12-05 PyPI answered `boto3`'s simple page in 2.26 MB and its JSON
API page in 3.36 MB, sent an `ETag` and answered 304 to `If-None-Match`,
and answered 404 to an unknown project on both. A project is named by its
normalised name (PEP 503), and PEP 440 writes a pre-release as `1.0rc1`,
which the semver test herald uses elsewhere does not recognise.

## Decision

1. **`kind = "pypi"`** names one project by `package` and reads its page
   of the Simple API at `api`, the index's Simple API base,
   `https://pypi.org/simple` where absent, asked for the JSON form before
   the HTML ones. An answer of another major version fails the poll, as does
   one that gives a version no upload time, which the HTML forms and version
   1.0 do not.
2. **A version is published when its first file not yanked was
   uploaded.** A file is of the longest listed version its name holds
   after a `-`; a version whose every file is yanked, or that has none, is
   not announced, and a version none of whose files not yanked gives an
   `upload-time` fails the poll.
3. **Identity and dedupe.** An event takes the identity
   `pypi/<normalised name>/<version>`, so two sources writing one project
   differently announce it once, and the project as `package` writes it. A
   version is a pre-release where PEP 440 writes one: a pre-release or
   development segment.
4. **A private index.** `token` with `username` is sent as HTTP Basic,
   as private indexes take it; either without the other is refused. As on
   every registry naming one package, the source's events are public.
5. **No namespace.** PyPI lists no namespace of projects; a pypi source
   refuses every key that names or chooses among one.
6. **The rest is as every registry source has it**: `unpublished`
   (ADR-0122), `backfill`, `page`, `remembered`, `parse` ("32MiB" where
   absent), conditional requests, and `herald doctor --online` reading the
   project once.

## Alternatives

| Option | Why not |
|--------|---------|
| **The JSON API** | It is Warehouse's alone; a private index serves the Simple API. |
| **A `feed` source over PyPI's RSS of a project's releases** | It names no yanked version and serves pypi.org alone. |
| **Parsing each file name by the wheel and sdist rules** | An old sdist's name may hold `-` in its project's part; the versions the page lists settle which part is the version. |

## Consequences

| Threat | What holds |
|--------|------------|
| An index that names no upload times | The poll fails, naming PEP 700, rather than announce versions at a time herald made up |
| A yanked release | It is not announced; one yanked after it was announced stays announced |
| A pre-release written as PEP 440 writes one | It is told as a pre-release, so a route's `prereleases` decides it |

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): registry sources
- [ADR-0039](0039-a-registry-source-takes-every-package-of-a-namespace.md): namespaces, which PyPI has none of
- [ADR-0100](0100-a-generated-page-names-every-permission-host-and-record-herald-uses-and-doctor-names-this-config-s.md): the permissions page, which names the source's calls
- [ADR-0122](0122-a-registry-source-may-wait-for-its-package-s-first-version-within-a-window.md): `unpublished`
