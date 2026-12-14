## Context

The executable dispatch in `crates/wang-cli/src/main.rs` and the existing build-profiles and native-source-export-retirement specs already agree. Correct the conflicting references, not the implementation.

## Goals / Non-Goals

A contributor can select the correct output without relying on historical tools or on silent fallback. Do not remove rejection diagnostics, C runtime and MSVC prerequisites, C ABI consumers, historical benchmark results, or bootstrap research.

## Decisions

Use the output manifest to distinguish native programs from VM bundles and the source archive from both. For the four library checklists retain the original permissions, failure and policy checks; compare Windows VM and native outputs and use isolated archives where coverage requires them. Keep deferred platform gates separate. Mark the original selfhost dates as historical rather than current acceptance.

## Risks / Trade-offs

A strict spec check is not an executable test. The hosted Linux full script still invokes the historical experiment. This documentation change does not certify that workflow or change its dependencies.

## Migration Plan

Use `build` or `build-bin --backend native` for native output, `build-bin --backend vm` for a runtime bundle, or `build-lib` for an archive. There is no replacement command that exports host source. Existing code and artifacts are unchanged.
