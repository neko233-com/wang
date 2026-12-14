## Decisions

- The shared plan selects same checked concrete sequence kind and same scalar element type for Eq and Ne. The VM uses its existing value equality; native emits an alias and length check followed by an ordered slot scan using the existing scalar comparator.
- Evaluate both source operands first, once each, before alias/length checks. Shared storage equals itself even if it contains NaN. Distinct storage follows IEEE scalar equality for floats, including signed zero and unordered NaNs. Integer, nominal enum, bool and string equality reuse their scalar meaning.
- Existing list length/get operations and the current float slot carrier remain unchanged. No dereference of null receivers in the new scan; no new support for erased casts, unsafe shared mutation, nested containers or opaque/read-only backing identity.
