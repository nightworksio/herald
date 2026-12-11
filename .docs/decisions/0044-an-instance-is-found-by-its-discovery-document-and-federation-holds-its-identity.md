# ADR-0044: An instance is found by its discovery document, and `[federation]` holds its identity

**Status:** Accepted; its feeds and signed answers extended by [ADR-0046](0046-a-herald-feed-publishes-each-public-event-as-a-proved-envelope-and-the-api-signs-every-answer.md), its peers and `[federation]`'s revoked keys and field bound by [ADR-0047](0047-a-peer-is-pinned-by-the-keys-its-operator-confirms.md), and the page at the root of herald's base linking it by [ADR-0141](0141-the-root-of-herald-s-base-answers-a-page-linking-only-what-the-host-serves-to-anyone-a-redirect-or-nothing.md); its paths superseded by [ADR-0142](0142-every-path-herald-serves-lies-under-server-base-alone-with-no-herald-segment-of-its-own.md), under which none carries a `herald` segment of its own; decision 5's actor named like the instance's account amended in place on 2026-12-11
**Date:** 2026-11-17

## Context

herald instances talk through a JSON API of herald's own, signed with
Ed25519 (ADR-0043). A peer must find an instance, read its keys and notice
when they change, and fediverse tooling should see what an instance runs.
Until now each ActivityPub destination held its own domain, RSA key and
follow policy, though they describe the instance rather than one
destination.

## Decision

1. **`[federation]` holds the instance's identity**: `domain`, `keys` (the
   secrets of its Ed25519 private keys, newest first; the first signs and
   every one verifies) and `refresh` ("1d" where absent, at most "7d").
   `keys` without a `domain` does not load. A run that serves reads the
   keys.
2. **An ActivityPub destination takes what it leaves out from
   `[federation]`**: `domain`, `key` (from `actor_key`), `mode`, `block`,
   `allow`, `followers`, `approve` and `lists`. What it names is its own,
   so one herald still serves actors on several domains. A destination
   kind declares the keys it takes, and the schema does not require them
   of the destination. With neither, the config names both places. The
   follow policy's types move to `herald-core` so `[federation]` and the
   destination share them.
3. **`/.well-known/herald` is the discovery document**, served on the
   instance's domain: the API version and base (`/herald/v1`), herald's
   name and version, the key set (ADR-0043) with `refresh`, and the
   features and feeds the instance offers.
4. **The store keeps the key set the instance last published**, and its
   sequence: the same keys keep their sequence, and any change, new keys,
   fewer or another order, raises it by one, written with compare-and-set
   within the store's write attempts. The markers store keeps none, so the
   set is published under sequence 0 and doctor names the gap, as peers
   take no new set at the same sequence.
5. **WebFinger finds the instance** as `acct:herald@<domain>` or by its
   domain's own URL, linking the discovery document as its `self` link of
   type `application/json`, beside the actors it finds by their own
   accounts. Where an actor named `herald` is served on the domain, and is
   not gone, the instance's document also carries that actor's alias and
   its `self` link of type `application/activity+json`, after its own (RFC
   7033 allows several `self` links): a reader of `application/json`
   finds the discovery document, and a reader of
   `application/activity+json` the actor.
6. **NodeInfo 2.1** is linked from `/.well-known/nodeinfo` and served at
   `/nodeinfo/2.1`: herald's name, version and repository, `activitypub`
   among its protocols only where a route announces as an actor on the
   domain, `usage.users.total` counting each such route, closed
   registrations, and the discovery document and feeds in its metadata.
7. **doctor** loads each instance key, wherever it is set, and names one
   that is no Ed25519 key; it names the markers store's gap and a layer
   with no endpoint, which serves no discovery document.
8. **Every host reads JSON with exact float parsing**, as `herald-flows`
   names `herald-peers`, which asks for it, so a double reads back as the
   same double wherever its canonical form is made.

## Consequences

- A peer finds an instance by its domain alone, pins its keys after the
  operator confirms them, and notices a rotation by the sequence.
- Signed feeds and the `herald` destination (the next step) add their
  feeds to the discovery document and NodeInfo.
- An existing ActivityPub destination loads unchanged.
