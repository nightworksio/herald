# ADR-0135: `herald lambda` reads its secrets from the one Secrets Manager secret its template names

**Status:** Accepted; extends decision 1 of [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md); decision 3 amended in place on 2026-12-10 by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md)
**Date:** 2026-12-06

## Context

`herald lambda` (ADR-0017) reads each secret a config names as every native
process does: from its environment, from the file a `<NAME>_FILE` variable
names, or from `HERALD_SECRETS_DIR` (ADR-0009). A Lambda function has no
file of its own to put a secret in, so its secrets sat in the function's
environment variables, where anyone who may read the function's
configuration reads them, and where `deploy/lambda/template.yaml` gave no
way to set them at all. AWS's own store for such values is Secrets Manager,
read with the function's role.

## Decision

1. **The template takes one secret.** `deploy/lambda/template.yaml` takes
   the parameter `Secrets`, the ARN of one Secrets Manager secret, sets it
   as the function's `HERALD_SECRETS_ARN`, and grants the function's role
   `secretsmanager:GetSecretValue` on that ARN and no other.
2. **The secret is one JSON object.** Its `SecretString` holds each
   secret's name and its text, such as `{"HERALD_WEBHOOK": "..."}`. Any
   other shape, or a value that is not text, stops the function, naming the
   secret's ARN and the name, never a value.
3. **It is read once, before the first invocation.** Where
   `HERALD_SECRETS_ARN` is set, `herald lambda` asks Secrets Manager for the
   secret with the function's role, signed with Signature Version 4 at the
   function's region, before it takes an invocation, and keeps what it
   holds for the life of the process. Where the secret cannot be read, the
   function stops before it takes an invocation, saying Secrets Manager's
   answer and its error's type. An `AWS_REGION`, or an endpoint the
   `AWS_ENDPOINT_URL` variables name, that no request can be signed for
   (ADR-0143 decision 8) stops it the same way, before anything is asked,
   saying which and why.
4. **It is one more way a secret is given.** A secret it holds is read as
   one in the environment is; a secret it holds that is also given another
   way is refused as given twice, as ADR-0009 refuses any such secret.
5. **Without it, nothing changes.** Without `HERALD_SECRETS_ARN` the
   function reads its secrets as before.
6. **doctor reads it online.** `herald doctor --online`, where
   `HERALD_SECRETS_ARN` names a secret, reads it as the function does, with
   the AWS credentials and region in doctor's own environment, and checks
   the secrets it holds as it checks those in the environment; where it
   cannot be read, that is a gap naming why. Offline, doctor does not
   read it.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Environment parameters in the template** | Each secret becomes a parameter and a variable, readable by anyone who may read the function's configuration or the stack's parameters. |
| **One Secrets Manager secret per herald secret** | Each would be a parameter and a grant of its own, and a config naming another secret would need the template changed. |
| **Reading the secret at each invocation** | Every invocation would wait on, and pay for, a request whose answer has not changed. |
| **The AWS Parameters and Secrets Lambda Extension** | A layer of AWS's own runs beside herald and serves the secret on a local port, one more process and artefact to trust where herald already signs its own requests. |

## Consequences

- A Lambda deployment's secrets stay out of its configuration, and its role
  reads the one secret the stack names.
- A secret changed in Secrets Manager reaches a function when it next
  starts.
- `herald doctor --online` checks a Lambda's secrets from wherever the
  operator holds AWS credentials that may read the secret.
- The live check of the Lambda deploys the template with a secret of its
  own (ADR-0120).

## Related

- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the ways a native process reads a secret, and a secret given twice
- [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md): `herald lambda` as the function's custom runtime
- [ADR-0120](0120-a-release-is-checked-against-the-real-services-each-outcome-read-back-through-the-service-s-own-api.md): the live check that deploys the template
