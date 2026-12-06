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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project v1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project v1.2.0-rc.1 · pre-release","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project v1.2.0-rc.1 · pre-release\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project v1.2.0\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project sample package v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project sample package v1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project sample package v1.2.0-rc.1 · pre-release","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project sample package v1.2.0-rc.1 · pre-release\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project sample package v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project sample package v1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project sample package v1.2.0\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
```

## feed-entry

### plain

![feed-entry (plain) on slack](slack/feed-entry-plain.svg)

```text
feed-entry to slack, sample feed-entry (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
feed-entry to slack, sample feed-entry (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/entry>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/entry>","unfurl_links":false,"unfurl_media":false}
```

### long

![feed-entry (long) on slack](slack/feed-entry-long.svg)

```text
feed-entry to slack, sample feed-entry (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
… cut here; `herald preview --destination slack --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on slack](slack/message-plain.svg)

```text
message to slack, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
message to slack, sample message (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/release>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/release>","unfurl_links":false,"unfurl_media":false}
```

### long

![message (long) on slack](slack/message-long.svg)

```text
message to slack, sample message (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
… cut here; `herald preview --destination slack --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on slack](slack/run-plain.svg)

```text
run to slack, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
run to slack, sample run (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/run>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/run>","unfurl_links":false,"unfurl_media":false}
```

### long

![run (long) on slack](slack/run-long.svg)

```text
run to slack, sample run (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
… cut here; `herald preview --destination slack --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on slack](slack/run-no-body.svg)

```text
run to slack, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to slack, sample run (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"<https://example.org/run>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n<https://example.org/run>","unfurl_links":false,"unfurl_media":false}
```

## alert

### plain

![alert (plain) on slack](slack/alert-plain.svg)

```text
alert to slack, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to slack, sample alert (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"Severity: sample severity.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/alert>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\n<https://example.org/alert>","unfurl_links":false,"unfurl_media":false}
```

### long

![alert (long) on slack](slack/alert-long.svg)

```text
alert to slack, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to slack, sample alert (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"Severity: sample severity.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/alert>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\n<https://example.org/alert>","unfurl_links":false,"unfurl_media":false}
```

### no-body

![alert (no-body) on slack](slack/alert-no-body.svg)

```text
alert to slack, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to slack, sample alert (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"Severity: sample severity.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/alert>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\nSeverity: sample severity.\n\n<https://example.org/alert>","unfurl_links":false,"unfurl_media":false}
```

## pull-request

### plain

![pull-request (plain) on slack](slack/pull-request-plain.svg)

```text
pull-request to slack, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • sample head into sample base
    • labels: sample labels
```

```text
pull-request to slack, sample pull-request (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• sample head into sample base\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• sample head into sample base\n• labels: sample labels\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

### long

![pull-request (long) on slack](slack/pull-request-long.svg)

```text
pull-request to slack, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • sample head into sample base
    • labels: sample labels
```

```text
pull-request to slack, sample pull-request (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• sample head into sample base\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• sample head into sample base\n• labels: sample labels\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

### no-body

![pull-request (no-body) on slack](slack/pull-request-no-body.svg)

```text
pull-request to slack, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • sample head into sample base
    • labels: sample labels
```

```text
pull-request to slack, sample pull-request (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• sample head into sample base\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• sample head into sample base\n• labels: sample labels\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

## issue

### plain

![issue (plain) on slack](slack/issue-plain.svg)

```text
issue to slack, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • labels: sample labels
```

```text
issue to slack, sample issue (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/issue>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• labels: sample labels\n\n<https://example.org/issue>","unfurl_links":false,"unfurl_media":false}
```

### long

![issue (long) on slack](slack/issue-long.svg)

```text
issue to slack, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • labels: sample labels
```

```text
issue to slack, sample issue (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/issue>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• labels: sample labels\n\n<https://example.org/issue>","unfurl_links":false,"unfurl_media":false}
```

### no-body

![issue (no-body) on slack](slack/issue-no-body.svg)

```text
issue to slack, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    • by sample author
    • labels: sample labels
```

```text
issue to slack, sample issue (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• by sample author\n• labels: sample labels","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/issue>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• by sample author\n• labels: sample labels\n\n<https://example.org/issue>","unfurl_links":false,"unfurl_media":false}
```

## milestone

### plain

![milestone (plain) on slack](slack/milestone-plain.svg)

```text
milestone to slack, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
milestone to slack, sample milestone (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/milestone>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/milestone>","unfurl_links":false,"unfurl_media":false}
```

### pre-release

![milestone (pre-release) on slack](slack/milestone-pre-release.svg)

```text
milestone to slack, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
```

```text
milestone to slack, sample milestone (pre-release):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/milestone>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n\n<https://example.org/milestone>","unfurl_links":false,"unfurl_media":false}
```

### long

![milestone (long) on slack](slack/milestone-long.svg)

```text
milestone to slack, sample milestone (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
… cut here; `herald preview --destination slack --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on slack](slack/milestone-no-body.svg)

```text
milestone to slack, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to slack, sample milestone (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"<https://example.org/milestone>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n<https://example.org/milestone>","unfurl_links":false,"unfurl_media":false}
```

## deployment

### plain

![deployment (plain) on slack](slack/deployment-plain.svg)

```text
deployment to slack, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    *Added*
    
    • a sample change
    • commit sample commit
    • by sample creator
```

```text
deployment to slack, sample deployment (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"*Added*\n\n• a sample change\n• commit sample commit\n• by sample creator","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/environment>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n*Added*\n\n• a sample change\n• commit sample commit\n• by sample creator\n\n<https://example.org/environment>","unfurl_links":false,"unfurl_media":false}
```

### long

![deployment (long) on slack](slack/deployment-long.svg)

```text
deployment to slack, sample deployment (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a …
  chunk 1:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 2:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 3:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 4:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 5:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"text":"• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample change\n• a sample …
  chunk 6:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
… cut here; `herald preview --destination slack --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on slack](slack/deployment-no-body.svg)

```text
deployment to slack, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    • commit sample commit
    • by sample creator
```

```text
deployment to slack, sample deployment (no-body):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample-project: Sample project 1.2.0","type":"plain_text"},"type":"header"},{"text":{"text":"• commit sample commit\n• by sample creator","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/environment>","type":"mrkdwn"},"type":"section"}],"text":"sample-project: Sample project 1.2.0\n\n• commit sample commit\n• by sample creator\n\n<https://example.org/environment>","unfurl_links":false,"unfurl_media":false}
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
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"queue: 2 open pull requests, 2 stale","type":"plain_text"},"type":"header"},{"text":{"text":"*release: not ready*\n\n• <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> failed: sample-check and 1 more\n• base branch main of sample-owner/sample-project failed: sample-check\n• (private)\n• and 1 more\n\n*waiting-on-review*\n\n• <https://github.com/sample-owner/sample-project/pull/1|sample-owner/sample-project#1> Add a sample: review-requested, 15d, stale\n\n*bumps*\n\n• sample-package to 1.1.0: 1 open, 1 green, 0 …
… cut here; `herald preview --destination slack --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on slack](slack/nudge-plain.svg)

```text
nudge to slack, sample nudge (plain):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to slack, sample nudge (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1 has waited sample waited","type":"plain_text"},"type":"header"},{"text":{"text":"Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1 has waited sample waited\n\nSample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

### long

![nudge (long) on slack](slack/nudge-long.svg)

```text
nudge to slack, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to slack, sample nudge (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1 has waited sample waited","type":"plain_text"},"type":"header"},{"text":{"text":"Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1 has waited sample waited\n\nSample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

## rerun

### plain

![rerun (plain) on slack](slack/rerun-plain.svg)

```text
rerun to slack, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to slack, sample rerun (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1: sample check looks flaky","type":"plain_text"},"type":"header"},{"text":{"text":"sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\n<https://…
… cut here; `herald preview --destination slack --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on slack](slack/rerun-long.svg)

```text
rerun to slack, sample rerun (long):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to slack, sample rerun (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1: sample check looks flaky","type":"plain_text"},"type":"header"},{"text":{"text":"sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1: sample check looks flaky\n\nsample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.\n\n<https://…
… cut here; `herald preview --destination slack --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on slack](slack/dequeued-plain.svg)

```text
dequeued to slack, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to slack, sample dequeued (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1 left the merge queue","type":"plain_text"},"type":"header"},{"text":{"text":"Sample project 1.2.0 left the merge queue at sample left: sample reason.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1 left the merge queue\n\nSample project 1.2.0 left the merge queue at sample left: sample reason.\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

### long

![dequeued (long) on slack](slack/dequeued-long.svg)

```text
dequeued to slack, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to slack, sample dequeued (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample repository#1 left the merge queue","type":"plain_text"},"type":"header"},{"text":{"text":"Sample project 1.2.0 left the merge queue at sample left: sample reason.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/pull>","type":"mrkdwn"},"type":"section"}],"text":"sample repository#1 left the merge queue\n\nSample project 1.2.0 left the merge queue at sample left: sample reason.\n\n<https://example.org/pull>","unfurl_links":false,"unfurl_media":false}
```

## readiness

### plain

![readiness (plain) on slack](slack/readiness-plain.svg)

```text
readiness to slack, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to slack, sample readiness (plain):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample view is not ready","type":"plain_text"},"type":"header"},{"text":{"text":"1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/milestone>","type":"mrkdwn"},"type":"section"}],"text":"sample view is not ready\n\n1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.\n\n<https://example.org/milestone>","unfurl_links":false,"unfurl_media":false}
```

### long

![readiness (long) on slack](slack/readiness-long.svg)

```text
readiness to slack, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to slack, sample readiness (long):
  post:
    POST «secret:HERALD_SLACK_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"blocks":[{"text":{"emoji":true,"text":"sample view is not ready","type":"plain_text"},"type":"header"},{"text":{"text":"1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.","type":"mrkdwn"},"type":"section"},{"text":{"text":"<https://example.org/milestone>","type":"mrkdwn"},"type":"section"}],"text":"sample view is not ready\n\n1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.\n\n<https://example.org/milestone>","unfurl_links":false,"unfurl_media":false}
```
