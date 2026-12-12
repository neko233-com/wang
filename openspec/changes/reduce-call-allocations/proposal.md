## Why
Frame-critical Wang code calls many small functions, math builtins and list methods. Packaging each argument list as an owning vector copies payloads and allocates per call, even if all values are numbers.
## What Changes
Use synchronous borrowed argument ranges in wang2cpp. Keep Wang variables, fields and containers owning WValue copies; retain dynamic argument packing where needed.
## Capabilities
### Modified Capabilities
- `aot-wang2cpp`: avoid transitory allocation for fixed call argument lists.
## Impact
C++17 text emitted by codegen.rs and embedded runtime; no syntax change and no change to user C ABI.
