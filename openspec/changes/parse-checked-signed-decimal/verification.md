# Verification

Windows x64 exact baseline c2dee8e, regenerated runtime objects. VM
rejected `"12tail".ToI64()` and `ParseI32("2147483648")` with exit 1
and the appropriate parse diagnostic. The old standalone PE printed
12 and 2147483648 and exited 0.

- `cargo check --locked --offline -p wang-cli`: passed.
- Rebuilt embedded Windows objects, then
  `cargo test --locked --offline -p wang-cli --test signed_decimal`.
  Passed on source VM and actual standalone `bin-aot` PE: exact
  signed minima/maxima, all Unicode White_Space edges, and four
  side-effecting operands evaluated exactly once each. 68 invalid
  route/input pairs (including suffix, both overflows, NUL, invalid
  Unicode edges and missing digits) rejected with exit 1, no stdout,
  and the same width-specific cause. The existing checked
  `Task.LaunchFallible` parser rejection is unchanged.
- The Wang positive fixture was formatted and passed strict VM and
  native PE, 1/1 each; the existing String.Trim suite passed 2/2 on
  both. Zero unsupported; no float or scheduler changes.
- Active and scoped OpenSpec validated. No full or cross gate ran here.
