# mastodon

## release

### plain

![release (plain) on mastodon](mastodon/release-plain.svg)

```text
release to mastodon, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
release to mastodon, sample release (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    
    {"status":"sample-project v1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### pre-release

![release (pre-release) on mastodon](mastodon/release-pre-release.svg)

```text
release to mastodon, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
release to mastodon, sample release (pre-release):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    
    {"status":"sample-project v1.2.0-rc.1 · pre-release\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![release (long) on mastodon](mastodon/release-long.svg)

```text
release to mastodon, sample release (long):
  title: sample-project v1.2.0
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind release --sample long` prints it all
```

```text
release to mastodon, sample release (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    
    {"status":"sample-project v1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility"…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381.4
    
… cut here; `herald preview --destination mastodon --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on mastodon](mastodon/release-no-body.svg)

```text
release to mastodon, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to mastodon, sample release (no-body):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    
    {"status":"sample-project v1.2.0\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## package-version

### plain

![package-version (plain) on mastodon](mastodon/package-version-plain.svg)

```text
package-version to mastodon, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
package-version to mastodon, sample package-version (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    
    {"status":"sample-project sample package v1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### pre-release

![package-version (pre-release) on mastodon](mastodon/package-version-pre-release.svg)

```text
package-version to mastodon, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
package-version to mastodon, sample package-version (pre-release):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    
    {"status":"sample-project sample package v1.2.0-rc.1 · pre-release\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![package-version (long) on mastodon](mastodon/package-version-long.svg)

```text
package-version to mastodon, sample package-version (long):
  title: sample-project sample package v1.2.0
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind package-version --sample long` prints it all
```

```text
package-version to mastodon, sample package-version (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    
    {"status":"sample-project sample package v1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3.4
    
… cut here; `herald preview --destination mastodon --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on mastodon](mastodon/package-version-no-body.svg)

```text
package-version to mastodon, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to mastodon, sample package-version (no-body):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    
    {"status":"sample-project sample package v1.2.0\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## feed-entry

### plain

![feed-entry (plain) on mastodon](mastodon/feed-entry-plain.svg)

```text
feed-entry to mastodon, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry's text.
```

```text
feed-entry to mastodon, sample feed-entry (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e
    
    {"status":"sample-project: A sample entry\n\nThe sample entry's text.\n\nhttps://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![feed-entry (long) on mastodon](mastodon/feed-entry-long.svg)

```text
feed-entry to mastodon, sample feed-entry (long):
  title: sample-project: A sample entry
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind feed-entry --sample long` prints it all
```

```text
feed-entry to mastodon, sample feed-entry (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e
    
    {"status":"sample-project: A sample entry\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e.4
    
… cut here; `herald preview --destination mastodon --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on mastodon](mastodon/message-plain.svg)

```text
message to mastodon, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says.
```

```text
message to mastodon, sample message (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552
    
    {"status":"sample-project: A sample message\n\nWhat the sample app says.\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![message (long) on mastodon](mastodon/message-long.svg)

```text
message to mastodon, sample message (long):
  title: sample-project: A sample message
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind message --sample long` prints it all
```

```text
message to mastodon, sample message (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552
    
    {"status":"sample-project: A sample message\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552.4
    
… cut here; `herald preview --destination mastodon --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on mastodon](mastodon/run-plain.svg)

```text
run to mastodon, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to mastodon, sample run (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    
    {"status":"sample-project: CI failed on main\n\nAdd a sample\n\nhttps://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![run (long) on mastodon](mastodon/run-long.svg)

```text
run to mastodon, sample run (long):
  title: sample-project: CI failed on main
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind run --sample long` prints it all
```

```text
run to mastodon, sample run (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    
    {"status":"sample-project: CI failed on main\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad.4
    
… cut here; `herald preview --destination mastodon --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on mastodon](mastodon/run-no-body.svg)

```text
run to mastodon, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to mastodon, sample run (no-body):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    
    {"status":"sample-project: CI failed on main\n\nhttps://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## alert

### plain

![alert (plain) on mastodon](mastodon/alert-plain.svg)

```text
alert to mastodon, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to mastodon, sample alert (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c
    
    {"status":"sample-project: Code scanning alert #​1 opened: A sample finding\n\nSeverity: high.\n\nhttps://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![alert (long) on mastodon](mastodon/alert-long.svg)

```text
alert to mastodon, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to mastodon, sample alert (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c
    
    {"status":"sample-project: Code scanning alert #​1 opened: A sample finding\n\nSeverity: high.\n\nhttps://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## pull-request

### plain

![pull-request (plain) on mastodon](mastodon/pull-request-plain.svg)

```text
pull-request to mastodon, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to mastodon, sample pull-request (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5
    
    {"status":"sample-project: Pull request #​1 merged: Add a sample\n\n- by sample-author\n- add-a-sample into main\n- labels: enhancement\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![pull-request (long) on mastodon](mastodon/pull-request-long.svg)

```text
pull-request to mastodon, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to mastodon, sample pull-request (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5
    
    {"status":"sample-project: Pull request #​1 merged: Add a sample\n\n- by sample-author\n- add-a-sample into main\n- labels: enhancement\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## issue

### plain

![issue (plain) on mastodon](mastodon/issue-plain.svg)

```text
issue to mastodon, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to mastodon, sample issue (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5
    
    {"status":"sample-project: Issue #​3 closed: A sample issue\n\n- by sample-author\n- labels: bug\n\nhttps://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![issue (long) on mastodon](mastodon/issue-long.svg)

```text
issue to mastodon, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to mastodon, sample issue (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5
    
    {"status":"sample-project: Issue #​3 closed: A sample issue\n\n- by sample-author\n- labels: bug\n\nhttps://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## milestone

### plain

![milestone (plain) on mastodon](mastodon/milestone-plain.svg)

```text
milestone to mastodon, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to mastodon, sample milestone (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    
    {"status":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\nThe sample milestone's description.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### pre-release

![milestone (pre-release) on mastodon](mastodon/milestone-pre-release.svg)

```text
milestone to mastodon, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to mastodon, sample milestone (pre-release):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    
    {"status":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\nThe sample milestone's description.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![milestone (long) on mastodon](mastodon/milestone-long.svg)

```text
milestone to mastodon, sample milestone (long):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind milestone --sample long` prints it all
```

```text
milestone to mastodon, sample milestone (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    
    {"status":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a.4
    
… cut here; `herald preview --destination mastodon --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on mastodon](mastodon/milestone-no-body.svg)

```text
milestone to mastodon, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to mastodon, sample milestone (no-body):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    
    {"status":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## deployment

### plain

![deployment (plain) on mastodon](mastodon/deployment-plain.svg)

```text
deployment to mastodon, sample deployment (plain):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    Deployment finished successfully.
    
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample-author
```

```text
deployment to mastodon, sample deployment (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    
    {"status":"sample-project: Deployment of v1.2.0 to production succeeded\n\nDeployment finished successfully.\n\n- commit 0123456789abcdef0123456789abcdef01234567\n- by sample-author\n\nhttps://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![deployment (long) on mastodon](mastodon/deployment-long.svg)

```text
deployment to mastodon, sample deployment (long):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
  part 2:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination mastodon --kind deployment --sample long` prints it all
```

```text
deployment to mastodon, sample deployment (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    
    {"status":"sample-project: Deployment of v1.2.0 to production succeeded\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n\nhttps://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.…
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3.1
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 2:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3.2
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 3:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3.3
    
    {"in_reply_to_id":"0","status":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change","visibility":"public"}
  chunk 4:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3.4
    
… cut here; `herald preview --destination mastodon --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on mastodon](mastodon/deployment-no-body.svg)

```text
deployment to mastodon, sample deployment (no-body):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample-author
```

```text
deployment to mastodon, sample deployment (no-body):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    
    {"status":"sample-project: Deployment of v1.2.0 to production succeeded\n\n- commit 0123456789abcdef0123456789abcdef01234567\n- by sample-author\n\nhttps://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## report

### daily

![report (daily) on mastodon](mastodon/report-daily.svg)

```text
report to mastodon, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    release: not ready
    
    - sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) failed: sample-check and 1 more
    - base branch main of sample-owner/sample-project failed: sample-check
    - (private)
    - and 1 more
    
    waiting-on-review
  part 2:
    - sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) Add a sample: review-requested, 15d, stale
    
    bumps
    
    - sample-package to 1.1.0: 1 open, 1 green, 0 failing
    load
    - team sample-team: 1 requested, 1 reviewed
    - sample-area (paths): 1 requested, 1 reviewed
    - other: 1 requested, 1 reviewed
    advisories: 1 open
    - sample-owner/sample-project (https://github.com/sample-owner/sample-project/security/dependabot/1) dependency-scanning high: A sample advisory, open, 0m old
```

```text
report to mastodon, report daily (sample view):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 48c77465b91101bcb620f90a6bd7050a9545cd13c2279716f5da087921edbe54
    
    {"status":"queue: 2 open pull requests, 2 stale\n\nrelease: not ready\n\n- sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) failed: sample-check and 1 more\n- base branch main of sample-owner/sample-project failed: sample-check\n- (private)\n- and 1 more\n\nwaiting-on-review","visibility":"public"}
  chunk 1:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 48c77465b91101bcb620f90a6bd7050a9545cd13c2279716f5da087921edbe54.1
    
    {"in_reply_to_id":"0","status":"- sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) Add a sample: review-requested, 15d, stale\n\nbumps\n\n- sample-package to 1.1.0: 1 open, 1 green, 0 failing\nload\n- team sample-team: 1 requested, 1 reviewed\n- sample-area (paths): 1 requested, 1 reviewed\n- other: 1 requested, 1 reviewed\nadvisories: 1 open\n- sample-owner/sample-project (https://github.com/sample-owner/sample-project/security/dependabot/1) dependency-scanning high: A sample advisory, open, 0m old","visibility":"public"}
```

## nudge

### plain

![nudge (plain) on mastodon](mastodon/nudge-plain.svg)

```text
nudge to mastodon, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to mastodon, sample nudge (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa
    
    {"status":"sample-owner/sample-project#​1 has waited sample waited\n\nAdd a sample: sample turn (sample reason), waiting on sample waiting_on.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![nudge (long) on mastodon](mastodon/nudge-long.svg)

```text
nudge to mastodon, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to mastodon, sample nudge (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa
    
    {"status":"sample-owner/sample-project#​1 has waited sample waited\n\nAdd a sample: sample turn (sample reason), waiting on sample waiting_on.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## rerun

### plain

![rerun (plain) on mastodon](mastodon/rerun-plain.svg)

```text
rerun to mastodon, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to mastodon, sample rerun (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa
    
    {"status":"sample-owner/sample-project#​1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![rerun (long) on mastodon](mastodon/rerun-long.svg)

```text
rerun to mastodon, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to mastodon, sample rerun (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa
    
    {"status":"sample-owner/sample-project#​1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## dequeued

### plain

![dequeued (plain) on mastodon](mastodon/dequeued-plain.svg)

```text
dequeued to mastodon, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to mastodon, sample dequeued (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194
    
    {"status":"sample-owner/sample-project#​1 left the merge queue\n\nAdd a sample left the merge queue at sample left: sample reason.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![dequeued (long) on mastodon](mastodon/dequeued-long.svg)

```text
dequeued to mastodon, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to mastodon, sample dequeued (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194
    
    {"status":"sample-owner/sample-project#​1 left the merge queue\n\nAdd a sample left the merge queue at sample left: sample reason.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

## readiness

### plain

![readiness (plain) on mastodon](mastodon/readiness-plain.svg)

```text
readiness to mastodon, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to mastodon, sample readiness (plain):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e
    
    {"status":"queue is not ready\n\n1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```

### long

![readiness (long) on mastodon](mastodon/readiness-long.svg)

```text
readiness to mastodon, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to mastodon, sample readiness (long):
  post:
    POST https://mastodon.social/api/v1/statuses
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer [REDACTED:HERALD_MASTODON_TOKEN]
    Content-Type: application/json
    Idempotency-Key: 7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e
    
    {"status":"queue is not ready\n\n1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","visibility":"public"}
```
