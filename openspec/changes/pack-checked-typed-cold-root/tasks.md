## Measured Windows scope and remaining checks

- [x] Validate the exact OpenSpec delta and the integrated source candidate.

- [x] Build with explicit server `build-lib`; verify canonical framing and same-path republish does not change already-open proof. Existing-artifact preservation on a rejected pack remains separate.

- [x] Run the produced archive with stock Windows x64 MSVC CLI text and JSON after removing the original source. Verify exact signed value, no legacy fallback, and bounded cleanup.

- [x] Core verifies noncanonical framing, oversize, extra source, imports, links, capabilities, Task denial and profile refusal. Legacy loader and watch entry refuse the typed format in the targeted Core cases.

- [ ] Run dedicated cold-worker failure, rejected-pack existing-artifact retention and real embed/mobile paths; these were not the recorded positive cold CLI runs.

- [x] Verify ordinary v1 creation and one-shot isolated cold run with the focused control. Ordinary watch was not rerun. Record exact scope and evidence.
