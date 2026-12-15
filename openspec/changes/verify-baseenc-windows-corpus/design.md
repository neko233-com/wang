## Context

The [package](../../../crates/wang-core/stdlib/baseenc.wang) carries a pending digit accumulator between bytes. A reference built by the same algorithm or by round-tripping a single implementation would give weaker evidence. The old suite already checks arithmetic near the encoded-length ceiling; this comparison need not allocate large buffers.

## Goals / Non-Goals

Check exactly the wire bytes, restored octets, byte offsets, bounded failures and visible input preservation for the [documented modes](../../../docs/baseenc.md). No production code or extra runtime dependency. Not a policy, allocation trace, pruning, streaming, security, cross-platform or full E03 gate.

## Decisions

- Write expected strings as literals obtained by slicing one MSB-first bit string. Raw modes strip only the fixture's known terminal padding. The host can recreate the entire expected transcript directly from the input definition without reading the fixture or calling Wang.
- The 15 prefixes cover all pairs of length residues modulo 3 and 5. A 256-octet ramp checks the complete byte domain without treating binary data as UTF-8. The other inputs distinguish empty success, standard text and a multibyte UTF-8 key.
- Use different guard bytes on each side of a nonzero window. Decode the independently supplied spelling at the exact output limit. Check all decoded octets, then modify a nonempty decoded buffer and compare the source with its initial value.
- Keep recoverable errors in one process. They follow at least one complete quantum where applicable, so returning a prefix would fail even if the expected error code were present. A successful run needs the expected final exit as well as the complete transcript: tail checks execute after the last line.

## Risks / Trade-offs

A fixture, its reference, the CLI's embedded module and the archived source can drift independently. Pin each of them. Require a matching source and byte hash rather than a green exit alone. Keep any native failure visible; no VM fallback. Remove the test and proposal together to roll back. No runtime or data rollback is needed.
