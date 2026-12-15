## Why

A durable symbol query currently checks a selected Git edge against its
declaring package only. An ordinary load of the same graph also consults the
application lock. These consumers should not disagree about a selected
transitive commit.

## What Changes

- Keep the declaring package lock mandatory. For a transitive Git import,
  treat a matching application row as a second constraint, never a fallback.
- Reuse validated lock inputs and the ordinary exact name/origin comparison.
  Reject conflicts before accessing the selected leaf checkout.
- Cover the source query, provenance writer and verification against authorized
  source with an isolated, offline Windows consumer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `package-registry-git`: bind durable queries to matching transitive application pins.

## Impact

Only strict identity consumers gain an additional rejection for inconsistent
locks. No new CLI option, wire format, Git acquisition mode, migration of IDs
or change to the ordinary loader's pin policy.
