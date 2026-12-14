# Foshan · focused Windows x64 evidence

Source base `5a1b9051821fb95947468a16170a0a5cac972933` plus the five Wang
changes in this record. No compiler source changed here. No full gate, hosted
CI, cross-platform test or release.

- The source-built CLI with SHA-256
  `446B36EF7DB82C9A17F4A84A71B572571B157C03ECBB7F37BB332B24E1745C52`
  checked formatting on all five files, ran the VM tests and produced and ran
  the cold archives. Its first native link reported unresolved `wang_list_get`;
  the fresh checkout did not have every runtime object.
- After rebuilding runtime objects and the CLI, SHA-256
  `E39D40FF3032862B0CF70A6F8742C3A50BA6369ACDB936E5B9438B8590B72991`
  passed the native tests and built the four real Win64 PEs below. Each
  manifest had target `bin-aot`, PE retention metadata and an MZ image.

## Focused reproduction

With a local Wang CLI built from the same compiler sources and Windows objects,
run the following from the repository root in PowerShell 7. Use a fresh output
directory. All success commands below must exit 0.

```powershell
$Wang = (Resolve-Path target/debug/wang.exe).Path
$out = [IO.Directory]::CreateDirectory("$PWD/build/sync-$([guid]::NewGuid())").FullName
foreach ($f in 'tests/typed-operators.test.wang','tests/task-join-boundary.test.wang') {
    & $Wang test $f --strict
    & $Wang test $f --native --strict
}
$programs = @{
    keyword = 'tests/l01-keyword-contract.wang'
    boundary = 'crates/wang-cli/tests/support/task_join_boundary.wang'
    operators = 'tests/typed-operators.test.wang'
    hotpatch = 'examples/hotpatch'
}
foreach ($name in $programs.Keys) {
    $src = $programs[$name]
    & $Wang run $src
    & $Wang build-lib $src -o "$out/$name.wanglib"
    & $Wang run "$out/$name.wanglib"
    & $Wang build $src --no-plugins -o "$out/$name"
    $pack = Get-Content -Raw "$out/$name/wang.pack.json" | ConvertFrom-Json
    & (Join-Path "$out/$name" $pack.retention.image.file)
}
```

VM and native strict groups: 3 operators + 3 cancellation cases passed per
backend, no failures, no VM skips, no unsupported native files. For all four
programs the VM, separately loaded archive and PE stdout matched these lines
(including a final LF); source and PE stderr were empty. The archive loader also
printed its normal install banner on stderr.

| Input | Exact output lines (separated by /) | PE SHA-256 |
|---|---|---|
| keyword | `42 / 43 / 44 / 15` | `A9687ECCE82D17D2C44C4AB6819760EDEE05DBF677AD4CC43530322045095368` |
| boundary | `false / true / false / true` | `50809E4F9F025C79406FACDD35F4C563691E9BC9D24B3CA69326CB2C416692C6` |
| operators | `18446744073709551615` | `B17FFA7F15D8AA02AFF9C8AE4C0E80BEFA506DA4C36581066F1639DC96BF9833` |
| hotpatch | `server room-42 generation=1` | `3B691B31FFECDC0E75A679C7670675944288AC87E6323A4188A1C0AA57755E0B` |

Negative control: for `fn value() -> int32 { return 1; } fn main() { let n = await value(); }`,
both `run` and default `build --no-plugins` exited 1 with empty stdout and the
same diagnostic requiring an async function. No native manifest was written.

## Live archive handover

In a scratch copy of the hotpatch package, start with the pre-change entry from
`5a1b905`. Change the generation initializer to 37, replace the output prefix
`server` with `old` and add `while (true) { Time.SleepMs(40); }` after printing
to keep the watcher alive. Build it as `live.wanglib`; restore the exact new
entry and build `next.wanglib` from that same scratch path. Run
`wang run live.wanglib --watch`. After the watching banner, overwrite
`live.wanglib` with the second archive. One process (PID 53144) produced
`old room-42 generation=37`, confirmed `unload old + install new`, then
`server room-42 generation=37` and exited 0. The old entry was instrumented;
the replacement was unmodified. This proves preservation of this scalar only.
