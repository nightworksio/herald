# ADR-0094: An email destination writes one MIME message and sends it by SMTP or a provider's API

**Status:** Accepted; Vercel and Netlify dropped from the hosts of decision 6 by [ADR-0132](0132-herald-serves-no-vercel-or-netlify-function-and-a-release-ships-no-archive-for-either.md); how a part is cut to `max_bytes` extended by [ADR-0137](0137-a-part-fits-where-the-message-its-destination-writes-of-it-is-within-the-destination-s-bound.md)
**Date:** 2026-11-27

## Context

Email reaches people no chat does. herald's outbound ports are `Http`,
fenced to each destination's hosts (ADR-0007 decision 5), and `Sockets`,
which opens WebSocket connections; none carries SMTP. A store kind
declares what its host must offer beyond `Http` (`StoreKind::NEEDS`,
`Offer`), and each host lists what it offers; a destination kind declares
no such need.

What the mail standards and services say:

- SMTP submission: implicit TLS on 465 is preferred over STARTTLS on 587
  (<https://www.rfc-editor.org/rfc/rfc8314.html>); a man in the middle can
  strip `250 STARTTLS`, and after TLS the client sends EHLO again
  (<https://www.rfc-editor.org/rfc/rfc3207.html>); AUTH mechanisms that
  send a password in the clear are not used without TLS
  (<https://www.rfc-editor.org/rfc/rfc4954.html>). Exchange Online turns
  basic-auth SMTP AUTH off by default at the end of December 2026
  (<https://techcommunity.microsoft.com/blog/Exchange/updated-exchange-online-smtp-auth-basic-authentication-deprecation-timeline/4489835>);
  XOAUTH2 takes `https://outlook.office.com/SMTP.Send`, or app-only
  `SMTP.SendAsApp`
  (<https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth>),
  and Google `https://mail.google.com/`
  (<https://developers.google.com/workspace/gmail/imap/xoauth2-protocol>).
- APIs that take a whole message: Graph `sendMail` takes base64 MIME
  (<https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http>);
  Gmail `users.messages.send` takes `raw`
  (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages>);
  SES v2 `SendEmail` takes raw content
  (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html>);
  Mailgun takes `messages.mime`
  (<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime>).
- APIs that take a message's parts: Postmark's `POST /email` takes
  `From`, `To`, `Subject`, `HtmlBody`, `TextBody`, `Headers` as name and
  value pairs, `TrackOpens` and `TrackLinks`, and no whole message
  (<https://postmarkapp.com/developer/api/email-api>, "Send a single
  email"); it does not say whether a `Message-ID` header given there is
  kept. Resend's `POST /emails` takes `from`, `to`, `subject`, `html`,
  `text` and a `headers` object, and no whole message
  (<https://resend.com/docs/api-reference/emails/send-email>); Resend
  gives each message its Message-ID and returns it from
  `GET /emails/:id` and its webhooks, for the next send's `In-Reply-To`
  and `References`
  (<https://resend.com/changelog/message-id-for-sent-emails>, 2026-07-08).
- Threading: `In-Reply-To` is the parent's Message-ID, and `References`
  the parent's References and its Message-ID (RFC 5322 §3.6.4); headers
  hold CR and LF only as CRLF, lines at most 998 characters, folded before
  whitespace, non-ASCII in RFC 2047 encoded-words
  (<https://www.rfc-editor.org/rfc/rfc5322.html>,
  <https://www.rfc-editor.org/rfc/rfc2047.html>);
  multipart/alternative puts the plainest part first
  (<https://www.rfc-editor.org/rfc/rfc2046.html> §5.1.4).

Where a host can open a TCP connection for SMTP, read 2026-11-27:

| Host | How | In-place TLS (STARTTLS) | What is blocked or not known |
|------|-----|-------------------------|------------------------------|
| Actions, `herald server` | the OS's sockets | yes | GitHub documents no port rule for its runners (<https://docs.github.com/en/actions/reference/runners/github-hosted-runners>) |
| Lambda | the OS's sockets | yes | port 25 to public addresses (<https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-resource-limits.html>, "Restriction on email sent using port 25"); 465 and 587 not named |
| Azure | the OS's sockets | yes | port 25 unsupported on PaaS; 587 "isn't restricted in Azure, regardless of the subscription type" (<https://learn.microsoft.com/en-us/troubleshoot/azure/virtual-network/troubleshoot-outbound-smtp-connectivity>) |
| Cloudflare Worker | `connect()` from `cloudflare:sockets` | yes, `secureTransport: "starttls"` and `startTls()` | port 25, Cloudflare's addresses, private addresses (<https://developers.cloudflare.com/workers/runtime-apis/tcp-sockets/>, "Blocked Ports and Destinations") |
| Node, Bun | `node:net`, `node:tls` | yes, `tls.connect({ socket })` (<https://nodejs.org/api/tls.html>) | none documented; Bun's `node:tls` is "partially implemented" (<https://bun.com/docs/runtime/nodejs-compat>) |
| Deno | `Deno.connect`, `Deno.connectTls`, `Deno.startTls` (<https://docs.deno.com/api/deno/~/Deno.startTls>) | yes | `--allow-net`; Deno Deploy's port rules are not documented |
| Vercel | a Node.js function | yes | port 25 only (<https://vercel.com/kb/guide/serverless-functions-and-smtp>); the Edge runtime has no `node:net` (<https://vercel.com/docs/functions/runtimes/edge>) |
| `wasi:http` component | none | no | the `wasi:http/proxy` world imports no `wasi:sockets` (<https://github.com/WebAssembly/wasi-http/blob/main/wit/proxy.wit>) |
| Spin | not documented | not known | its manifest's `allowed_outbound_hosts` names HTTP, Redis, MySQL and PostgreSQL only (<https://spinframework.dev/v3/manifest-reference>) |
| Fastly Compute | none documented | not known | no TCP socket API in its documentation |
| Netlify | a Node.js function, where herald's deploy already reaches Postgres through `pg` (`deploy/netlify/functions/herald.mjs`) | yes, as Node | Netlify documents no port rule |

## Decision

1. **`kind = "email"`, in `herald-dest-email`, writes one RFC 5322
   message** and `transport` decides how it leaves.
2. **The message.**
   - `Subject`: the rendered title, every control character removed, one
     line, RFC 2047-encoded where it is not ASCII, folded at 78.
   - `Message-ID: <hex(announcement marker)@<from domain>>`; each later
     part carries `In-Reply-To` and `References`, so the destination
     threads by replies.
   - `Auto-Submitted: auto-generated`, which RFC 3834 §5.2 gives
     "messages generated by automatic (often periodic) processes"
     (<https://www.rfc-editor.org/rfc/rfc3834.html>).
   - multipart/alternative: text/plain, then text/html from the sanitised
     HTML path Matrix uses (ADR-0004), links to the web or mail only, URLs
     shown. No image, no remote resource, no style from event text.
   - Addresses (`from`, `reply_to` on the table; `to`, `cc`, `bcc` on a
     route) and display names come from the config alone, parsed as it
     loads; no event text reaches a header but the encoded subject.
     An address is a dot-atom local part of at most 64 bytes and an ASCII
     domain of host-name labels, at most 254 bytes in all (RFC 5321
     §4.5.3.1); the quoted local part RFC 5321 §4.1.2 says to avoid is
     refused, and an international domain is written in its `xn--` form.
     `utf8_addresses = true` lets a local part hold characters beyond
     ASCII (SMTPUTF8, RFC 6531), written in UTF-8 in the header (RFC
     6532), none a control, a space, or a format character that hides or
     reorders text; it is taken only on a transport whose provider
     documents such addresses, read 2026-11-28: Mailgun's HTTP API
     (<https://documentation.mailgun.com/docs/mailgun/user-manual/internationalization/internationalization>),
     and SMTP, where the server offers `SMTPUTF8` in its `EHLO` answer,
     which herald checks before `MAIL FROM` and refuses a server without.
     SES takes ASCII alone
     (<https://docs.aws.amazon.com/ses/latest/dg/send-email-raw.html>), and
     the Gmail and Graph APIs document no such address, so each refuses
     the setting as the config loads, and an address beyond ASCII is
     refused where the setting is off.
     A display name holds at most 256 bytes and no control character,
     line separator, quote, backslash or angle bracket. Every address is
     written between angle brackets.
   - A route names at least one recipient and at most 100, the fewest an
     SMTP server must take (RFC 5321 §4.5.3.1.8), each address once; a
     `bcc` address stands in the envelope alone, never in a field, except
     where `blind_copies` below says otherwise.
   - The first part's id is `<marker@domain>`, part N's `<marker.N@domain>`;
     each later part's `In-Reply-To` and `References` name the first.
   - The message is 7-bit text in CRLF lines. A subject or name that is not
     printable ASCII, or reads as an encoded-word, is written as UTF-8 Q
     encoded-words, each line holding one at most 76 characters (RFC 2047
     §2, §5); other lines fold at 78 (RFC 5322 §2.1.1). Each body is UTF-8
     in quoted-printable (RFC 2045 §6.7), so no transport needs 8BITMIME
     (RFC 6152), and the boundary `=_herald` holds `=_`, which no
     quoted-printable body holds. `Date` is written in UTC.
   - One message per announcement, at most `max_bytes` (256 KiB where
     absent).
3. **Transports that carry the whole message.**
   - `"smtp"`: `host`; `tls = "implicit"` (the default, port 465) or
     `"starttls"` (port 587), `port` to change either. STARTTLS is
     required where named: a server that does not offer it is refused,
     herald never sends in the clear, writes no secret before the upgrade,
     and sends EHLO again after TLS; a server that sends anything after
     its answer to STARTTLS before TLS begins is sent nothing more, since
     someone between may have added it (RFC 3207 §6). Bytes sent then
     that herald has not yet read stay with the platform: the native
     binary's TLS and Node's (`node:tls` takes over the socket's own
     handle) read them as the TLS handshake, which refuses them, as do
     Deno's and workerd's public sources; a Worker's `startTls()` runs in
     Cloudflare's network, whose code is not public and whose page does
     not say, Deno Deploy's runtime and Bun's partly implemented
     `node:tls` are not verified, so doctor notes a destination upgrading
     in place on the Worker, Deno and Node layers and the guide names
     `tls = "implicit"` the one to use there. Each reply is read
     whole within `[http] total` of the command it answers, at most 16
     KiB in at most 128 lines. A plain session, `tls = "none"` (port
     25), is allowed only to a loopback host the config names, for
     fixtures (ADR-0007). EHLO names `hello`, the domain of `from` where
     unset. `auth = "plain"` (the default) or `"login"` with `username`
     and `password = { secret }`; or `"xoauth2"` with
     `oauth = "microsoft"`, `tenant`, `client_id`,
     `client_secret = { secret }` and Microsoft's `cloud`, for the
     resource `https://outlook.office365.com` Microsoft's page names
     for the client credentials grant, or `resource` in any other cloud,
     whose resource that page does not name; or `oauth = "google"` with a
     refresh token or a Workspace service account, as `"gmail"` takes
     them, for the scope `https://mail.google.com/`. With XOAUTH2,
     `username` is the mailbox, the address of `from` where unset. A
     user name holds at most 255 bytes and no control character (RFC
     4616 §2). A server's answer is named by its code and enhanced status
     code alone, never by its text; a 4xx answer is waited on. A step's
     message is sent to none of its recipients where the server refuses
     one, named by place; `SIZE` in the `EHLO` answer is kept to before
     `MAIL FROM`.
   - `"graph"` (Microsoft 365, with `cloud` for each Graph cloud),
     `"gmail"`, `"ses"` (`region`, GovCloud among them) and `"mailgun"`
     (its region's host): the message as each takes it, over `Http` to the
     provider's documented hosts alone. The sign-ins Gmail, Graph and the
     Teams bot share, Microsoft's clouds and the token each holds in
     memory alone, are one crate's, `herald-oauth`.
   - `"gmail"`: `users.messages.send` as a simple upload
     (`uploadType=media`, `message/rfc822`) for the user `me`, at most
     36,700,160 bytes, the `maxSize` of Gmail's discovery document
     (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send>,
     <https://gmail.googleapis.com/$discovery/rest?version=v1>). Its token
     comes either way, each a setting:
     a refresh token (`client_id`, `client_secret` where the client has
     one, `refresh_token`) exchanged at `https://oauth2.googleapis.com/token`
     (<https://developers.google.com/identity/protocols/oauth2/web-server>),
     or a Workspace service account (`service_account`, `private_key`,
     `user` where not `from`'s address) whose RS256 assertion for the
     scope `gmail.send`, lasting an hour, is signed through herald's
     signer and exchanged there
     (<https://developers.google.com/identity/protocols/oauth2/service-account>).
     Google documents no other Gmail host. An answer is named by its
     status alone; 429 is waited on. Doctor asks for a token alone, and
     says of a service account that domain-wide delegation acts for any
     user of the domain with each scope delegated to it.
   - `"graph"`: `POST /v1.0/users/{user}/sendMail` with the message in
     base64 as `text/plain`, answered 202 with no body
     (<https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http>),
     at most `request_bytes`, 3,000,000 bytes where unset, read from
     "under 3 MB" for a single request
     (<https://learn.microsoft.com/en-us/graph/outlook-large-attachments>),
     and never more than 150,000,000, the largest message size limit an
     Exchange Online administrator sets
     (<https://learn.microsoft.com/en-us/office365/servicedescriptions/exchange-online-service-description/exchange-online-limits>).
     The app signs in with the client credentials grant (`tenant`,
     `client_id`, `client_secret`) for `<graph host>/.default`; `cloud` is
     `public` (Office 365 GCC among it), `gcc-high`, `dod` or `china`, each
     its own sign-in and Graph host
     (<https://learn.microsoft.com/en-us/graph/deployments>). An answer is
     named by its status and Graph's error code alone. Doctor asks for a
     token alone, and says an app granted `Mail.Send` as an application
     may send as any user of its tenant unless RBAC for Applications in
     Exchange Online scopes it
     (<https://learn.microsoft.com/en-us/exchange/permissions-exo/application-rbac>).
   - Gmail sends to the recipients its `To`, `Cc` and `Bcc` fields name,
     and Graph takes the message alone, so neither carries a blind copy
     beside it. `blind_copies` on their table is `"refuse"` where unset: a route naming `bcc` is
     refused as the config loads; `"separate"`: `to` and `cc` get one
     message, and each `bcc` address a message of its own naming it alone
     in its `Bcc` field; or `"header"`: one message naming every blind
     copy in its `Bcc` field, relying on the provider to remove the field.
     The settings reference and doctor say that a provider which does not
     remove it shows every recipient the blind copies; it is never the
     default. SES and Mailgun carry blind copies beside the message and
     refuse the key.
   - A route's `separately = true` sends each recipient a message of its own naming it
     alone, a `bcc` one in its `Bcc` field where the transport reads
     fields alone; one message goes to all where unset.
   - A step that sends several messages and fails after its first sends
     nothing more and is
     refused, naming by place, such as `to[1]` or `bcc[0]`, who received
     it and who missed it, never an address; nothing is sent again. Every
     message of the step is written before the first is sent, so one too
     long sends none.
   - `"ses"`: `SendEmail` of SES's API version 2 with the whole message in
     base64 as `Content.Raw.Data`, its sender as `FromEmailAddress`, `to`,
     `cc` and `bcc` in `Destination`'s lists, so a blind copy stands beside
     the message alone, and `ConfigurationOverrides.Tracking` turning open
     and click tracking off for every message
     (<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html>,
     <https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_TrackingConfigurationOverrides.html>).
     Each request is signed with AWS Signature Version 4 by herald's one
     signer (`herald-aws`), for the service `ses`, over its host, its date,
     its media type and a session token where one is named; the secret
     access key leaves the signer only as the signature. `region` names one
     of the regions AWS lists an SES endpoint for, `fips = true` its FIPS
     endpoint where AWS lists one, `dual_stack = true` its endpoint under
     `api.aws`, and `endpoint` any other base URL, such as a VPC
     endpoint's (<https://docs.aws.amazon.com/general/latest/gr/ses.html>);
     the request reaches that endpoint alone and follows no redirect. The
     key's id and secret are `AWS_ACCESS_KEY_ID` and
     `AWS_SECRET_ACCESS_KEY` where unnamed, and a session token is read only
     where `session_token` names it. A route names at most the 50
     recipients SES takes in one message, and `max_bytes` at most
     30,000,000, the 40 MB SES takes once in base64
     (<https://docs.aws.amazon.com/ses/latest/dg/quotas.html>). An answer is
     named by the error its REST JSON protocol names alone, never by its
     message; `ThrottlingException` and 429 are waited on. Doctor asks
     `GetAccount`, which sends nothing, and says where the account's
     sending is paused or it is in SES's sandbox.
   - `"mailgun"`: `messages.mime` with the whole message as a file of a
     `multipart/form-data` form and each address of its envelope, `to`,
     `cc` and `bcc`, as a `to` field beside it, so a blind copy stands
     beside the message alone, and `o:tracking-clicks` and
     `o:tracking-opens` `no` on every message
     (<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime>);
     `require_tls = true` sends `o:require-tls` `yes` too, so Mailgun
     delivers each message over TLS alone or not at all, where unset or
     false no such option is sent (Mailgun's default, `no`, falls back
     to plaintext). `region = "us"` reaches `api.mailgun.net`, `"eu"`
     `api.eu.mailgun.net` and `"au"` `api.au.mailgun.net`, the hosts
     Mailgun lists for the region a domain is made in
     (<https://documentation.mailgun.com/docs/mailgun/api-reference/api-overview>);
     `domain` names the domain it sends as, and `api_key` the secret
     holding a key, sent as the password of the user `api` to that host
     alone, no redirect followed. `max_bytes` is at most the 25 MB
     Mailgun takes, read as 25,000,000 bytes
     (<https://documentation.mailgun.com/docs/mailgun/user-manual/sending-messages/send-http>);
     Mailgun documents no recipient limit below herald's 100. An answer is
     named by its status alone, never by its message; 429 and 420, the
     status Mailgun gives a domain over its recipients' rate, are waited
     on. Doctor reads the domain (`GET /v4/domains/{name}`), which sends
     nothing, and says where it is disabled or a sandbox; a domain sending
     key may only send
     (<https://documentation.mailgun.com/docs/mailgun/api-reference/authentication>),
     so where the key may not read the domain doctor says whether it sends
     is not asked.
   - A route's `to`, `cc` and `bcc` each take a list of addresses, or one
     address as text.
   - `herald preview --format wire` shows each address as the config writes
     it, and each credential as a placeholder, as every destination's; an
     SMTP session as each line herald writes, a credential by its
     secret's name.
4. **Postmark and Resend are senders of a message's parts**, not of the
   message herald writes. herald gives each the subject, the text and
   HTML bodies, the addresses and its own headers, and the provider
   assembles the MIME message. What differs from the senders of herald's
   complete message:
   - the provider writes the multipart body, so herald's golden MIME is
     not what is sent; the parts are;
   - Resend threads on Resend's own Message-ID: after each send herald
     reads it back (`GET /emails/{id}`, one more request a part) and names
     it in the next part's `In-Reply-To` and `References`;
   - Postmark does not thread: each part is a message of its own, and
     each is sent with `TrackOpens` false and `TrackLinks` `"None"`;
   - doctor names both differences for a route through either.

   Postmark takes the server token in `server_token` and the stream in
   `message_stream`; Resend takes its key in `api_key`, as Mailgun does,
   and is sent an idempotency key of the announcement's marker, the part
   and the message's place among the step's messages, so a step sent
   again within Resend's 24 hours is not sent twice. Each is reached at
   its own host, or at `endpoint` where the table names one, as Amazon
   SES is.
5. **A new port, `Streams`, opens an outbound TCP connection** to a host
   and port the destination names and nothing else, upgrades it to TLS in
   place or opens it with TLS, and verifies the certificate against the
   host. It carries bytes; the SMTP dialogue is sans-IO in
   `herald-dest-email`. `Offer` gains `Streams`; a destination's options
   name the host and port they connect to (`streams_to`), as a store
   kind names what it needs (`StoreKind::NEEDS`), since one email kind
   needs `Streams` by SMTP and nothing beyond `Http` through an API. Each
   route's `Streams` reach that host and port alone (ADR-0007). The
   native binary's connections trust the Mozilla roots and `[http]
   ca_file`, and do not go through `[http] proxy`.
6. **SMTP on every host that can open a connection.** `Offer::Streams` is
   on Actions, `herald server`, Lambda, Azure, Cloudflare Workers
   (`cloudflare:sockets` through the JavaScript shim), Node and Bun
   (`node:net` and `node:tls`), Deno (`Deno.connect` and `Deno.startTls`),
   Vercel and Netlify (Node.js functions). It is not on `wasi:http` hosts,
   whose world has no sockets, nor on Spin and Fastly, whose documentation
   names no outbound TCP for what herald runs there. Doctor says per host whether
   SMTP is offered, names port 25 where the host blocks it (Workers,
   Lambda, Azure, Vercel), says where a host documents no port rule (Deno
   Deploy, Netlify), notes STARTTLS where the platform's upgrade in place
   is not verified (Worker, Deno, Node), and points a host without SMTP at
   the API transports, which run on every host.
7. **Privacy (ADR-0067).** herald cannot read who reads an address, so a
   private announcement goes to an email route only where the route says
   `private = true`, the operator's word, and every recipient of the route
   is written in the config. Doctor lists each such route as the
   operator's statement, not herald's check.
8. **Doctor `--online`.** SMTP: connect, TLS, EHLO, AUTH, QUIT, before any
   `MAIL FROM`, so nothing is sent. The API transports: the token or
   credential request alone; a probe is handed herald's signer, which a
   service account's sign-in signs with.
9. **This extends** ADR-0001's ports with `Streams`, ADR-0024's host
   offers with `Offer::Streams`, and ADR-0004's dialects with email.

## Alternatives

| Option | Why not |
|--------|---------|
| **SMTP alone** | Hosts without sockets and teams on Microsoft 365, Gmail or SES would have no way in. |
| **An SMTP session as the port** | The protocol would be written once per host shim; a byte stream keeps it in one sans-IO crate. |
| **SMTP on the native binary first** | Workers, Node, Bun, Deno and Vercel open connections today; leaving them out would make the API transports the only way on hosts that need none. |
| **Postmark and Resend as transports** | Neither carries herald's own message, so threading and the body would not be herald's on them. |
| **Opportunistic STARTTLS** | A stripped `STARTTLS` would send the password and the message in the clear. |

## Consequences

- Email threads the same way on every transport herald offers.
- A host's SMTP reach is in `herald doctor --layer`, with the port rules
  its provider documents.
- Private announcements by email go only to addresses the operator wrote.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): ports; extended here
- [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md): dialects
- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): hosts a destination reaches
- [ADR-0024](0024-a-host-is-described-once-and-every-driver-composes-through-one-composition.md): what a host offers
- [ADR-0067](0067-a-view-shows-its-repositories-advisories-to-private-routes-alone.md): private places
- [ADR-0132](0132-herald-serves-no-vercel-or-netlify-function-and-a-release-ships-no-archive-for-either.md): no Vercel or Netlify function
