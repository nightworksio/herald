# ADR-0153: herald asks an OCI registry through Lunarlight, and keeps which tag it announces and when

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-oci`
**Date:** 2026-12-28

## Context

An `oci` source
([ADR-0042](0042-an-oci-source-announces-an-image-s-tags-on-any-registry.md))
and a repository that names its images
([ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md)) read a registry over
the OCI Distribution API. `lunarlight-oci` holds that API as flows: a
registry's challenge and token, the listing of tags and of a catalog,
manifests, and blobs with the redirects they answer. A flow says what to ask
and reads the answer; it sends nothing itself.

Read at Lunarlight `b39d2ac14`:

- What a manifest or a blob holds is checked against the digest it was asked
  for by. A digest is SHA-256 or SHA-512.
- A repository is written as the distribution specification writes one. A
  catalog passes over a name that is not, and says which.
- An error says what was wrong, with the status answered and the origin of
  the token service that answered it. It quotes nothing the registry wrote.

## Decision

1. **The API is Lunarlight's.** `Registry`, `Session`, `Tags`, `Fetch`,
   `Blob` and `Catalog` take the place of herald's own requests, challenges
   and readers of a manifest, a listing and a token.
2. **What is announced, and when, stays herald's**: the tags that move, the
   walk from a tag to its creation time and the times believed (ADR-0042
   decisions 2, 5 and 6), each event's identity, and what a cursor holds.
   Nothing kept in a store changes.
3. **herald sends each request a flow asks for**, and remembers whom it went
   to, so a failure names the key of the source's table to look at:
   `registry`, `auth` or `blobs`. Each failure is said in herald's words.
4. **A registry is asked as before**: a token of the scope its challenge
   names alone, a `401` with no challenge and a `403` to a request sent with
   a token taken as answers, each listing paged by its last entry, a
   manifest read without its `schemaVersion`, and every listing, manifest
   and config read up to `parse`.
5. **`herald doctor --online` names what a catalog left out.** A repository
   whose name no registry takes is not polled, and is not passed over in
   silence.

## Differences

| What | Before | Now |
|------|--------|-----|
| A `repository`, or a forge's `packages` name, with an upper-case letter, or with separators that open, close or follow one another, such as `a..b` | asked for | refused at load |
| Such a name in a catalog | an upper-case one polled, another refused the listing | left out, and named by `herald doctor --online` |
| `registry` with a query or a fragment | `/v2/` was written after it | refused at load |
| A `username` with a `:` or a control character | sent, and read as another account | refused at load |
| A token with a control character | sent | refused before anything is asked, at `token` |
| A manifest or a config whose bytes have another digest than they were asked for by | read | refused |
| A digest that is neither SHA-256 nor SHA-512 | asked for | not followed |
| A manifest of a media type that is neither OCI's nor Docker's second schema, or with a config or a layer that names no media type or size | read | refused |
| An index's entry that names no media type or size | read | passed over for the next |
| An index's entry whose architecture is `unknown` | taken as an image | not taken as one |
| A manifest that names an annotation twice | the last taken | refused |
| A blob's redirect | followed once, and only to a whole address or a path | followed up to five times among the registry and `blobs`, and read against where it was answered |
| Several challenges in one answer | the first read | the `Bearer` one answered, else the `Basic` one |
| A tag named twice in one page | announced once | refused, as across pages |
| A tag or a repository named twice, or a tag that is none | the refusal quoted it | the refusal quotes nothing |
| An answer that is not the JSON it should be | the parser's detail | "the registry's answer is not the JSON it should be" |
| A token service on the registry's own origin that does not answer | named at `auth` | named at `registry` |
| The doctor's request for a repository's first tag | sent no `Accept` | sends `Accept: application/json` |

## Alternatives

- **Keep herald's client.** It is a second reader of a protocol that carries
  credentials between origins, beside one that is held to test vectors in
  each of its languages.
- **Send the flows through Lunarlight's own runner.** Its errors do not say
  who did not answer, so an unreachable token service or blob host would be
  told as an unreachable registry.
- **Refuse a catalog that holds one name no registry takes.** One
  repository's name would stop the announcements of every other.

## Consequences

- `herald-wire`'s `oci` module holds no request path, challenge or token
  reader of its own.
- A test's registry serves content by its true digest, as made-up digests
  are refused.
- The rows above that refuse a config refuse it when herald starts, so a
  config that worked with one of them stops with the key to change.
