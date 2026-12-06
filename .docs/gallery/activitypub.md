# activitypub

## release

### plain

![release (plain) on activitypub](activitypub/release-plain.svg)

```text
release to activitypub, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
release to activitypub, sample release (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project v1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

### pre-release

![release (pre-release) on activitypub](activitypub/release-pre-release.svg)

```text
release to activitypub, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
release to activitypub, sample release (pre-release):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project v1.2.0-rc.1 · pre-release</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

### long

![release (long) on activitypub](activitypub/release-long.svg)

```text
release to activitypub, sample release (long):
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
… cut here; `herald preview --destination activitypub --kind release --sample long` prints it all
```

```text
release to activitypub, sample release (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project v1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a …
      "id": "https://herald.example/users/herald/notes/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
… cut here; `herald preview --destination activitypub --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on activitypub](activitypub/release-no-body.svg)

```text
release to activitypub, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to activitypub, sample release (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project v1.2.0</strong></p>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

## package-version

### plain

![package-version (plain) on activitypub](activitypub/package-version-plain.svg)

```text
package-version to activitypub, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
package-version to activitypub, sample package-version (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project sample package v1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

### pre-release

![package-version (pre-release) on activitypub](activitypub/package-version-pre-release.svg)

```text
package-version to activitypub, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
package-version to activitypub, sample package-version (pre-release):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project sample package v1.2.0-rc.1 · pre-release</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

### long

![package-version (long) on activitypub](activitypub/package-version-long.svg)

```text
package-version to activitypub, sample package-version (long):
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
… cut here; `herald preview --destination activitypub --kind package-version --sample long` prints it all
```

```text
package-version to activitypub, sample package-version (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project sample package v1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
… cut here; `herald preview --destination activitypub --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on activitypub](activitypub/package-version-no-body.svg)

```text
package-version to activitypub, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to activitypub, sample package-version (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project sample package v1.2.0</strong></p>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

## feed-entry

### plain

![feed-entry (plain) on activitypub](activitypub/feed-entry-plain.svg)

```text
feed-entry to activitypub, sample feed-entry (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
feed-entry to activitypub, sample feed-entry (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/entry\">https://example.org/entry</a></p>",
      "id": "https://herald.example/users/herald/notes/9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/entry"
    }
```

### long

![feed-entry (long) on activitypub](activitypub/feed-entry-long.svg)

```text
feed-entry to activitypub, sample feed-entry (long):
  title: sample-project: Sample project 1.2.0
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
… cut here; `herald preview --destination activitypub --kind feed-entry --sample long` prints it all
```

```text
feed-entry to activitypub, sample feed-entry (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/entry"
    }
… cut here; `herald preview --destination activitypub --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on activitypub](activitypub/message-plain.svg)

```text
message to activitypub, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
message to activitypub, sample message (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release\">https://example.org/release</a></p>",
      "id": "https://herald.example/users/herald/notes/c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
```

### long

![message (long) on activitypub](activitypub/message-long.svg)

```text
message to activitypub, sample message (long):
  title: sample-project: Sample project 1.2.0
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
… cut here; `herald preview --destination activitypub --kind message --sample long` prints it all
```

```text
message to activitypub, sample message (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/release"
    }
… cut here; `herald preview --destination activitypub --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on activitypub](activitypub/run-plain.svg)

```text
run to activitypub, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
run to activitypub, sample run (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/run\">https://example.org/run</a></p>",
      "id": "https://herald.example/users/herald/notes/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/run"
    }
```

### long

![run (long) on activitypub](activitypub/run-long.svg)

```text
run to activitypub, sample run (long):
  title: sample-project: Sample project 1.2.0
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
… cut here; `herald preview --destination activitypub --kind run --sample long` prints it all
```

```text
run to activitypub, sample run (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/run"
    }
… cut here; `herald preview --destination activitypub --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on activitypub](activitypub/run-no-body.svg)

```text
run to activitypub, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to activitypub, sample run (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<p><a href=\"https://example.org/run\">https://example.org/run</a></p>",
      "id": "https://herald.example/users/herald/notes/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/run"
    }
```

## alert

### plain

![alert (plain) on activitypub](activitypub/alert-plain.svg)

```text
alert to activitypub, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to activitypub, sample alert (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert\">https://example.org/alert</a></p>",
      "id": "https://herald.example/users/herald/notes/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/alert"
    }
```

### long

![alert (long) on activitypub](activitypub/alert-long.svg)

```text
alert to activitypub, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to activitypub, sample alert (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert\">https://example.org/alert</a></p>",
      "id": "https://herald.example/users/herald/notes/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/alert"
    }
```

### no-body

![alert (no-body) on activitypub](activitypub/alert-no-body.svg)

```text
alert to activitypub, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to activitypub, sample alert (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert\">https://example.org/alert</a></p>",
      "id": "https://herald.example/users/herald/notes/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/alert"
    }
```

## pull-request

### plain

![pull-request (plain) on activitypub](activitypub/pull-request-plain.svg)

```text
pull-request to activitypub, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to activitypub, sample pull-request (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

### long

![pull-request (long) on activitypub](activitypub/pull-request-long.svg)

```text
pull-request to activitypub, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to activitypub, sample pull-request (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

### no-body

![pull-request (no-body) on activitypub](activitypub/pull-request-no-body.svg)

```text
pull-request to activitypub, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to activitypub, sample pull-request (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

## issue

### plain

![issue (plain) on activitypub](activitypub/issue-plain.svg)

```text
issue to activitypub, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to activitypub, sample issue (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue\">https://example.org/issue</a></p>",
      "id": "https://herald.example/users/herald/notes/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/issue"
    }
```

### long

![issue (long) on activitypub](activitypub/issue-long.svg)

```text
issue to activitypub, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to activitypub, sample issue (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue\">https://example.org/issue</a></p>",
      "id": "https://herald.example/users/herald/notes/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/issue"
    }
```

### no-body

![issue (no-body) on activitypub](activitypub/issue-no-body.svg)

```text
issue to activitypub, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to activitypub, sample issue (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue\">https://example.org/issue</a></p>",
      "id": "https://herald.example/users/herald/notes/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/issue"
    }
```

## milestone

### plain

![milestone (plain) on activitypub](activitypub/milestone-plain.svg)

```text
milestone to activitypub, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to activitypub, sample milestone (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/milestone\">https://example.org/milestone</a></p>",
      "id": "https://herald.example/users/herald/notes/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
```

### pre-release

![milestone (pre-release) on activitypub](activitypub/milestone-pre-release.svg)

```text
milestone to activitypub, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to activitypub, sample milestone (pre-release):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/milestone\">https://example.org/milestone</a></p>",
      "id": "https://herald.example/users/herald/notes/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
```

### long

![milestone (long) on activitypub](activitypub/milestone-long.svg)

```text
milestone to activitypub, sample milestone (long):
  title: sample-project: Sample project 1.2.0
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
… cut here; `herald preview --destination activitypub --kind milestone --sample long` prints it all
```

```text
milestone to activitypub, sample milestone (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
… cut here; `herald preview --destination activitypub --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on activitypub](activitypub/milestone-no-body.svg)

```text
milestone to activitypub, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to activitypub, sample milestone (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<p><a href=\"https://example.org/milestone\">https://example.org/milestone</a></p>",
      "id": "https://herald.example/users/herald/notes/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
```

## deployment

### plain

![deployment (plain) on activitypub](activitypub/deployment-plain.svg)

```text
deployment to activitypub, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
    - commit sample commit
    - by sample creator
```

```text
deployment to activitypub, sample deployment (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<h2>Added</h2>\n<ul>\n<li>\n<p>a sample change</p>\n</li>\n<li>\n<p>commit sample commit</p>\n</li>\n<li>\n<p>by sample creator</p>\n</li>\n</ul>\n<p><a href=\"https://example.org/environment\">https://example.org/environment</a></p>",
      "id": "https://herald.example/users/herald/notes/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/environment"
    }
```

### long

![deployment (long) on activitypub](activitypub/deployment-long.svg)

```text
deployment to activitypub, sample deployment (long):
  title: sample-project: Sample project 1.2.0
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
… cut here; `herald preview --destination activitypub --kind deployment --sample long` prints it all
```

```text
deployment to activitypub, sample deployment (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change</li>\n<li>a sample change<…
      "id": "https://herald.example/users/herald/notes/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/environment"
    }
… cut here; `herald preview --destination activitypub --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on activitypub](activitypub/deployment-no-body.svg)

```text
deployment to activitypub, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - commit sample commit
    - by sample creator
```

```text
deployment to activitypub, sample deployment (no-body):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample-project: Sample project 1.2.0</strong></p>\n<ul>\n<li>commit sample commit</li>\n<li>by sample creator</li>\n</ul>\n<p><a href=\"https://example.org/environment\">https://example.org/environment</a></p>",
      "id": "https://herald.example/users/herald/notes/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/environment"
    }
```

## report

### daily

![report (daily) on activitypub](activitypub/report-daily.svg)

```text
report to activitypub, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    release: not ready
    
    - sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) failed: sample-check and 1 more
    - base branch main of sample-owner/sample-project failed: sample-check
    - (private)
    - and 1 more
    
    waiting-on-review
    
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
report to activitypub, report daily (sample view):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>queue: 2 open pull requests, 2 stale</strong></p>\n<p><strong>release: not ready</strong></p>\n<ul>\n<li>sample-owner/sample-project#​1 (<a href=\"https://github.com/sample-owner/sample-project/pull/1\">https://github.com/sample-owner/sample-project/pull/1</a>) failed: sample-check and 1 more</li>\n<li>base branch main of sample-owner/sample-project failed: sample-check</li>\n<li>(private)</li>\n<li>and 1 more</li>\n</ul>\n<p><strong>waiting-on-review</strong></p>\n<ul>\n<li>sample-owner/sample-project#​1 (<a href=\"https://github.com/sample-owner/sample-project/…
      "id": "https://herald.example/users/herald/notes/48c77465b91101bcb620f90a6bd7050a9545cd13c2279716f5da087921edbe54",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note"
    }
… cut here; `herald preview --destination activitypub --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on activitypub](activitypub/nudge-plain.svg)

```text
nudge to activitypub, sample nudge (plain):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to activitypub, sample nudge (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1 has waited sample waited</strong></p>\n<p>Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

### long

![nudge (long) on activitypub](activitypub/nudge-long.svg)

```text
nudge to activitypub, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to activitypub, sample nudge (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1 has waited sample waited</strong></p>\n<p>Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

## rerun

### plain

![rerun (plain) on activitypub](activitypub/rerun-plain.svg)

```text
rerun to activitypub, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to activitypub, sample rerun (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1: sample check looks flaky</strong></p>\n<p>sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

### long

![rerun (long) on activitypub](activitypub/rerun-long.svg)

```text
rerun to activitypub, sample rerun (long):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to activitypub, sample rerun (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1: sample check looks flaky</strong></p>\n<p>sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

## dequeued

### plain

![dequeued (plain) on activitypub](activitypub/dequeued-plain.svg)

```text
dequeued to activitypub, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to activitypub, sample dequeued (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1 left the merge queue</strong></p>\n<p>Sample project 1.2.0 left the merge queue at sample left: sample reason.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

### long

![dequeued (long) on activitypub](activitypub/dequeued-long.svg)

```text
dequeued to activitypub, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to activitypub, sample dequeued (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample repository#​1 left the merge queue</strong></p>\n<p>Sample project 1.2.0 left the merge queue at sample left: sample reason.</p>\n<p><a href=\"https://example.org/pull\">https://example.org/pull</a></p>",
      "id": "https://herald.example/users/herald/notes/7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/pull"
    }
```

## readiness

### plain

![readiness (plain) on activitypub](activitypub/readiness-plain.svg)

```text
readiness to activitypub, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to activitypub, sample readiness (plain):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample view is not ready</strong></p>\n<p>1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.</p>\n<p><a href=\"https://example.org/milestone\">https://example.org/milestone</a></p>",
      "id": "https://herald.example/users/herald/notes/7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
```

### long

![readiness (long) on activitypub](activitypub/readiness-long.svg)

```text
readiness to activitypub, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to activitypub, sample readiness (long):
  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by «secret:HERALD_ACTIVITYPUB_KEY»:
    {
      "attributedTo": "https://herald.example/users/herald",
      "cc": [
        "https://herald.example/users/herald/followers"
      ],
      "content": "<p><strong>sample view is not ready</strong></p>\n<p>1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.</p>\n<p><a href=\"https://example.org/milestone\">https://example.org/milestone</a></p>",
      "id": "https://herald.example/users/herald/notes/7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e",
      "published": "2026-10-31T12:00:00Z",
      "sensitive": false,
      "to": [
        "https://www.w3.org/ns/activitystreams#Public"
      ],
      "type": "Note",
      "url": "https://example.org/milestone"
    }
```
