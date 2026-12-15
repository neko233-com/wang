# Targeted Windows x64 validation

One scoped wang-aot lib group: select only the three local_strong::result::tests::two_stage_result_* cases. The healthy structural case calls the ordinary native body emitter and inspects real reachable Cranelift CFG, including one prepare call and one apply call, exactly three payload reads, the absence of replacement/application after preparation Err, and the precise reverse owner releases on both later exits. Refusal controls do checked planning only and do not run programs.

Use only tests/fixtures/two-stage-stock-result-cleanup.wang in one default scoped CLI: source VM plus ABI 2 build-lib, isolated cold run with the archive as the sole input, real no-plugins Win64 self-link and isolated PE run. The sum of the final 7,000,000,000 owner and 4,000,000,000 reservation plus 23 is 11,000,000,023. Preparation and application instead return the distinct scalar error codes -17 and -31. The reference output is 20 bytes across exactly three LF-terminated rows: -17, -31, and 11000000023. Compare raw bytes and actual AMD64/native metadata, not merely an exit status.

This slice does not claim general owner-bearing Result payloads, cleanup after fatal Trap/Panic, arbitrary callbacks, loops with two sites, broader FFI or other platforms.

The three selected AOT tests, five application stages and dedicated strict change check passed. See [W86 Windows verification](../../../docs/windows-w86-validation.md).
