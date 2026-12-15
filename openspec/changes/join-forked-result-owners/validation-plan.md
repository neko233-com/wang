# Windows x64 validation plan (not run)

Compile once with the shared W87 AOT unit gate. Select only local_strong::result::tests::forked_result_* (three tests). Static refusal inputs are never executed. The real in-memory Win64 body emitter must show one call per distinct leaf, exactly one old-owner release on the selected arm, reverse scratch/current drops on each Err, scratch-only arm-exit drops on each Ok, and one shared owner read/drop fed by both distinct physical success predecessor arguments.

Run the ordinary fixture tests/fixtures/forked-stock-result-cleanup.wang in source VM, pack ABI 2 with one fixture module, run cold from an archive-only directory, then self-link without plugins and run the actual AMD64 PE in its own empty directory. The independent golden bytes contain four LF rows: -17, -31, 7000000000 and 9000000000. The two failed reservations preserve their different recoverable codes; successful alternatives return the selected replacement's payload. VM/native stdout must each be 30 bytes with SHA-256 4FBD45D25855C498A3FF735519E4567632A7BDDF644DADF373BB57525607278A.

Keep original bounded Job results with exact metadata. This does not claim broad cleanup, fatal unwinding, arbitrary branch graphs, general ownership transfer, or a public ABI.
