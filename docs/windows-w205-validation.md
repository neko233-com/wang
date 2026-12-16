# W205: Read-only partition candidate export and bounded scalar replay

## Export from an existing V2 receipt

Foshan ran the original [Windows x64 candidate CLI](resource-pack.md#export-a-candidate-from-an-existing-v2-receipt-windows-x64-msvc) twice on `a758967d8027b650bd513d613983469c9e7a0489`. With the store writer held, the successful case returned exactly 264 raw canonical index bytes. Supplying the wrong replacement receipt digest was rejected with empty stdout. The 1,087-byte store fixture was unchanged and no files were added. Both processes terminated and their owned fixture and working directories were cleaned. The eight D08 files were unchanged in the corrected source, and the CLI cases were not rerun. This command exports a candidate from already-installed metadata; it neither adds assets nor publishes or activates an index.

CLI summary SHA-256: `DDDB18F9CD141EB77F719F0F9E5CBAC8D46C09E7775D937971F96CAEE09FCB8B`. Cleanup: `7AA209C908B7E87A185EFDB903FAE3E98C6CCEAA11042DB8FB11A12DFBADED1E`.

## Bounded scalar frame replay

The first actual replay run failed before executing its positive case: ordinary register compilation rejects annotations, while replay requires `@Deterministic`. Its original stdout is preserved (SHA-256 `990F60DC26DD975CB2DF56A2C971514842E6DBD7E4C1167FAC2485908BB57B99`); the original executable was not rerun. The separately built Core-only correction `f5fae2907fe2bfd75f1647966dd22eff61de1fd7` (tree `6c89c0fec8b99e71c6deedd0c384d28c14e61b2d`) lowers and verifies a private replay program without changing or filling the ordinary register cache.

The corrected original selector `scalar_replay_stops_at_first_changed_frame_or_trap_without_fallback` passed once. Two runs over the same eight-row in-memory sequence produced the same result. A changed row stopped at frame 2; a separate case trapped at frame 0 with its source diagnostic. The test checked that the next row was not requested after completion, mismatch or trap, and that ineligible and oversized prefixes were rejected before reading input. The restricted API accepts exactly three signed Int32 inputs and one signed Int32 result, with sole no-argument `@Deterministic` annotation and forward-only, call-free checked register operations. It does not load the project, run initializers or main, or fall back. It does not detect duplicate row values or reproduce general simulation, scheduling, I/O or AOT execution.

PID 18412 exited naturally with code 0, both streams at EOF, empty stderr and zero active Job processes. Its verified empty working directory was removed. Corrected run summary SHA-256: `9BF2C12823B7030DCCC5AE7C1752F08C4A36FF274D368959539B567465A8E6CA`.

No full regression, GitHub Actions or formal platform acceptance ran. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
