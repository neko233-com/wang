## Why

A new required field can be legal release evolution while making old saves unreadable. The preflight tells a product what is absent, but it cannot manufacture that value. An explicit adjacent migration lets the product provide it without weakening the reader.

## What Changes

- Accept two checked declarations and two complete records for exactly one adjacent step with an added field.
- Reuse canonical wire validation and encoding. Retained IDs always take precedence over the seed.
- Offer an additive C API with caller-owned output and an independent bounded C consumer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `portable-records`: explicit adjacent required-field additions.

## Impact

The core record codec, embedding wrapper and C header, a standalone C test, portable-record documentation and this specification. No wire/layout version change, automatic upgrade, persistent file action, VM publication or new dependency.
