# Fixed-offset cron: Windows x64 evidence

The [focused validation plan](validation.md) was applied to the default
Windows build of `a4d9715a9382a9b9bf67ae76e751d25740a2fec8`, tree
`b9e95a710d0aa4a60774e72d9bd6996ed2044133`. All eleven paths of the
standalone change `ca932b7332f1c6365fade3483de211a44a239809` were identical
in the measured checkout. The pre-verification plan and implementation were
not rewritten for this report.

## Result

- The [cron test file](../../../crates/wang-core/stdlib/tests/cron.test.wang)
  passed 13/13 in strict VM mode and 13/13 in strict native mode. No skips
  or unsupported cases. The four additions cover negative timestamps,
  strict successors, offset limits and calendar jumps near the endpoints.
- [The standalone consumer](../../../tests/fixtures/cron-minute-domain.wang)
  produced the independent calendar reference **byte for byte** in the
  source VM, a fresh cold ABI2 run and a directly executed AMD64 PE32+
  image: 16 LF-terminated lines, 185 bytes each. The oracle reduced
  arbitrary-precision offset timestamps by the Gregorian 400-year cycle
  and scanned whole minutes with an independent UTC calendar. The final
  three minute starts were strictly increasing, ending at 9223372036854720000.
- The archive carried exactly `main.wang`, the exact embedded cron source
  and one link from the entry to `deps/pkg0/cron.wang`. The staged entry
  was moved out of its source name before cold and PE execution. Only
  `app.wanglib` was copied into the cold directory. Each route had a fresh
  working directory and independent Wang home. Application stderr was
  empty apart from the CLI's two-module install notice on cold startup.
  The default native build used `--no-plugins`, with `bin-aot` and a PE
  runtime recorded in the pack report.
- The unedited [datetime example](../../../examples/stdlib_datetime_cron.wang)
  was a VM control only. Its five lines (86 bytes) match the
  [prior baseline](../match-datetime-pattern-tokens/verification.md), ending
  at 09:45. Three files passed the read-only format check. Both the change
  and `stdlib-cron` specification passed strict validation.
- Eleven private Jobs were enrolled before execution with 20 or 30 second
  bounds. All first exits were zero with both output streams at EOF and
  zero active members before and after cleanup. No forced termination or
  retry. The already built CLI was reused without recompiling it.

No unrepresentable-successor or exhausted-search panic was executed.
The bound on candidate minute 153722867280913 is a
[static argument](design.md), not a process-exit observation. No timezone
database, scheduler, broader date conversions, other platforms or full
numeric or determinism contract are certified here.

## Recorded SHA-256 fingerprints

| Item | SHA-256 |
| --- | --- |
| CLI | `62F8434E2AEE22B619DD2418757DA08B3E5F15750E6D946E11685465D191E69C` |
| CLI dependency record | `84F3104FD173F4E06ADDF78DBF79701A7D96AD5B6F577AEE44975F50387FB111` |
| Producer artifact list | `01A7DC64B0E8BB88E1157273570CC62FFD00A4411A9540771B85E31DD0BE7602` |
| Embedded cron (12185 bytes, offset 27469571) | `688C29E7DC063B8606DBD766EA4D1E4C38A0C68EFF76185E5D4608659F3CD845` |
| Embedded datetime (28052 bytes, offset 27441515) | `11304EB905B6383B68B5B1D2E65C536D26B4E4C48B7F5B7A7FDE0FC66BC95AE1` |
| Test source | `DAC22F74872E858DED9A2A3EEA7FC9AD9B4CF059AA0684E6F350F7BE5F88C98A` |
| Fixture input | `AF68119017FB485FEA7FCAFAB174C484DBC5B9618F2757C1EEB86EFC88B780FA` |
| Reference and each of the three transcripts | `6AD51791D3E08EB23E445EECEA8E801336B9520C1EBAD401017CD4FCA82723BC` |
| ABI2 archive (14300 bytes) | `CBD0F4767193CCD0C6FD57C38BCACF18F6C05D4E3B0C526DDF92BD9F700EC587` |
| Win64 image (71168 bytes) | `3A64C67696B106493C71117D95763663548C4D2817C2D4D86D084845974B0C71` |
| Native pack report | `CBCFDE931F2FF073A2C84AC9468B9E5630FD5E16F034E9FD3D91425F38B7207E` |
| Example VM stdout | `7E322F4B8ED6E4E4689C613605D5B3A6F7C626B6501D4F84046FF1DA3D011A62` |
| Job helper with raw stream capture | `F3F080339F96B379333F54314C2332E142090B4C9523EDAE0B1B0445F56D8C3F` |
| Consumer runner | `7F7A642C32E465C24932519AAC900067562539C94396F49BEC41EE6FCDE93E89` |
| Local receipt index (88 files) | `91BE9BA2FA79A5DA5C6C93EA3D59C9DADC73C57FBF32BDF8BDA9FF740B57DD0D` |
