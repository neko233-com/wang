## 1. Initialization guard

- [x] Reproduce same-module and import-diamond failures under the exact current main VM/native build.
- [x] Share the required-initializer classification with the declaration checker.
- [x] Use typed reads and direct synchronous effects, excluding assignment-only places, dead literal boolean paths and detached callee bodies.
- [x] Add precise diagnostics plus controls for intentional scalar defaults, prior handles and import order.
- [x] Verify Rust, Windows VM/native, and strict OpenSpec.

## 2. Scope

- [x] Document current-order analysis and why loader IDs are not a stable language promise.
