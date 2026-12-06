# teams

## release

### plain

![release (plain) on teams](teams/release-plain.svg)

```text
release to teams, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
release to teams, sample release (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### pre-release

![release (pre-release) on teams](teams/release-pre-release.svg)

```text
release to teams, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    **Added**
    
    - a sample change
```

```text
release to teams, sample release (pre-release):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project v1\\.2\\.0\\-rc\\.1 · pre\\-release","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"…
… cut here; `herald preview --destination teams --kind release --sample pre-release --format wire` prints it all
```

### long

![release (long) on teams](teams/release-long.svg)

```text
release to teams, sample release (long):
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
… cut here; `herald preview --destination teams --kind release --sample long` prints it all
```

```text
release to teams, sample release (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\…
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on teams](teams/release-no-body.svg)

```text
release to teams, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to teams, sample release (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## package-version

### plain

![package-version (plain) on teams](teams/package-version-plain.svg)

```text
package-version to teams, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
package-version to teams, sample package-version (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project sample package v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"…
… cut here; `herald preview --destination teams --kind package-version --sample plain --format wire` prints it all
```

### pre-release

![package-version (pre-release) on teams](teams/package-version-pre-release.svg)

```text
package-version to teams, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    **Added**
    
    - a sample change
```

```text
package-version to teams, sample package-version (pre-release):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project sample package v1\\.2\\.0\\-rc\\.1 · pre\\-release","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","…
… cut here; `herald preview --destination teams --kind package-version --sample pre-release --format wire` prints it all
```

### long

![package-version (long) on teams](teams/package-version-long.svg)

```text
package-version to teams, sample package-version (long):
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
… cut here; `herald preview --destination teams --kind package-version --sample long` prints it all
```

```text
package-version to teams, sample package-version (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project sample package v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on teams](teams/package-version-no-body.svg)

```text
package-version to teams, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to teams, sample package-version (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project sample package v1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## feed-entry

### plain

![feed-entry (plain) on teams](teams/feed-entry-plain.svg)

```text
feed-entry to teams, sample feed-entry (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
feed-entry to teams, sample feed-entry (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Read","type":"Action.OpenUrl","url":"https://example.org/entry"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![feed-entry (long) on teams](teams/feed-entry-long.svg)

```text
feed-entry to teams, sample feed-entry (long):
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
… cut here; `herald preview --destination teams --kind feed-entry --sample long` prints it all
```

```text
feed-entry to teams, sample feed-entry (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Read","type":"Action.OpenUrl","url":"https://example.org/entry"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on teams](teams/message-plain.svg)

```text
message to teams, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
message to teams, sample message (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"…
… cut here; `herald preview --destination teams --kind message --sample plain --format wire` prints it all
```

### long

![message (long) on teams](teams/message-long.svg)

```text
message to teams, sample message (long):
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
… cut here; `herald preview --destination teams --kind message --sample long` prints it all
```

```text
message to teams, sample message (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"Release","type":"Action.OpenUrl","url":"https://example.org/release"},{"title":"Changelog","type":"Action.OpenUrl","url":"https://example.org/changelog"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- …
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on teams](teams/run-plain.svg)

```text
run to teams, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
run to teams, sample run (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"run","type":"Action.OpenUrl","url":"https://example.org/run"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![run (long) on teams](teams/run-long.svg)

```text
run to teams, sample run (long):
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
… cut here; `herald preview --destination teams --kind run --sample long` prints it all
```

```text
run to teams, sample run (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"run","type":"Action.OpenUrl","url":"https://example.org/run"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\…
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on teams](teams/run-no-body.svg)

```text
run to teams, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to teams, sample run (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"run","type":"Action.OpenUrl","url":"https://example.org/run"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## alert

### plain

![alert (plain) on teams](teams/alert-plain.svg)

```text
alert to teams, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to teams, sample alert (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"alert","type":"Action.OpenUrl","url":"https://example.org/alert"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Severity\\: sample severity\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![alert (long) on teams](teams/alert-long.svg)

```text
alert to teams, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to teams, sample alert (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"alert","type":"Action.OpenUrl","url":"https://example.org/alert"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Severity\\: sample severity\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### no-body

![alert (no-body) on teams](teams/alert-no-body.svg)

```text
alert to teams, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to teams, sample alert (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"alert","type":"Action.OpenUrl","url":"https://example.org/alert"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Severity\\: sample severity\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## pull-request

### plain

![pull-request (plain) on teams](teams/pull-request-plain.svg)

```text
pull-request to teams, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to teams, sample pull-request (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![pull-request (long) on teams](teams/pull-request-long.svg)

```text
pull-request to teams, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to teams, sample pull-request (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### no-body

![pull-request (no-body) on teams](teams/pull-request-no-body.svg)

```text
pull-request to teams, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to teams, sample pull-request (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## issue

### plain

![issue (plain) on teams](teams/issue-plain.svg)

```text
issue to teams, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to teams, sample issue (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"issue","type":"Action.OpenUrl","url":"https://example.org/issue"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![issue (long) on teams](teams/issue-long.svg)

```text
issue to teams, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to teams, sample issue (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"issue","type":"Action.OpenUrl","url":"https://example.org/issue"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### no-body

![issue (no-body) on teams](teams/issue-no-body.svg)

```text
issue to teams, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to teams, sample issue (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"issue","type":"Action.OpenUrl","url":"https://example.org/issue"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- by sample author\n- labels\\: sample labels","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## milestone

### plain

![milestone (plain) on teams](teams/milestone-plain.svg)

```text
milestone to teams, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
milestone to teams, sample milestone (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### pre-release

![milestone (pre-release) on teams](teams/milestone-pre-release.svg)

```text
milestone to teams, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
milestone to teams, sample milestone (pre-release):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![milestone (long) on teams](teams/milestone-long.svg)

```text
milestone to teams, sample milestone (long):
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
… cut here; `herald preview --destination teams --kind milestone --sample long` prints it all
```

```text
milestone to teams, sample milestone (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on teams](teams/milestone-no-body.svg)

```text
milestone to teams, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to teams, sample milestone (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## deployment

### plain

![deployment (plain) on teams](teams/deployment-plain.svg)

```text
deployment to teams, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    **Added**
    
    - a sample change
    - commit sample commit
    - by sample creator
```

```text
deployment to teams, sample deployment (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"environment","type":"Action.OpenUrl","url":"https://example.org/environment"},{"title":"log","type":"Action.OpenUrl","url":"https://example.org/log"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**Added**\n\n- a sample change\n- commit sample commit\n- by sample creator","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.…
… cut here; `herald preview --destination teams --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on teams](teams/deployment-long.svg)

```text
deployment to teams, sample deployment (long):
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
… cut here; `herald preview --destination teams --kind deployment --sample long` prints it all
```

```text
deployment to teams, sample deployment (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"environment","type":"Action.OpenUrl","url":"https://example.org/environment"},{"title":"log","type":"Action.OpenUrl","url":"https://example.org/log"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on teams](teams/deployment-no-body.svg)

```text
deployment to teams, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - commit sample commit
    - by sample creator
```

```text
deployment to teams, sample deployment (no-body):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"environment","type":"Action.OpenUrl","url":"https://example.org/environment"},{"title":"log","type":"Action.OpenUrl","url":"https://example.org/log"}],"body":[{"size":"Large","text":"sample\\-project\\: Sample project 1\\.2\\.0","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"- commit sample commit\n- by sample creator","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"…
… cut here; `herald preview --destination teams --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on teams](teams/report-daily.svg)

```text
report to teams, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    **release\: not ready**
    
    - sample\-owner\/sample\-project\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) failed\: sample\-check and 1 more
    - base branch main of sample\-owner\/sample\-project failed\: sample\-check
    - \(private\)
    - and 1 more
    
    **waiting\-on\-review**
    
    - sample\-owner\/sample\-project\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) Add a sample\: review\-requested\, 15d\, stale
    
    **bumps**
    
    - sample\-package to 1\.1\.0\: 1 open\, 1 green\, 0 failing
    **load**
    - team sample\-team\: 1 requested\, 1 reviewed
    - sample\-area \(paths\)\: 1 requested\, 1 reviewed
    - other\: 1 requested\, 1 reviewed
    **advisories**\: 1 open
    - sample\-owner\/sample\-project ([https://github.com/sample-owner/sample-project/security/dependabot/1](https://github.com/sample-owner/sample-project/security/dependabot/1)) dependency\-scanning high\: A sample advisory\, open\, 0m old
```

```text
report to teams, report daily (sample view):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","body":[{"size":"Large","text":"queue\\: 2 open pull requests\\, 2 stale","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"**release\\: not ready**\n\n- sample\\-owner\\/sample\\-project\\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) failed\\: sample\\-check and 1 more\n- base branch main of sample\\-owner\\/sample\\-project failed\\: sample\\-check\n- \\(private\\)\n- and 1 more\n\n**waiting\\-on\\-review**\n\n- sample\…
… cut here; `herald preview --destination teams --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on teams](teams/nudge-plain.svg)

```text
nudge to teams, sample nudge (plain):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1\.2\.0\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to teams, sample nudge (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample repository\\#​1 has waited sample waited","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Sample project 1\\.2\\.0\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![nudge (long) on teams](teams/nudge-long.svg)

```text
nudge to teams, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1\.2\.0\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to teams, sample nudge (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample repository\\#​1 has waited sample waited","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Sample project 1\\.2\\.0\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## rerun

### plain

![rerun (plain) on teams](teams/rerun-plain.svg)

```text
rerun to teams, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to teams, sample rerun (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"},{"title":"run","type":"Action.OpenUrl","url":"https://example.org/run"}],"body":[{"size":"Large","text":"sample repository\\#​1\\: sample check looks flaky","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","…
… cut here; `herald preview --destination teams --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on teams](teams/rerun-long.svg)

```text
rerun to teams, sample rerun (long):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to teams, sample rerun (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"},{"title":"run","type":"Action.OpenUrl","url":"https://example.org/run"}],"body":[{"size":"Large","text":"sample repository\\#​1\\: sample check looks flaky","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","…
… cut here; `herald preview --destination teams --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on teams](teams/dequeued-plain.svg)

```text
dequeued to teams, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1\.2\.0 left the merge queue at sample left\: sample reason\.
```

```text
dequeued to teams, sample dequeued (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample repository\\#​1 left the merge queue","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Sample project 1\\.2\\.0 left the merge queue at sample left\\: sample reason\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![dequeued (long) on teams](teams/dequeued-long.svg)

```text
dequeued to teams, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1\.2\.0 left the merge queue at sample left\: sample reason\.
```

```text
dequeued to teams, sample dequeued (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"pull","type":"Action.OpenUrl","url":"https://example.org/pull"}],"body":[{"size":"Large","text":"sample repository\\#​1 left the merge queue","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"Sample project 1\\.2\\.0 left the merge queue at sample left\\: sample reason\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

## readiness

### plain

![readiness (plain) on teams](teams/readiness-plain.svg)

```text
readiness to teams, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to teams, sample readiness (plain):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample view is not ready","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"1 still hold the release of sample view back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```

### long

![readiness (long) on teams](teams/readiness-long.svg)

```text
readiness to teams, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to teams, sample readiness (long):
  post:
    POST «secret:HERALD_TEAMS_WEBHOOK»
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json; charset=utf-8
    
    {"attachments":[{"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","actions":[{"title":"milestone","type":"Action.OpenUrl","url":"https://example.org/milestone"}],"body":[{"size":"Large","text":"sample view is not ready","type":"TextBlock","weight":"Bolder","wrap":true},{"text":"1 still hold the release of sample view back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","type":"TextBlock","wrap":true}],"type":"AdaptiveCard","version":"1.0"},"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null}],"type":"message"}
```
