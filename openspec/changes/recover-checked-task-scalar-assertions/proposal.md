## Why

Ordinary checked workers already recover from `Assert` and `Panic`. A closed scalar comparison expressed as
`AssertEq` or `AssertNe` previously missed that proof and retained the legacy failure behavior.

## What Changes

Use the resolved shared assertion plan to admit exact same-type scalar comparisons to the existing
checked-worker failure path, in both the Windows source VM and default self-linked Win64 build.
This adds one narrow `coroutines` requirement. No new operation, runtime ABI, or general async support.
