## Why

The VM already executes a verified scalar graph from checked source, but Cranelift reconstructs the same branch and scalar assignment rules from expressions. Make the eligible native function bodies consume the verified graph directly.

## What Changes

- Expose an internal borrow-only view of the graph for the exact checked function, and consume its acyclic call-free slice in default self-linked Win64 builds with plugins off.
- Preserve the existing native type carriers, scalar arithmetic, failure reporting and pre-Codegen structured path for unproved functions.
- Add an actual compiler-IR check plus a focused healthy program for source, rechecked archive and native output.

## Capabilities

- `foundation`: Same checked scalar execution graph for the admitted subgraph. No language syntax, bytecode, archive or runtime ABI change.

## Impact

The VM executor and cached graph are unchanged. Native tests, hosted and plugin builds, owned values, calls, loops, checked task failure frames, continuations, conversions and unsupported families keep their existing lowering.
