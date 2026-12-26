# ADR-0149: herald asks a forge's REST API through Lunarlight's forge client, in herald's own words

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-forge`; narrows [ADR-0041](0041-an-owner-learns-of-its-repositories-by-push-and-reads-as-a-github-app.md) decision 3's `api`
**Date:** 2026-12-26

## Context

ADR-0146 has herald take Lunarlight's components and keep only its product
logic. `lunarlight-forge` holds the REST APIs of GitHub, GitLab and
Forgejo as requests and answers: where each forge's API is, a GitHub App's
JWT, its installation and its installation tokens.

Read at Lunarlight `ebc0f0bf6`:

- `Api::at` refuses plain `http`, which herald's config takes for a forge
  on a private network; `Api::at_allowing_http` takes it.
- An API's address with an upper-case scheme, a login, a query or a
  fragment is refused by both, as is a host written past ASCII.
- An answer that does not parse is refused without the parser's detail.
- An installation's `account` is read only with a `login`. GitHub answers
  an enterprise's installation with an `account` that has none.

## Decision

1. **Hosts, public APIs and GraphQL endpoints are Lunarlight's.** Which
   forge a web host is, where its API answers, whether an API is a GitHub
   Enterprise Server's, and the GraphQL endpoint beside a REST API are
   `lunarlight-forge`'s and `lunarlight-http`'s. herald's `Forge` stays: it
   carries the config's names and herald's texts.
2. **App tokens are Lunarlight's flows.** The JWT an App asserts itself
   with, the lookup of its installation, the mint, narrowed or whole, and
   the revocation go through `App` and `Api`. Which permissions herald asks
   for, and how it keeps, seals and scrubs a token, stay herald's.
3. **Every request is herald's.** An `Api` is made by
   `Api::at_allowing_http` of the address as WHATWG writes it, says it is
   sent by herald's `User-Agent`, and reads as much as herald parses.
4. **A refusal is said in herald's words.** A status, an answer too long
   and a request nothing answered read as they do for every other source.
   An answer that is not readable JSON is refused as "the forge's answer is
   not the JSON it should be", without the parser's detail. Decided by the
   owner on 2026-12-26.
5. **An `api` no token can be minted at is refused at load.** The `api` of
   a GitHub App, of a forge source, of a `ghcr` source and of a store kept
   on a forge is a web address whose scheme is lowercase and that names no
   user, no query and no fragment; any other is refused as "is not a web
   address". Decided by the owner on 2026-12-26.
   A refusal of any address the config gives quotes it only where it holds
   no `@`, `?` or `#`: beside one of those a password or a token may be
   written, and a refusal is printed in a run's log.
6. **A narrowed token names its repository exactly.** Lunarlight's
   `InstallationToken::within` sets the case of a repository's name aside;
   herald also holds the one repository GitHub's answer names to the name
   it asked for, case and all, and revokes the token where they differ.
7. **The App of an installation named by its id is read by herald.** Where
   the config fixes `installation = <id>`, herald reads the `app_id` of
   GitHub's answer itself, and nothing of its `account`, so an
   enterprise's installation is read as any other. Lunarlight owes reading
   an `account` without a `login`.

## Differences

| What | Before | Now |
|------|--------|-----|
| An App's installation or token answered as JSON that does not parse | the parser's detail, "missing field `id` at line 1 column 2" | "the forge's answer is not the JSON it should be" |
| `api = "HTTPS://ghe.example/api/v3"`, or one naming a user, a query or a fragment | loaded | refused at load |
| A refused address of the config that holds an `@`, a `?` or a `#` | quoted in the refusal | "an address kept back, as it may hold a password or a token," |
| An App's `api` ending in `/` | asked at `//app/installations` | asked at `/app/installations` |
| A narrowed token's `repositories` without an `id` or a `full_name`, an id past 2^53 - 1, or a permission whose level is no text | read | refused as not the JSON it should be |
| A minted token that is empty, or that a header cannot carry | failed at its first use | refused, "the forge answered with no token a header can carry" |
| `installation = <id>` past 2^53 - 1 | asked, and answered `404` | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| Whether a GitHub API is a GitHub Enterprise Server's, as a merge queue and `herald init` ask | its path ends in `/v3` | its origin is neither github.com's nor a GHE.com tenant's |

GitHub's documented answers hold every field the fifth row names. A token
kept in the store is read, sealed and named as before.

## Alternatives

- **herald reads each answer itself beside Lunarlight's flow**, to keep the
  parser's detail. It keeps the types the move removes, for a detail
  GitHub's own answers never cause. Rejected by the owner on 2026-12-26.
- **An odd `api` refused when a token is minted.** A run then fails at a
  round for what the config says at load. Rejected by the owner on
  2026-12-26.
- **herald's own reading of a token's answer, and its own `/v3` rule**,
  beside Lunarlight's, so that the fifth to eighth rows of the table keep
  what they were. Rejected by the owner on 2026-12-26.
- **Lunarlight's own sentences.** They are worded for every consumer, and
  quote what the forge said, which herald's refusals do not.

## Consequences

- `herald-wire` and `herald-sources-forge` name `lunarlight-forge`, and
  `herald-arch` allows it to the kits and the sources.
- herald holds no JWT header, claims or installation answer of its own but
  the `app_id` of decision 7.
