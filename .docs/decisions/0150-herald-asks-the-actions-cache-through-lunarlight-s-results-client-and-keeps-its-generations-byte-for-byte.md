# ADR-0150: herald asks the Actions cache through Lunarlight's results client, and keeps its generations byte for byte

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-ci`'s results service
**Date:** 2026-12-26

## Context

The `actions-cache` store of
[ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md)
keeps each generation of herald's records as an entry of the GitHub Actions
cache. `lunarlight_ci::results` holds that service as requests and answers:
the lookup, the reservation and the finalization of an entry, and the signed
address its bytes are put at and read from. ADR-0146 decision 2 keeps the
store herald's, so its client alone is Lunarlight's to give.

Read at Lunarlight `ebc0f0bf6`:

- `Results::new` asks the service at the origin of its address. It refuses
  an address with an upper-case scheme, a login or a fragment, and a token
  that is empty or that no header carries as it is written.
- A field an answer leaves out is at its default, as protobuf's JSON writes
  it, so an answer without `ok` says no.
- An answer that is not the method's is refused without the parser's
  detail, and a refused address without its fault.
- `Results::lookup` is marked as one that may be sent again, and each
  method's answer is read up to 1 MiB.

## Decision

1. **The service's requests and answers are Lunarlight's.** `Results`,
   `Hit`, `Reservation` and `Signed` take the place of herald's own.
2. **What the cache keeps does not change.** An entry's key, its version and
   its bytes are the ones every release of herald writes, so each release
   reads what another wrote. `tests/pinned.rs` of
   `herald-store-actions-cache` holds them, and every request, to their
   bytes.
3. **Every request is herald's.** One to the service carries herald's
   `User-Agent` and is sent once, as
   [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)
   sends no `POST` again but a GraphQL query. Every answer is read up to
   `[http]`'s largest body.
4. **A blob URL is HTTPS**, also where it names this machine, which
   Lunarlight lets be plain HTTP.
5. **A lookup finds no generation only where the service says so.** An
   answer without `ok` is refused, where Lunarlight reads it as a no: herald
   would go on from no records, and announce again what they held.
6. **A refusal is said in herald's words**, and quotes neither the token,
   nor a signed URL, nor what the service said.

## Differences

| What | Before | Now |
|------|--------|-----|
| A path or a query in `ACTIONS_RESULTS_URL` | the service's path was added after it | left out; the service is asked at the URL's origin |
| `ACTIONS_RESULTS_URL` with an upper-case scheme, a login, a fragment, a character that is not printable ASCII or a `\`, or plain HTTP to a loopback address other than `127.0.0.1` and `[::1]` | asked | refused when the store opens, "ACTIONS_RESULTS_URL is not an address the run's token is sent to: …" |
| An `ACTIONS_RUNTIME_TOKEN` that is empty or that no header carries | the first request failed | refused when the store opens, "ACTIONS_RUNTIME_TOKEN is empty, or holds a character a header cannot carry as it is written" |
| The order of a request's headers to the service | `User-Agent`, then `Authorization` | `Authorization`, then `User-Agent` |
| A save GitHub denies the job, answered `cache write denied:` | read as another run's save, a lost race | refused, "GitHub denied this run's job a save to the Actions cache, …" |
| A reservation answered without `ok`, or with `ok` null | refused as a record that could not be read | another run's save |
| A finalization answered so | refused as a record that could not be read | "the Actions cache did not keep …" |
| An answer that is not the JSON its method answers | the parser's detail, "missing field `ok` at line 1 column 2" | "the Actions cache's answer: it is not the JSON its method answers" |
| An answer whose `Content-Type` is not JSON | read | refused in the same words |
| An answer that names the same field twice | refused | read: `snake_case` before `camelCase`, and the last of one spelling |
| A lookup without `matched_key`, or an entry named with no address | "not a generation of herald's records", or "a blob URL that is not HTTPS" | refused as not the JSON its method answers |
| A finalization whose `entry_id` is no number | written | refused in the same words, though the entry may be kept |
| A blob URL with an upper-case scheme, a login, a fragment, a character that is not printable ASCII or a `\` | asked | refused, "the Actions cache named a blob URL that is not HTTPS" |

The runner sets the URL and the token of the first three rows. The service
is not documented, so whether it ever gives an answer of the rows from the
sixth on is unknown.

The owner accepted every row above on 2026-12-26. One changes what a run
does, not only what it says: a denied save is refused. The write fails and
says why, where it was taken for a race another run won.

## Alternatives

- **Keep herald's own client.** It is a second copy of an undocumented
  service's calls, to be kept in step with GitHub's toolkit beside
  Lunarlight's.
- **Read every answer's `ok` and the parser's detail beside Lunarlight's
  reader**, so that the rows on an answer keep what they were. herald then
  parses each answer twice, where only a lookup's missing `ok` could have an
  announcement made again.
- **Send a lookup again where it failed in a way that may pass**, as
  Lunarlight marks it. It only reads, but ADR-0125 decision 1 names a `GET`
  and a GraphQL query alone.

## Consequences

- `herald-store-actions-cache` names `lunarlight-ci`, and `herald-arch`
  allows it to the stores.
- herald holds no request path, body or answer of the cache service. The
  paths its permits document stay with the store's kind.
