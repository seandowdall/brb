# BRB Agent Notes

## Product North Star

BRB should make billing setup feel deterministic and retryable for developers and
agents. Setup commands should turn billing intent into one stable result: project,
app, entitlement, products, offering, SDK config, provider setup status, and clear
next steps.

Missing provider prerequisites should not make BRB setup fail when mock billing can
work. Treat this as BRB setup complete, provider setup pending, and mock billing
ready.

## Idempotency

Mutating setup flows must be idempotent. Retrying the same logical operation must
not create duplicate projects, apps, entitlements, products, offerings, provider
connections, mock transactions, or provider resources.

Prefer stable natural keys where possible, such as owner plus project key, project
plus platform plus bundle ID, app plus entitlement key, app plus product key, app
plus offering key, and app plus provider.

For orchestration-style POST endpoints, add explicit idempotency keys once natural
keys are not enough to safely retry partial or ambiguous failures.

## CLI Behavior

Agent-facing commands should be non-interactive by default. When `--json` is
available, missing information or blocked prerequisites should return structured
errors and next commands instead of vague failure text.

`brb init ios` should converge on one setup for a bundle ID and subscription
intent. Without provider credentials, it should return a mock-ready setup and the
provider connection/apply plan.
