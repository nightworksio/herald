# matrix

## release

### plain

![release (plain) on matrix](matrix/release-plain.svg)

```text
release to matrix, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
release to matrix, sample release (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project v1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project v1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/release#herald-…
… cut here; `herald preview --destination matrix --kind release --sample plain --format wire` prints it all
```

### pre-release

![release (pre-release) on matrix](matrix/release-pre-release.svg)

```text
release to matrix, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
release to matrix, sample release (pre-release):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project v1.2.0-rc.1 · pre-release\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project v1.2.0-rc.1 · pre-release</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://…
… cut here; `herald preview --destination matrix --kind release --sample pre-release --format wire` prints it all
```

### long

![release (long) on matrix](matrix/release-long.svg)

```text
release to matrix, sample release (long):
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
… cut here; `herald preview --destination matrix --kind release --sample long` prints it all
```

```text
release to matrix, sample release (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project v1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on matrix](matrix/release-no-body.svg)

```text
release to matrix, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to matrix, sample release (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3f349f539b5b55c15cef45a1c6a43e895a53dd8077076661cd0ea4ac88d9d381
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project v1.2.0\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project v1.2.0</h4>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind release --sample no-body --format wire` prints it all
```

## package-version

### plain

![package-version (plain) on matrix](matrix/package-version-plain.svg)

```text
package-version to matrix, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
package-version to matrix, sample package-version (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project sample package v1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project sample package v1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.…
… cut here; `herald preview --destination matrix --kind package-version --sample plain --format wire` prints it all
```

### pre-release

![package-version (pre-release) on matrix](matrix/package-version-pre-release.svg)

```text
package-version to matrix, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
package-version to matrix, sample package-version (pre-release):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project sample package v1.2.0-rc.1 · pre-release\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project sample package v1.2.0-rc.1 · pre-release</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind package-version --sample pre-release --format wire` prints it all
```

### long

![package-version (long) on matrix](matrix/package-version-long.svg)

```text
package-version to matrix, sample package-version (long):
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
… cut here; `herald preview --destination matrix --kind package-version --sample long` prints it all
```

```text
package-version to matrix, sample package-version (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project sample package v1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on matrix](matrix/package-version-no-body.svg)

```text
package-version to matrix, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to matrix, sample package-version (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/3b2ead08095adee70948816235305f71cc325619d879ae8fc40c7ab5ec55e8c3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project sample package v1.2.0\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project sample package v1.2.0</h4>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind package-version --sample no-body --format wire` prints it all
```

## feed-entry

### plain

![feed-entry (plain) on matrix](matrix/feed-entry-plain.svg)

```text
feed-entry to matrix, sample feed-entry (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
feed-entry to matrix, sample feed-entry (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/…
… cut here; `herald preview --destination matrix --kind feed-entry --sample plain --format wire` prints it all
```

### long

![feed-entry (long) on matrix](matrix/feed-entry-long.svg)

```text
feed-entry to matrix, sample feed-entry (long):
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
… cut here; `herald preview --destination matrix --kind feed-entry --sample long` prints it all
```

```text
feed-entry to matrix, sample feed-entry (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/9d6654370516ca94c232594d0c48085c74609bc8bfc761f3a938487eef7f963e
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on matrix](matrix/message-plain.svg)

```text
message to matrix, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
message to matrix, sample message (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.…
… cut here; `herald preview --destination matrix --kind message --sample plain --format wire` prints it all
```

### long

![message (long) on matrix](matrix/message-long.svg)

```text
message to matrix, sample message (long):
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
… cut here; `herald preview --destination matrix --kind message --sample long` prints it all
```

```text
message to matrix, sample message (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/c53f6820fd4b175013bad24c1257f124c5768ea2637b414204a38f5cc3123552
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on matrix](matrix/run-plain.svg)

```text
run to matrix, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
run to matrix, sample run (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/run#…
… cut here; `herald preview --destination matrix --kind run --sample plain --format wire` prints it all
```

### long

![run (long) on matrix](matrix/run-long.svg)

```text
run to matrix, sample run (long):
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
… cut here; `herald preview --destination matrix --kind run --sample long` prints it all
```

```text
run to matrix, sample run (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on matrix](matrix/run-no-body.svg)

```text
run to matrix, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to matrix, sample run (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/491e33daddfa07946894fdb400773b8af21b57296b820c5a2f4d82390d6fc2ad
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nhttps://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<p><a href=\"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind run --sample no-body --format wire` prints it all
```

## alert

### plain

![alert (plain) on matrix](matrix/alert-plain.svg)

```text
alert to matrix, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to matrix, sample alert (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\nhttps://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/alert#herald-…
… cut here; `herald preview --destination matrix --kind alert --sample plain --format wire` prints it all
```

### long

![alert (long) on matrix](matrix/alert-long.svg)

```text
alert to matrix, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to matrix, sample alert (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\nhttps://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/alert#herald-…
… cut here; `herald preview --destination matrix --kind alert --sample long --format wire` prints it all
```

### no-body

![alert (no-body) on matrix](matrix/alert-no-body.svg)

```text
alert to matrix, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to matrix, sample alert (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/d8c7dcac1b38f08fddda6166aa0e365de9bacf39805ec49971be4291f2c7cb1c
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\nhttps://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<p>Severity: sample severity.</p>\n<p><a href=\"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/alert#herald-…
… cut here; `herald preview --destination matrix --kind alert --sample no-body --format wire` prints it all
```

## pull-request

### plain

![pull-request (plain) on matrix](matrix/pull-request-plain.svg)

```text
pull-request to matrix, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to matrix, sample pull-request (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- sample head into sample base\n- labels: sample labels\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull#herald-…
… cut here; `herald preview --destination matrix --kind pull-request --sample plain --format wire` prints it all
```

### long

![pull-request (long) on matrix](matrix/pull-request-long.svg)

```text
pull-request to matrix, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to matrix, sample pull-request (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- sample head into sample base\n- labels: sample labels\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull#herald-…
… cut here; `herald preview --destination matrix --kind pull-request --sample long --format wire` prints it all
```

### no-body

![pull-request (no-body) on matrix](matrix/pull-request-no-body.svg)

```text
pull-request to matrix, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to matrix, sample pull-request (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/b6b1ce85da2a71b3b71005b1cc1495c5a5488f8f17c8ec914c77e06d21b693e5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- sample head into sample base\n- labels: sample labels\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>sample head into sample base</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/pull#herald-…
… cut here; `herald preview --destination matrix --kind pull-request --sample no-body --format wire` prints it all
```

## issue

### plain

![issue (plain) on matrix](matrix/issue-plain.svg)

```text
issue to matrix, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to matrix, sample issue (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- labels: sample labels\n\nhttps://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind issue --sample plain --format wire` prints it all
```

### long

![issue (long) on matrix](matrix/issue-long.svg)

```text
issue to matrix, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to matrix, sample issue (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- labels: sample labels\n\nhttps://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind issue --sample long --format wire` prints it all
```

### no-body

![issue (no-body) on matrix](matrix/issue-no-body.svg)

```text
issue to matrix, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to matrix, sample issue (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/fdbd3d7f540a728cdbcf67780d7e1c64f24632104a3ade7d10e07cc5f066e5f5
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- by sample author\n- labels: sample labels\n\nhttps://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>by sample author</li>\n<li>labels: sample labels</li>\n</ul>\n<p><a href=\"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind issue --sample no-body --format wire` prints it all
```

## milestone

### plain

![milestone (plain) on matrix](matrix/milestone-plain.svg)

```text
milestone to matrix, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to matrix, sample milestone (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://…
… cut here; `herald preview --destination matrix --kind milestone --sample plain --format wire` prints it all
```

### pre-release

![milestone (pre-release) on matrix](matrix/milestone-pre-release.svg)

```text
milestone to matrix, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to matrix, sample milestone (pre-release):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>a sample change</li>\n</ul>\n<p><a href=\"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://…
… cut here; `herald preview --destination matrix --kind milestone --sample pre-release --format wire` prints it all
```

### long

![milestone (long) on matrix](matrix/milestone-long.svg)

```text
milestone to matrix, sample milestone (long):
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
… cut here; `herald preview --destination matrix --kind milestone --sample long` prints it all
```

```text
milestone to matrix, sample milestone (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on matrix](matrix/milestone-no-body.svg)

```text
milestone to matrix, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to matrix, sample milestone (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/6edf9a4aecddff39bc7e599ee6159bebdfc710ced9981825e84352e8c451362a
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<p><a href=\"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000\">https://example.org/milestone#herald-…
… cut here; `herald preview --destination matrix --kind milestone --sample no-body --format wire` prints it all
```

## deployment

### plain

![deployment (plain) on matrix](matrix/deployment-plain.svg)

```text
deployment to matrix, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
    - commit sample commit
    - by sample creator
```

```text
deployment to matrix, sample deployment (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\nAdded\n\n- a sample change\n- commit sample commit\n- by sample creator\n\nhttps://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<h2>Added</h2>\n<ul>\n<li>\n<p>a sample change</p>\n</li>\n<li>\n<p>commit sample commit</p>\n</li>\n<li>\n<p>by sample creator</p>\n</li>\n</ul>\n<p><a href=\"https://example.org/environment#herald-…
… cut here; `herald preview --destination matrix --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on matrix](matrix/deployment-long.svg)

```text
deployment to matrix, sample deployment (long):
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
… cut here; `herald preview --destination matrix --kind deployment --sample long` prints it all
```

```text
deployment to matrix, sample deployment (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1: no request
  chunk 2: no request
  chunk 3: no request
  chunk 4: no request
  chunk 5: no request
… cut here; `herald preview --destination matrix --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on matrix](matrix/deployment-no-body.svg)

```text
deployment to matrix, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - commit sample commit
    - by sample creator
```

```text
deployment to matrix, sample deployment (no-body):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/40d6bc55f3bcba2818880ffcc505c4cdc67aa6c444776ba2f5687096529668a3
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample-project: Sample project 1.2.0\n\n- commit sample commit\n- by sample creator\n\nhttps://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample-project: Sample project 1.2.0</h4>\n<ul>\n<li>commit sample commit</li>\n<li>by sample creator</li>\n</ul>\n<p><a href=\"https://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on matrix](matrix/report-daily.svg)

```text
report to matrix, report daily (sample view):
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
report to matrix, report daily (sample view):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/48c77465b91101bcb620f90a6bd7050a9545cd13c2279716f5da087921edbe54
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"queue: 2 open pull requests, 2 stale\n\nrelease: not ready\n\n- sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) failed: sample-check and 1 more\n- base branch main of sample-owner/sample-project failed: sample-check\n- (private)\n- and 1 more\n\nwaiting-on-review\n\n- sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) Add a sample: review-requested, 15d, stale\n\nbumps\n\n- sample-package to 1.1.0: 1 open, 1 green, 0 failing\nload\n- team sample-team: 1 requested, 1 reviewed\n- sample-area (paths): 1 …
… cut here; `herald preview --destination matrix --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on matrix](matrix/nudge-plain.svg)

```text
nudge to matrix, sample nudge (plain):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to matrix, sample nudge (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1 has waited sample waited\n\nSample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1 has waited sample waited</h4>\n<p>Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.</p>\n<p><a href=\"https://example.org/pull#herald-…
… cut here; `herald preview --destination matrix --kind nudge --sample plain --format wire` prints it all
```

### long

![nudge (long) on matrix](matrix/nudge-long.svg)

```text
nudge to matrix, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to matrix, sample nudge (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/4e07ec5c32c533ecf5d9affd8cabc3c9f53881c8b9951c410b8c6187246d3efa
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1 has waited sample waited\n\nSample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1 has waited sample waited</h4>\n<p>Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.</p>\n<p><a href=\"https://example.org/pull#herald-…
… cut here; `herald preview --destination matrix --kind nudge --sample long --format wire` prints it all
```

## rerun

### plain

![rerun (plain) on matrix](matrix/rerun-plain.svg)

```text
rerun to matrix, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to matrix, sample rerun (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1: sample check looks flaky</h4>\n<p>sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample …
… cut here; `herald preview --destination matrix --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on matrix](matrix/rerun-long.svg)

```text
rerun to matrix, sample rerun (long):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to matrix, sample rerun (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/c77410e25da4e9ba707a9eace771799b6c879b4256dcab05d206645508e307aa
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1: sample check looks flaky</h4>\n<p>sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample …
… cut here; `herald preview --destination matrix --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on matrix](matrix/dequeued-plain.svg)

```text
dequeued to matrix, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to matrix, sample dequeued (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1 left the merge queue\n\nSample project 1.2.0 left the merge queue at sample left: sample reason.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1 left the merge queue</h4>\n<p>Sample project 1.2.0 left the merge queue at sample left: sample reason.</p>\n<p><a href=\"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind dequeued --sample plain --format wire` prints it all
```

### long

![dequeued (long) on matrix](matrix/dequeued-long.svg)

```text
dequeued to matrix, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to matrix, sample dequeued (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/7ab21de25db644d29142d5af5ca608cfe06e55a38ed3076464d2e5ec134c3194
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample repository#​1 left the merge queue\n\nSample project 1.2.0 left the merge queue at sample left: sample reason.\n\nhttps://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample repository#​1 left the merge queue</h4>\n<p>Sample project 1.2.0 left the merge queue at sample left: sample reason.</p>\n<p><a href=\"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination matrix --kind dequeued --sample long --format wire` prints it all
```

## readiness

### plain

![readiness (plain) on matrix](matrix/readiness-plain.svg)

```text
readiness to matrix, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to matrix, sample readiness (plain):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample view is not ready\n\n1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample view is not ready</h4>\n<p>1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.</p>\n<p><a href=\"https://example.org/milestone#herald-…
… cut here; `herald preview --destination matrix --kind readiness --sample plain --format wire` prints it all
```

### long

![readiness (long) on matrix](matrix/readiness-long.svg)

```text
readiness to matrix, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to matrix, sample readiness (long):
  post:
    PUT https://matrix.org/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.org/send/m.room.message/7c4c6665719fd508966375fc75eba8db29a7c72d9576c3133db891a378f7bb9e
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Authorization: Bearer «secret:HERALD_MATRIX_TOKEN»
    Content-Type: application/json
    
    {"body":"sample view is not ready\n\n1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.\n\nhttps://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000","format":"org.matrix.custom.html","formatted_body":"<h4>sample view is not ready</h4>\n<p>1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.</p>\n<p><a href=\"https://example.org/milestone#herald-…
… cut here; `herald preview --destination matrix --kind readiness --sample long --format wire` prints it all
```
