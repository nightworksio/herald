# email

## release

### plain

![release (plain) on email](email/release-plain.svg)

```text
release to email, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
release to email, sample release (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample plain --format wire` prints it all
```

### pre-release

![release (pre-release) on email](email/release-pre-release.svg)

```text
release to email, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
release to email, sample release (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample pre-release --format wire` prints it all
```

### long

![release (long) on email](email/release-long.svg)

```text
release to email, sample release (long):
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
… cut here; `herald preview --destination email --kind release --sample long` prints it all
```

```text
release to email, sample release (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on email](email/release-no-body.svg)

```text
release to email, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to email, sample release (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample no-body --format wire` prints it all
```

## package-version

### plain

![package-version (plain) on email](email/package-version-plain.svg)

```text
package-version to email, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
package-version to email, sample package-version (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind package-version --sample plain --format wire` prints it all
```

### pre-release

![package-version (pre-release) on email](email/package-version-pre-release.svg)

```text
package-version to email, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
package-version to email, sample package-version (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogPT9VVEYtOD9RP3NhbXBsZS1wcm9qZWN0X3NhbXBsZV9wYWNrYWdlX3YxPTJFMj0yRTAtcmM9MkUxXz1DMj1CN18/PQ0KID0/VVRGLTg/…
… cut here; `herald preview --destination email --kind package-version --sample pre-release --format wire` prints it all
```

### long

![package-version (long) on email](email/package-version-long.svg)

```text
package-version to email, sample package-version (long):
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
… cut here; `herald preview --destination email --kind package-version --sample long` prints it all
```

```text
package-version to email, sample package-version (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on email](email/package-version-no-body.svg)

```text
package-version to email, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to email, sample package-version (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind package-version --sample no-body --format wire` prints it all
```

## feed-entry

### plain

![feed-entry (plain) on email](email/feed-entry-plain.svg)

```text
feed-entry to email, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry's text.
```

```text
feed-entry to email, sample feed-entry (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind feed-entry --sample plain --format wire` prints it all
```

### long

![feed-entry (long) on email](email/feed-entry-long.svg)

```text
feed-entry to email, sample feed-entry (long):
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
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination email --kind feed-entry --sample long` prints it all
```

```text
feed-entry to email, sample feed-entry (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on email](email/message-plain.svg)

```text
message to email, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says.
```

```text
message to email, sample message (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIG1lc3NhZ2UNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind message --sample plain --format wire` prints it all
```

### long

![message (long) on email](email/message-long.svg)

```text
message to email, sample message (long):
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
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination email --kind message --sample long` prints it all
```

```text
message to email, sample message (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIG1lc3NhZ2UNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on email](email/run-plain.svg)

```text
run to email, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to email, sample run (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample plain --format wire` prints it all
```

### long

![run (long) on email](email/run-long.svg)

```text
run to email, sample run (long):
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
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination email --kind run --sample long` prints it all
```

```text
run to email, sample run (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on email](email/run-no-body.svg)

```text
run to email, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to email, sample run (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample no-body --format wire` prints it all
```

## alert

### plain

![alert (plain) on email](email/alert-plain.svg)

```text
alert to email, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to email, sample alert (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample plain --format wire` prints it all
```

### long

![alert (long) on email](email/alert-long.svg)

```text
alert to email, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to email, sample alert (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample long --format wire` prints it all
```

## pull-request

### plain

![pull-request (plain) on email](email/pull-request-plain.svg)

```text
pull-request to email, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to email, sample pull-request (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample plain --format wire` prints it all
```

### long

![pull-request (long) on email](email/pull-request-long.svg)

```text
pull-request to email, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to email, sample pull-request (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample long --format wire` prints it all
```

## issue

### plain

![issue (plain) on email](email/issue-plain.svg)

```text
issue to email, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to email, sample issue (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IElzc3VlICMzIGNsb3NlZDogQSBzYW1wbGUgaXNzdWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind issue --sample plain --format wire` prints it all
```

### long

![issue (long) on email](email/issue-long.svg)

```text
issue to email, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to email, sample issue (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IElzc3VlICMzIGNsb3NlZDogQSBzYW1wbGUgaXNzdWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind issue --sample long --format wire` prints it all
```

## milestone

### plain

![milestone (plain) on email](email/milestone-plain.svg)

```text
milestone to email, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to email, sample milestone (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample plain --format wire` prints it all
```

### pre-release

![milestone (pre-release) on email](email/milestone-pre-release.svg)

```text
milestone to email, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to email, sample milestone (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample pre-release --format wire` prints it all
```

### long

![milestone (long) on email](email/milestone-long.svg)

```text
milestone to email, sample milestone (long):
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
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination email --kind milestone --sample long` prints it all
```

```text
milestone to email, sample milestone (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on email](email/milestone-no-body.svg)

```text
milestone to email, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to email, sample milestone (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample no-body --format wire` prints it all
```

## deployment

### plain

![deployment (plain) on email](email/deployment-plain.svg)

```text
deployment to email, sample deployment (plain):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    Deployment finished successfully.
    
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample-author
```

```text
deployment to email, sample deployment (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on email](email/deployment-long.svg)

```text
deployment to email, sample deployment (long):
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
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination email --kind deployment --sample long` prints it all
```

```text
deployment to email, sample deployment (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on email](email/deployment-no-body.svg)

```text
deployment to email, sample deployment (no-body):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample-author
```

```text
deployment to email, sample deployment (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on email](email/report-daily.svg)

```text
report to email, report daily (sample view):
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
report to email, report daily (sample view):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on email](email/nudge-plain.svg)

```text
nudge to email, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind nudge --sample plain --format wire` prints it all
```

### long

![nudge (long) on email](email/nudge-long.svg)

```text
nudge to email, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind nudge --sample long --format wire` prints it all
```

## rerun

### plain

![rerun (plain) on email](email/rerun-plain.svg)

```text
rerun to email, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to email, sample rerun (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on email](email/rerun-long.svg)

```text
rerun to email, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to email, sample rerun (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on email](email/dequeued-plain.svg)

```text
dequeued to email, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLW93bmVyL3NhbXBsZS1wcm9qZWN0IzEgbGVmdCB0aGUgbWVyZ2UgcXVldWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind dequeued --sample plain --format wire` prints it all
```

### long

![dequeued (long) on email](email/dequeued-long.svg)

```text
dequeued to email, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLW93bmVyL3NhbXBsZS1wcm9qZWN0IzEgbGVmdCB0aGUgbWVyZ2UgcXVldWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind dequeued --sample long --format wire` prints it all
```

## readiness

### plain

![readiness (plain) on email](email/readiness-plain.svg)

```text
readiness to email, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample plain --format wire` prints it all
```

### long

![readiness (long) on email](email/readiness-long.svg)

```text
readiness to email, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    Content-Type: application/json
    Accept: application/json
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/20261031/eu-west-1/ses/aws4_request, SignedHeaders=accept;content-type;host;x-amz-date, Signature=
    
    {"FromEmailAddress":"releases@example.org","Destination":{"ToAddresses":["team@example.org"]},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample long --format wire` prints it all
```
