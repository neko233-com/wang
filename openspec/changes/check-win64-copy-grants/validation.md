# Focused Windows validation plan (not results)

Use a clean assembled candidate and the approved local Windows Job supervisor. Enroll each process before it runs, bound its lifetime, capture both streams and exit status, and confirm zero active members. Stop at the first unexpected result. No earlier executable, external file, link, deletion or actual denied filesystem operation belongs to this gate.

## Policy without filesystem access

Use a fresh, private scratch directory outside the repository. The [C fixture](../../../crates/wang-aot/tests/fixtures/windows_copy_guard.c) includes only the two production function definitions. From the candidate root, with `$scratch` already allocated, extract them unchanged and byte-check the scratch include. Do not create an include in the source tree.

```powershell
$inputFile = (Resolve-Path 'crates/wang-aot/src/runtime_types.c').Path
$raw = [IO.File]::ReadAllBytes($inputFile)
$ascii = [Text.Encoding]::Latin1.GetString($raw)
$pattern = '(?m)^static slot_t t_sys_need\(int cap, const char \*path\) \{'
$start = [regex]::Matches($ascii, $pattern)
$end = [regex]::Matches($ascii, '(?m)^/\* Call only after the existing capability and path checks\.')
if ($start.Count -ne 1 -or $end.Count -ne 1 -or $end[0].Index -le $start[0].Index) { throw 'bad guard boundaries' }
$part = $ascii.Substring($start[0].Index, $end[0].Index - $start[0].Index)
if (([regex]::Matches($part, '(?m)^static ')).Count -ne 2 -or !$part.Contains('static int t_sys_copy_guard(')) { throw 'wrong definitions' }
$include = Join-Path $scratch 'copy-guard-under-test.inc'
if (Test-Path -LiteralPath $include) { throw 'not fresh' }
[IO.File]::WriteAllBytes($include, [Text.Encoding]::Latin1.GetBytes($part))
if (![Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($include)).Equals($part, [StringComparison]::Ordinal)) { throw 'changed guard' }
```

Under an x64 MSVC developer environment, compile that fixture from the scratch directory with `cl /nologo /W4 /WX /TC /std:c11 /I. /Fecopy-guard.exe <absolute-fixture-path>` and invoke the resulting image there. Require exit 0 with empty output. Exit 1–4 identifies the allow, denied source, denied target and both-denied cases. Exit 5–7 identifies those same three denials with a zero return from the error recorder. The fixture uses role labels, not paths. It does not link the dispatcher or exercise a host allocation failure.

## Authorized copy

Pin the **assembled** raw six-file Types marker and use one matching default CLI. Use [fs-copy-grants.wang](../../../tests/fixtures/fs-copy-grants.wang) unchanged as the sole program; keep the source and build outputs outside the run directories. For each mode provide an independent fresh ASCII scratch directory containing ordinary files only, with default grants. Keep homes separate from the files and remove ambient sandbox or build overrides.

| File | Initial hex | Final hex |
| --- | --- | --- |
| `sprite-source.bin` | `00ff410062` | `00ff410062` |
| `sprite-cache.bin` | `6f6c64` | `00ff410062` |
| `sprite-keep.bin` | `6b657074` | `6b657074` |

Run the source with `wang run <source>`. Build an ABI 2 package with `wang build-lib <source> -o <archive>` and a real AMD64 PE with `wang build <source> --no-plugins -o <bin>`. Use only an isolated archive copy with no Wang source available for `wang run <archive>`; launch the PE directly. Require `copy ok` plus LF, exit 0 and no diagnostics except the ordinary cold install notice. Independently compare the three complete inventories and file bytes before and after each run. Do not infer any support for copying outside the existing checked path set.

Check only `wang format <source> --check`, `openspec validate check-win64-copy-grants --strict` and `openspec validate stdlib-fs --type spec --strict`. Save the source revision, guard bytes, CLI, runtime, archive, PE and output digests with Job receipts.
