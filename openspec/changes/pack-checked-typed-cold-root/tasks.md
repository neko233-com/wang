## Windows validation pending

- [ ] Validate the exact OpenSpec delta and the integrated source candidate.

- [ ] Build with explicit server `build-lib`; verify the framing, manifest, pre-output refusal and existing output preservation on rejection.

- [ ] Run the produced archive with stock Windows x64 MSVC CLI text and JSON after removing the original source. Verify the exact signed result and failure without value, no legacy fallback, and bounded cleanup.

- [ ] Verify refusal of noncanonical framing, oversize, extra source, import, link, misleading capabilities, denied Task, and active profile overrides. Verify that legacy, embed, watch and mobile paths do not accept the typed framing.

- [ ] Verify unaffected ordinary archive creation and one-shot/watch admission with focused local controls. Record exact candidate, commands, outputs and remaining validation limits.
