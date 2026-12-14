# Windows verification

The exact standalone eight-trip fixture produced 0 through 7 once, restored the outer shadowed value, and aborted a separate run after iteration 2 with one expected panic. Its Arc strong count returned to baseline. VM, self-linked PE and one explicit Hosted smoke matched. The normalized PE object SHA-256 was d5a5ddb9e6429a30c1aa8e4942772d90c8eba19743ae6f69b3ff298a9e6666a3 on this baseline.

The focused worker sample gated the range target independently of the outer convergence. The VM had 28/28/28 actual threads and PE 4/3/2 with no newly retained thread ID. The deterministic one-worker test asserts only three static PCs and a repeat edge to the same PC; ancestor cancellation while dormant and after an iteration before rearm both preserve only one ticket and return the Arc count to baseline. The prior nested graph still passes its targeted positive check.

An MSVC unit probe compiled the current private C validator in isolation: a valid graph rearmed seven times, its eighth self action failed, and its exit remained admissible. Malformed bound, missing bound, duplicate diagonal, backward edge and missing forward exit were refused. No non-Windows or repeated broad gate was run for this slice.
