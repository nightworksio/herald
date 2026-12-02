# ADR-0112: A Teams bot signs in under its own tenant unless its registration is for every tenant

**Status:** Accepted; supersedes in part [ADR-0093](0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md) decision 3, whose `tenant` default it replaces
**Date:** 2026-12-02

## Context

Under [ADR-0093](0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md)
decision 3, a bot whose table names no `tenant` signs in under
`botframework.com`. Microsoft's Bot Connector authentication page gives
that tenant on its multi-tenant tab, `POST
https://login.microsoftonline.com/botframework.com/oauth2/v2.0/token`, and
on its single-tenant tab the bot's own: `POST
https://login.microsoftonline.com/MICROSOFT-TENANT-ID/oauth2/v2.0/token`,
"replacing MICROSOFT-APP-ID, MICROSOFT-APP-PASSWORD and
MICROSOFT-TENANT-ID with the bot's AppID, password and tenant Id that you
obtained when you registered your bot with the Bot Service"
([Bot Connector authentication](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0)).
The registration page says "Multi-tenant bot creation will be deprecated
after July 31, 2025", "Existing multi-tenant bots will continue to
function", and "use single-tenant or user-assigned managed identity going
forward"; a single-tenant bot's `MicrosoftAppTenantId` is "The bot's app
tenant ID", a multi-tenant bot's "Not applicable"
([Register a bot](https://learn.microsoft.com/en-us/azure/bot-service/bot-service-quickstart-registration?view=azure-bot-service-4.0)).
herald's first run tells the operator to create a single-tenant bot, so a
table written as it says, with `tenant` left out, signed in under the
wrong tenant. For GCC High and DoD, Microsoft gives
`ToChannelFromBotLoginUrl` as
`https://login.microsoftonline.us/MicrosoftServices.onmicrosoft.us`
([Azure Government](https://learn.microsoft.com/en-us/azure/bot-service/how-to-deploy-gov-cloud-high?view=azure-bot-service-4.0)).

## Decision

1. **`registration`, `single-tenant` by default.** A bot's table takes
   `registration = "single-tenant" | "multi-tenant"`. Single-tenant, the
   default, signs in under `tenant`, which it needs: a table naming
   neither `tenant` nor `registration = "multi-tenant"` is refused,
   naming both fixes.
2. **Multi-tenant signs in under its cloud's tenant**: `botframework.com`
   in the public cloud and `MicrosoftServices.onmicrosoft.us` in GCC High
   and DoD, as the pages above give them. `tenant`, where given beside
   it, is the tenant a button that acts is pressed in (ADR-0093) and no
   sign-in tenant.
3. **`login` stays a setting** for any other sign-in service, as ADR-0093
   decision 5 keeps every host.
4. **`herald import`** asks the tenant beside the App ID, `--tenant`, and
   writes it.

## Alternatives

| Option | Why not |
|--------|---------|
| **Keep `botframework.com` as the default** | A bot made as the first run says would sign in under a tenant it is not registered for. |
| **`tenant` alone, required** | An existing multi-tenant bot's operator would have to know the cloud's Bot Framework tenant by name; `registration` names the choice Microsoft's portal shows. |
| **A user-assigned managed identity** | It takes its token from the Azure host it runs on, and herald signs in with a client secret wherever it runs. |

## Consequences

| Threat | What holds |
|--------|------------|
| A bot signing in under a tenant it is not registered for | The default is the single-tenant form the first run asks for, and a table without its tenant is refused before anything is sent |
| A multi-tenant bot made before the deprecation | `registration = "multi-tenant"` keeps it working |

## Related

- [ADR-0093](0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md): the Teams destination; decision 3 superseded in part here
- [ADR-0097](0097-an-import-reads-what-it-may-maps-what-has-an-equivalent-names-what-has-none-and-writes-secret-names-only.md): `herald import`
- [ADR-0100](0100-a-generated-page-names-every-permission-host-and-record-herald-uses-and-doctor-names-this-config-s.md): the permissions page
