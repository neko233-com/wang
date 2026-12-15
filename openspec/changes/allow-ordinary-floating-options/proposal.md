## Why

A missing scalar physics or animation sample differs from an observed zero or NaN. The ordinary inline Option carrier currently covers bool and integers, but not scalar floats.

## What Changes

- Admit ordinary checked synchronous `Option<float32>` and `Option<float64>` values, using the existing one-word and split-word private layouts.
- Preserve the payload's floating value through Some, calls and matched bindings. Equality compares presence first and then ordinary same-width floating equality.
- Preserve all existing Result, reference, storage, erasure, generic, task and ABI exclusions and the existing bit-helper NaN policy.

## Impact

- Specs: language-core.
- Shared checked Option, VM carrier and Win64 native bit operations; no public ABI, parser, C objects or runtime allocator changes.
