## Why

The finite protected App experiment runs real Wang entry code behind the
existing owner but is not available to a native application consuming
Wang as a library.

## What Changes

- Prepare a separate opt-in Win64/MSVC versioned C session.
- Require the caller to furnish trust and ownership through the existing
  authenticated provider contract. Offer a pure public-configuration helper
  for deriving the exact lookup identity before out-of-band provisioning.
- Prepare an independent C first-install, hot-replacement and enrolled
  cold-open fixture.

## Capabilities

### New Capabilities

### Modified Capabilities

- `distribution`: expose the bounded finite protected consumer.

## Impact

No ordinary embedding ABI, CLI, shipping trust provider, native ROLE/ON,
automated rollback, or durable state-restore behavior changes.
