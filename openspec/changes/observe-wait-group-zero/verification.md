# Focused Windows x64 verification plan

Pending measurement. Use a single default CLI with the matching
`runtime-sync-x64-windows.obj` built from this candidate. Pin the four
runtime objects, CLI, source, archive, native manifest and PE by digest.
Do not run the fixture on an old image.

Copy only `tests/wait-group-zero.test.wang` to a fresh `main.wang`.
Use bounded process-tree ownership and preserve both streams:

1. `wang run main.wang`.
2. `wang build-lib main.wang -o program.wanglib`. Inspect ABI 2 and the
   entry source bytes.
3. `wang build-bin main.wang --no-plugins -o native`. Check the native
   manifest and AMD64 image, not just a successful builder exit.
4. Remove the temporary loose source from consideration. In a fresh
   directory with only the archive and a separate cache, run
   `wang run program.wanglib`.
5. Execute the linked PE from a separate empty directory.

Expect all five exits to be zero. All three executions must print only
`wait group zero: 2 observers\n` on stdout. Permit the normal archive
installation line only on cold stderr. Require both pipe EOFs and
natural process-tree drain. Worker launch order is not evidence that
both observers slept before completion.

Run `openspec validate observe-wait-group-zero --strict` and
`openspec validate stdlib-sync --type spec --strict`. No full suite,
wall-clock bound, old unsupported input, or cross-platform run.
