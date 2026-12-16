## Why

A view has no representation in Embed ABI v1. A declared view result was discovered only after running the bound Wang code, which could replace a working program or change host and VM state despite returning UnsupportedValue.

## What Changes

Refuse the exact declared view result before running code when an ABI value is required. Keep eval's explicit discard and direct call's existing lookup and validation order. Do not widen direct-call Bytes, opaque results, or FFI.
