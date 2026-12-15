## Context

The [existing particle checks](../verify-particle-replay-state/verification.md) already cover an integer trajectory with a phase and internal cell checks. This separate small workload makes all of its own persistent state observable without consulting an implementation-specific layout. It neither replaces that workload nor extends its comparator.

## Decisions

- Inject seed 233 and phase 2. For zero-based index i the input tick interval is 1 + (i + phase) mod 3. Initial leader and follower positions are 4094 and 4090 on a track of 4096 cells. The clock and transition functions use only checked integer arithmetic and a direct call to the existing MINSTD step.
- Move the leader by t × (1 + r mod 17) after obtaining the next raw state r. The follower advances by floor(t × d / 4), where d is the forward distance to the **new** leader position. This makes update order observable. It is a deterministic game rule, not a claim of uniform random sampling.
- The state after each step is `r * 16777216 + leader * 4096 + follower`. The two coordinates occupy nonoverlapping 12-bit fields. With 1 ≤ r < 2^31 the entire word is below 2^55. Forward distance is at most 4095; t is 1, 2 or 3; neither move exceeds one lap. The largest MINSTD product is below 2^47. No overflow, negative remainder, double conversion or native pointer representation is involved.
- The recorder appends 10,000 words in frame order without I/O. Only after return does the observer print an ordinal, raw RNG state and low 24 bits, separated by colons with one LF terminator. Together with the fixed input schedule each row describes all data required for a subsequent update. The list and observer do not claim the checked effects of the two scalar helpers.

## Trade-offs

The word payload is 80,000 bytes logically, not an allocation measurement. A hash or a weighted sum alone would be smaller but cannot recover independent actor positions or identify a transient difference. This tests one sequential integer scene, not concurrent scheduling, arbitrary clocks, untrusted transcripts, floating math, an engine or a public file format.
