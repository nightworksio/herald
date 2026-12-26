# slack

## release

### plain

![release (plain) on slack](slack/release-plain.svg)

```text
release to slack, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
release to slack, sample release (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project v1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project v1.2.0","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"*Added*\n\n• a sample change","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### pre-release

![release (pre-release) on slack](slack/release-pre-release.svg)

```text
release to slack, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    *Added*
    
    • a sample change
```

```text
release to slack, sample release (pre-release):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project v1.2.0-rc.1 · pre-release\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project v1.2.0-rc.1 · pre-release","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"*Added*\n\n• a sample change","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![release (long) on slack](slack/release-long.svg)

```text
release to slack, sample release (long):
  title: sample-project v1.2.0
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind release --sample long` prints it all
```

```text
release to slack, sample release (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project v1.2.0\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on slack](slack/release-no-body.svg)

```text
release to slack, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to slack, sample release (no-body):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project v1.2.0\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project v1.2.0","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## package-version

### plain

![package-version (plain) on slack](slack/package-version-plain.svg)

```text
package-version to slack, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
package-version to slack, sample package-version (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project sample package v1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project sample package v1.2.0","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"*Added*\n\n• a sample change","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### pre-release

![package-version (pre-release) on slack](slack/package-version-pre-release.svg)

```text
package-version to slack, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    *Added*
    
    • a sample change
```

```text
package-version to slack, sample package-version (pre-release):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project sample package v1.2.0-rc.1 · pre-release\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project sample package v1.2.0-rc.1 · pre-release","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"*Added*\n\n• a sample change","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![package-version (long) on slack](slack/package-version-long.svg)

```text
package-version to slack, sample package-version (long):
  title: sample-project sample package v1.2.0
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind package-version --sample long` prints it all
```

```text
package-version to slack, sample package-version (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project sample package v1.2.0\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on slack](slack/package-version-no-body.svg)

```text
package-version to slack, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to slack, sample package-version (no-body):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project sample package v1.2.0\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project sample package v1.2.0","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## feed-entry

### plain

![feed-entry (plain) on slack](slack/feed-entry-plain.svg)

```text
feed-entry to slack, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry's text.
```

```text
feed-entry to slack, sample feed-entry (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: A sample entry\n\nThe sample entry's text.\n\n<https://example.org/entry>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: A sample entry","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"The sample entry's text.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/entry>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![feed-entry (long) on slack](slack/feed-entry-long.svg)

```text
feed-entry to slack, sample feed-entry (long):
  title: sample-project: A sample entry
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind feed-entry --sample long` prints it all
```

```text
feed-entry to slack, sample feed-entry (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: A sample entry\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• …
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on slack](slack/message-plain.svg)

```text
message to slack, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says.
```

```text
message to slack, sample message (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: A sample message\n\nWhat the sample app says.\n\n<https://example.org/release>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: A sample message","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"What the sample app says.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/release>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![message (long) on slack](slack/message-long.svg)

```text
message to slack, sample message (long):
  title: sample-project: A sample message
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind message --sample long` prints it all
```

```text
message to slack, sample message (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: A sample message\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\…
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on slack](slack/run-plain.svg)

```text
run to slack, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to slack, sample run (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: CI failed on main\n\nAdd a sample\n\n<https://example.org/run>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: CI failed on main","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Add a sample","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/run>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![run (long) on slack](slack/run-long.svg)

```text
run to slack, sample run (long):
  title: sample-project: CI failed on main
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind run --sample long` prints it all
```

```text
run to slack, sample run (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: CI failed on main\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\…
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on slack](slack/run-no-body.svg)

```text
run to slack, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to slack, sample run (no-body):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: CI failed on main\n\n<https://example.org/run>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: CI failed on main","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/run>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## alert

### plain

![alert (plain) on slack](slack/alert-plain.svg)

```text
alert to slack, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to slack, sample alert (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Code scanning alert #1 opened: A sample finding\n\nSeverity: high.\n\n<https://example.org/alert>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Code scanning alert #1 opened: A sample finding","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Severity: high.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/alert>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![alert (long) on slack](slack/alert-long.svg)

```text
alert to slack, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to slack, sample alert (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Code scanning alert #1 opened: A sample finding\n\nSeverity: high.\n\n<https://example.org/alert>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Code scanning alert #1 opened: A sample finding","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Severity: high.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/alert>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## pull-request

### plain

![pull-request (plain) on slack](slack/pull-request-plain.svg)

```text
pull-request to slack, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    • by sample-author
    • add-a-sample into main
    • labels: enhancement
```

```text
pull-request to slack, sample pull-request (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Pull request #1 merged: Add a sample\n\n• by sample-author\n• add-a-sample into main\n• labels: enhancement\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Pull request #1 merged: Add a sample","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"• by sample-author\n• add-a-sample into main\n• labels: enhancement","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![pull-request (long) on slack](slack/pull-request-long.svg)

```text
pull-request to slack, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    • by sample-author
    • add-a-sample into main
    • labels: enhancement
```

```text
pull-request to slack, sample pull-request (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Pull request #1 merged: Add a sample\n\n• by sample-author\n• add-a-sample into main\n• labels: enhancement\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Pull request #1 merged: Add a sample","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"• by sample-author\n• add-a-sample into main\n• labels: enhancement","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## issue

### plain

![issue (plain) on slack](slack/issue-plain.svg)

```text
issue to slack, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    • by sample-author
    • labels: bug
```

```text
issue to slack, sample issue (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Issue #3 closed: A sample issue\n\n• by sample-author\n• labels: bug\n\n<https://example.org/issue>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Issue #3 closed: A sample issue","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"• by sample-author\n• labels: bug","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/issue>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![issue (long) on slack](slack/issue-long.svg)

```text
issue to slack, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    • by sample-author
    • labels: bug
```

```text
issue to slack, sample issue (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Issue #3 closed: A sample issue\n\n• by sample-author\n• labels: bug\n\n<https://example.org/issue>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Issue #3 closed: A sample issue","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"• by sample-author\n• labels: bug","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/issue>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## milestone

### plain

![milestone (plain) on slack](slack/milestone-plain.svg)

```text
milestone to slack, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to slack, sample milestone (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\nThe sample milestone's description.\n\n<https://example.org/milestone>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"The sample milestone's description.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/milestone>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### pre-release

![milestone (pre-release) on slack](slack/milestone-pre-release.svg)

```text
milestone to slack, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to slack, sample milestone (pre-release):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\nThe sample milestone's description.\n\n<https://example.org/milestone>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"The sample milestone's description.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/milestone>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![milestone (long) on slack](slack/milestone-long.svg)

```text
milestone to slack, sample milestone (long):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind milestone --sample long` prints it all
```

```text
milestone to slack, sample milestone (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\…
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on slack](slack/milestone-no-body.svg)

```text
milestone to slack, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to slack, sample milestone (no-body):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01\n\n<https://example.org/milestone>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/milestone>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## deployment

### plain

![deployment (plain) on slack](slack/deployment-plain.svg)

```text
deployment to slack, sample deployment (plain):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    Deployment finished successfully.
    
    • commit 0123456789abcdef0123456789abcdef01234567
    • by sample-author
```

```text
deployment to slack, sample deployment (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Deployment of v1.2.0 to production succeeded\n\nDeployment finished successfully.\n\n• commit 0123456789abcdef0123456789abcdef01234567\n• by sample-author\n\n<https://example.org/environment>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Deployment of v1.2.0 to production succeeded","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Deployment finished successfully.\n\n• commit 0123456789abcdef0123456789abcdef01234567\n• by sample-author","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://…
… cut here; `herald preview --destination slack --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on slack](slack/deployment-long.svg)

```text
deployment to slack, sample deployment (long):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
    • a sample change
… cut here; `herald preview --destination slack --kind deployment --sample long` prints it all
```

```text
deployment to slack, sample deployment (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Deployment of v1.2.0 to production succeeded\n\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination slack --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on slack](slack/deployment-no-body.svg)

```text
deployment to slack, sample deployment (no-body):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    • commit 0123456789abcdef0123456789abcdef01234567
    • by sample-author
```

```text
deployment to slack, sample deployment (no-body):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-project: Deployment of v1.2.0 to production succeeded\n\n• commit 0123456789abcdef0123456789abcdef01234567\n• by sample-author\n\n<https://example.org/environment>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-project: Deployment of v1.2.0 to production succeeded","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"• commit 0123456789abcdef0123456789abcdef01234567\n• by sample-author","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/environment>","verbatim":true}}],"unfurl_links":false,"unfurl_…
… cut here; `herald preview --destination slack --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on slack](slack/report-daily.svg)

```text
report to slack, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    *release: not ready*
    
    • <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> failed: sample-check and 1 more
    • base branch main of sample-owner/sample-project failed: sample-check
    • (private)
    • and 1 more
    
    *waiting-on-review*
    
    • <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> Add a sample: review-requested, 15d, stale
    
    *bumps*
    
    • sample-package to 1.1.0: 1 open, 1 green, 0 failing
    *load*
    • team sample-team: 1 requested, 1 reviewed
    • sample-area (paths): 1 requested, 1 reviewed
    • other: 1 requested, 1 reviewed
    *advisories*: 1 open
    • <https://github.com/sample-owner/sample-project/security/dependabot/1|sample-owner/sample-project> dependency-scanning high: A sample advisory, open, 0m old
```

```text
report to slack, report daily (sample view):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"queue: 2 open pull requests, 2 stale\n\n*release: not ready*\n\n• <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> failed: sample-check and 1 more\n• base branch main of sample-owner/sample-project failed: sample-check\n• (private)\n• and 1 more\n\n*waiting-on-review*\n\n• <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> Add a sample: review-requested, 15d, stale\n\n*bumps*\n\n• sample-package to 1.1.0: 1 open, 1 green, 0 failing\n*load*\n• team sample-team: 1 requested, 1 reviewed\n• sample-area (paths): 1 …
… cut here; `herald preview --destination slack --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on slack](slack/nudge-plain.svg)

```text
nudge to slack, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to slack, sample nudge (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1 has waited sample waited\n\nAdd a sample: sample turn (sample reason), waiting on sample waiting_on.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1 has waited sample waited","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Add a sample: sample turn (sample reason), waiting on sample waiting_on.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![nudge (long) on slack](slack/nudge-long.svg)

```text
nudge to slack, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to slack, sample nudge (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1 has waited sample waited\n\nAdd a sample: sample turn (sample reason), waiting on sample waiting_on.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1 has waited sample waited","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Add a sample: sample turn (sample reason), waiting on sample waiting_on.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## rerun

### plain

![rerun (plain) on slack](slack/rerun-plain.svg)

```text
rerun to slack, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to slack, sample rerun (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1: sample check looks flaky","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.","verbatim":true}},{"type":"section","text":{"…
… cut here; `herald preview --destination slack --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on slack](slack/rerun-long.svg)

```text
rerun to slack, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to slack, sample rerun (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1: sample check looks flaky","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.","verbatim":true}},{"type":"section","text":{"…
… cut here; `herald preview --destination slack --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on slack](slack/dequeued-plain.svg)

```text
dequeued to slack, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to slack, sample dequeued (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1 left the merge queue\n\nAdd a sample left the merge queue at sample left: sample reason.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1 left the merge queue","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Add a sample left the merge queue at sample left: sample reason.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![dequeued (long) on slack](slack/dequeued-long.svg)

```text
dequeued to slack, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to slack, sample dequeued (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"sample-owner/sample-project#1 left the merge queue\n\nAdd a sample left the merge queue at sample left: sample reason.\n\n<https://example.org/pull>","blocks":[{"type":"header","text":{"type":"plain_text","text":"sample-owner/sample-project#1 left the merge queue","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"Add a sample left the merge queue at sample left: sample reason.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/pull>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

## readiness

### plain

![readiness (plain) on slack](slack/readiness-plain.svg)

```text
readiness to slack, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to slack, sample readiness (plain):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"queue is not ready\n\n1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.\n\n<https://example.org/milestone>","blocks":[{"type":"header","text":{"type":"plain_text","text":"queue is not ready","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/milestone>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```

### long

![readiness (long) on slack](slack/readiness-long.svg)

```text
readiness to slack, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to slack, sample readiness (long):
  post:
    POST [REDACTED:HERALD_SLACK_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"text":"queue is not ready\n\n1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.\n\n<https://example.org/milestone>","blocks":[{"type":"header","text":{"type":"plain_text","text":"queue is not ready","emoji":true}},{"type":"section","text":{"type":"mrkdwn","text":"1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.","verbatim":true}},{"type":"section","text":{"type":"mrkdwn","text":"<https://example.org/milestone>","verbatim":true}}],"unfurl_links":false,"unfurl_media":false}
```
