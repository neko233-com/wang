The shared checker still supplies exact declaration slots; its rules and the
library provider are unchanged. The VM first checks its target, arity, slots
and actual value class. Only then may it resolve an export. A float argument
requires an actual VM Float, not integer bit reinterpretation. The typed
`extern "system"` call uses the declared scalar width and exact arity.
Binary32 crosses the ABI as `f32`, then widens into the existing VM Float
carrier on return; binary64 crosses as `f64`. No generic padded thunk is used.

This adapter only admits its zero/one-argument shape. The separate Win64
numeric-pair adapter covers its own closed two-argument set; other shapes
and floating slots on other targets still get explicit `E_FFI_VM_ABI`. The existing effect gate for provisional
reload, unchecked foreign export contract, and pointer/borrow lifetimes are
unchanged. This is not universal float-bit-preserving transport: exposed
Wang numerics retain their existing NaN representation rules.
