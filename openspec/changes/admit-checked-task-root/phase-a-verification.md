# Checked task root: unprovisioned Windows source validation

This receipt records source `1beb9c0d9501c2aed0822c4d50599b74294e3cd7`
(tree `d4669acd0f4debc6bddd70667b5923bea10a09ba`). The isolated
Windows x64 MSVC checkout used only the four reviewed ordinary runtime
objects. It did not contain a checked ENTRY/stack or an approval file. This
is local source evidence, not a released compiler or a paired-runtime result.

One offline, locked compiler build finished successfully. The actual Cargo
artifact and its dep-info were bound to the pinned source. The generated
asset code recorded the expected unprovisioned error and exactly the four
ordinary retained objects. No new compiler build was used after that result.

The first wrapper stopped before the application checks because it rejected a
second hardlink on the Cargo-produced CLI. Both names were then verified
inside that one build's isolated target, with the same NTFS file identity,
creation/write times, and bytes. The first continuation also stopped before
copy or process launch: its JSON parser interpreted recorded UTC text as a
date rather than retaining the literal string. A separate continuation fixed
only that comparison input. Its checks used a newly copied single-link
compiler with identical bytes, verified dependencies and unchanged source.
Neither earlier wrapper stop was counted as a passed program check.

| Actual Job | Exit | Root time | Result |
|---|---:|---:|---|
| Cargo CLI build | 0 | 114,384 ms | One fresh actual compiler artifact |
| Ordinary no-plugins link | 0 | 1,169 ms | Fresh AMD64 PE32+ Console, ordinary entry and no checked role |
| Fresh ordinary PE | 0 | 65 ms | Exactly `42` plus LF, empty stderr |
| Missing approved pairing | 1 | 133 ms | Empty stdout and one 88-byte missing-pair diagnostic |
| Project lifecycle refusal | 1 | 120 ms | Empty stdout and one 93-byte hook-declaration diagnostic |

Each Job began with only its identified process enrolled before execution,
both streams reached EOF and the active count reached zero naturally.
No timeout or forced cleanup counted as a pass. Neither rejected request
published an executable, generated object or pack. The hook-bearing request
used the same eligible ready source with a harmless stdout marker hook
declared in all three slots. No marker ran. These status checks apply to the
exact fixtures; dependency tools outside the tested dependency-free projects
are not covered.

The ordinary PE SHA-256 was
`60D82DBB6B75979EE441EDF0C663808C32F7309071E27F1974CF197FC4C4961C`.
Generated COFF referenced `wang_println_int`; the ordinary AOT record
contained no checked-root retention. Missing approved assets resulted in
`checked task root build failed: no approved checked-task-root runtime for this compiler`.
The second rejection came first at the opt-in lifecycle gate:
`--checked-task-root does not support project [build] lifecycle hooks: before, after, on_fail`.

This gate did not validate a provisioned build, checked PE readiness or root
error, parked frames, applied cancellation, internal task counts, or individual
thread event/handle retirement. It did not enable a default, run a hook or
publish a native object, approval file or binary.
