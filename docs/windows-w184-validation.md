# W184: Cold initialization and definite first-iteration return

The cold initializer no longer reports a global read from the suffix of a loop when the checked loop must enter and its first executable statement is an immediate return. This narrow rule applies to literal true while conditions and proven nonempty checked signed literal ranges. Condition, range-bound and return-operand effects still count. Empty or uncertain loops and loops starting with break or continue do not gain this exemption. All source still passes through ordinary type checking, even where this initialization scan knows a return is unavoidable.

A single offline Windows compile produced the integration harness. Three exact cases ran once in parallel on Foshan, with a measured shared overlap of 39.9 ms. The two admitted programs returned the expected 7; the reached-read controls retained E_GLOBAL_INIT_ORDER, and an invalid return in the unreachable suffix still failed type checking. All processes exited naturally with both streams drained, and three empty owned scratch directories were removed.

Measured source tree: 4111b3003877f5866ac1a0fac85487d5b4d3c460. This is not a proof of general loop reachability, nullable semantics, or full initialization readiness. No full regression, GitHub Actions or other platform check. Overall estimate remains 79.30%, foundational contracts 7/25.
