## Why

[The current package tests](../../../crates/wang-core/stdlib/tests/baseenc.test.wang) have useful short vectors. Their 256-byte check calls the encoder to build its own expectation in two modes. A matched encoder and decoder can agree on the wrong wire bytes. The other six modes have no complete octet oracle there.

## What changes

Add a standalone Wang consumer with fixed wire expectations in all eight modes, a host-independent bit-string recipe and a bounded Windows comparison plan for both the new corpus and the existing inventory example. This is evidence work for the Base part of PLAN E03, not a new codec.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-baseenc`: specify the independent evidence required for the existing canonical spellings and byte-window results. No public behavior change.

## Impact

Only [the test input](../../../tests/fixtures/baseenc-vectors.wang) and this proposal. No changes to the package, compiler, runtime, consumer, public API, module policy, manifest flags, archive format or default options. No migration.
