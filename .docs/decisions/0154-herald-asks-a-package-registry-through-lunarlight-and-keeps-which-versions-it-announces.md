# ADR-0154: herald asks a package registry through Lunarlight, and keeps which versions it announces

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-registry`; amends [ADR-0123](0123-a-pypi-source-reads-a-project-s-versions-through-the-simple-api.md) decisions 1 and 2
**Date:** 2026-12-28

## Context

A `packagist`, `crates-io`, `npm`, `docker-hub` or `pypi` source
([ADR-0003](0003-every-source-becomes-one-neutral-event.md)) reads one
package's versions, or every package of a namespace
([ADR-0039](0039-a-registry-source-takes-every-package-of-a-namespace.md)).
`lunarlight-registry` holds those registries' APIs as flows: a package's
versions read back to a moment, a namespace's listing, and the exchange of a
Docker Hub token. A flow says what to ask and reads the answer; it sends
nothing itself.

Read at Lunarlight `feb8b30e0`:

- A registry's page of versions holds at most 100.
- An API's base is a web address with no user, no query and no fragment, and
  a credential goes nowhere outside it.
- A Python index's page is read as JSON, or as the HTML of PEP 503, which
  gives no upload times.
- An error says what was wrong, with the status answered and what the
  registry said of it, anything that reads as a credential withheld.

## Decision

1. **The API is Lunarlight's.** `Api`, `Package`, `Versions` and `Namespace`
   take the place of herald's own requests, its readers of each registry's
   answers, its token exchange and its check of a package's name.
2. **What is announced, and when, stays herald's**: the newest `page`
   versions and each made at or after the poll before's mark (ADR-0128), each
   event's identity, `include` and `exclude`, the wait for a first version
   (ADR-0122), and what a cursor and a listing hold. Nothing kept in a store
   changes.
3. **A version is read back past the mark.** A flow stops at a page that
   reaches the moment it is given, and herald gives it the mark less a
   nanosecond, as a version made at the mark may be one the poll before did
   not read (ADR-0128 decision 2).
4. **Docker Hub's tags by name are read as one page**, as they are in no
   order a moment stops.
5. **Each failure is said in herald's words**, with what the registry said
   after them.
6. **A Packagist vendor's listing is sent no token**, wherever `listing_api`
   is, and a Docker Hub listing that does not say whether a repository is
   private is refused, as the repository may be.

## Differences

| What | Before | Now |
|------|--------|-----|
| `page` above 100 on crates.io and Docker Hub | asked for | refused at load |
| `api` or `listing_api` with a user, a query or a fragment | asked, the path written after it | refused at load |
| A package's or a namespace's name longer than 256 bytes | asked for | refused at load |
| A Python index's answer of a media type that is neither the Simple API's nor HTML, or `application/json` that is not the project's page | read as JSON | refused |
| A Python index that answers HTML, or JSON of version 1.0 | refused, naming the version | refused where it gives a version no upload time, and read where it gives one |
| A Python version of which some files give no upload time | the page refused | published at the earliest time given |
| A Python file whose `yanked` is `null` | taken as yanked | taken as not yanked |
| `Accept` on a Python index | the Simple API's JSON alone | its HTML forms after it, each less preferred |
| A version in a link | as written | percent-encoded: `0.9.1+zstd` as `0.9.1%2Bzstd` |
| A Packagist time written as a date, or without its zone | the version left out | read as UTC |
| npm's `time` naming no version with what is no time | the packument refused | passed over |
| Versions of one time | in the registry's order | the one written later first |
| A `304` to a request that carried no validator | nothing new | the poll fails with 304 |
| A listing that ends with fewer versions than the registry counts, before the mark | read whole | told as cut (ADR-0128 decision 8) |
| crates.io's `next_page` that is no query | the listing ended | the poll fails |
| A scope's listing that names `@scope/` with no package | the listing refused | the name left out |
| An answer that is not what the registry sends | the parser's detail | "the registry's answer is not what it should be" |
| A refusal the registry gives a reason for | its status | its status and the reason |
| A token no header carries, or a `username` with a `:` or a control character | sent, or refused by the client | refused before anything is asked |

## Alternatives

- **Keep herald's readers.** They are a second implementation of five
  registries' answers, beside one held to test vectors in each of its
  languages.
- **Clamp `page` to 100.** A source would read fewer versions than its config
  asks for, and nothing would say so.
- **Read a Python index's versions without their times.** herald would
  announce an old project's every version as new.

## Consequences

- `herald-sources-registry` reads no registry's answer itself; it keeps what
  each registry may be asked (ADR-0100), which its tests hold to what a source
  asks for.
- The rows above that refuse a config refuse it when herald starts, so a
  config that worked with one of them stops with the key to change.
