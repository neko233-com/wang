# Windows x64 public text and byte entry points

## VM reference

Source baseline `98d419f3d678a7f7a28db9190d688d240457895a`. The locally built CLI from `f670e8fa55ad8898233d4e5ca322d2ceb4183d3f` (identical `crates/` tree) had SHA-256 `B9A9F8967A1C8B661E52CC84E943E855B2CAA41D3FA162359636F2840603AE17`. No native program from this older CLI was executed. The new test SHA-256 was `838A5C2EB211A10D52CA89A94284DA32009300A4850D57791A537FB6113261AF`.

- Format, check (`wang-check/1`, no diagnostics), the scoped OpenSpec change and both affected specs passed. The focused VM test group passed 5/5 with no skips. Its 12 hex/Base64/decoded-hex triples were also checked independently with .NET. This checks text bytes, not how a terminal displays them.
- Source and the isolated archive both wrote only `text byte ingress: ok` plus LF, 22 bytes, SHA-256 `60C9F73E5F53D0B5ED3780B40A20B129C1CF2B2494B87D31669267EDB6327474`. Archive SHA-256 `59D8CDB6A69C0E7F5BBF2E49FC390AA9C6B077AAB29304C6EFA270FE228F602D`. Its three source records matched the fixture and the built-in fs and io modules. The isolated directory initially held only that archive; the positive run created its own temporary data, not source or a sidecar.
- Each VM entry rejected all 15 separately launched malformed spellings with exit 1, no stdout and the expected operation diagnostic on stderr. Both hex APIs rejected NUL inside the hex digits; NUL in the *decoded payload* remained data. All 38 Windows Job receipts (including two preliminary format/check commands) reached zero active processes. Each command had a deadline of at most 20 seconds.
- The same 8-byte file was rejected as whole text, preserved as raw bytes and lowercase hex, and read with independent replacement per chunk. A short read was not EOF. After closing, the prior handle returned InvalidPath. A separate 4,101-byte valid file crossed an internal 4 KiB boundary inside a scalar without splitting whole-file text. No change to sandbox grants was required.

## Reproduction and integration gate

Use the CLI from the exact candidate. Run each command in its own deadline-bound process tree in a writable, disposable Windows directory. Use absolute paths. Set `$file` to the checkout's `tests/text_byte_ingress.test.wang` and `$work` to a fresh scratch directory. Do not point the sandbox at user data.

```powershell
wang format $file --check
wang check $file --json
wang test $file --strict -j 1
wang build-lib $file -o "$work/ingress.wanglib"
$cold = New-Item -ItemType Directory -Path "$work/only-archive"
Copy-Item -LiteralPath "$work/ingress.wanglib" -Destination $cold
wang run $file
Push-Location $cold
try { wang run ./ingress.wanglib } finally { Pop-Location }
```

The following native steps require the newly rebuilt Windows runtime and CLI. See the integrated result below. Do not use the old runtime. Require target `bin-aot`, the PE runtime in the pack, no compiler override, and a real AMD64 PE. Determine `$exe` from `retention.image.file` in the resulting pack.

```powershell
wang test $file --strict --native -j 1
wang build $file --no-plugins -o "$work/bin"
& $exe
```

For each selector launch a fresh process: `wang run $file -- $name`, `wang run ./ingress.wanglib -- $name` from the isolated directory, or `& $exe $name`. Require exit 1, empty stdout and the matching operation prefix on stderr. Diagnostic details after the prefix may differ. No fallback panic, success or process crash counts.

```powershell
$failures = [ordered]@{
    'crypto.hex_decode:' = @('hex-pair','hex-odd','hex-inner','hex-bom','hex-nul')
    'crypto.hex_decode_bytes:' = @('bytes-pair','bytes-odd','bytes-inner','bytes-zwsp','bytes-nul')
    'crypto.base64_decode:' = @('b64-space','b64-alt','b64-short','b64-low4','b64-low2')
}
```

The reference vectors can be checked without calling Wang:

```powershell
$src=[IO.File]::ReadAllText($file)
$rows=[regex]::Matches($src,'compare_text\("([a-f0-9]*)", "([a-zA-Z0-9+/=]*)", "([a-f0-9]*)"\);')
if ($rows.Count -ne 12){throw 'vector count drift'}
foreach ($m in $rows) {
    $raw=[Convert]::FromHexString($m.Groups[1].Value)
    if ([Convert]::ToBase64String($raw) -cne $m.Groups[2].Value){throw 'Base64 vector mismatch'}
    $text=[Text.Encoding]::UTF8.GetString($raw)
    if ([Convert]::ToHexString([Text.Encoding]::UTF8.GetBytes($text)).ToLowerInvariant() -cne $m.Groups[3].Value) {throw 'UTF-8 vector mismatch'}
}
"12 numeric hex/base64 vectors checked"
```

No all-platform or whole-repository result is implied. Unreadable raw buffers, interrupted OS reads, path and argv code pages, and resource-exhaustion behavior are separate work. This is not a full strings sign-off.

## Integrated Windows x64 result

The native source and build guard were frozen at `c6eec2d1f3d3f5b88f4c9e58f5979486ced1d170`. On Foshan one `pwsh -NoProfile -File scripts/build-aot-runtime.ps1` invocation **without** `-Force` compiled all four objects with the same MSVC toolchain and merged the stack probe into FS. Only the tracked FS object was committed, yielding `a2ed03c1cc12842656d9ad64f93c4efc4bde81f0`. New object SHA-256 values:

| Windows x64 | SHA-256 |
|---|---|
| FS | `F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6` |
| types | `3D5FBC6E75139055ACC7EEB48E9288A358F0799361F6CFAD1BBADF1733FF03C1` |
| sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

The raw sync and log objects differ from the previous checkout. Comparing parsed sections with `scripts/merge_chkstk.py` located the differences in `.debug$S` and `.chks64`. With compiler metadata removed, section records and relocations, symbol records and string tables matched for both lanes. Only the newly generated objects went into the CLI.

One `cargo build --locked --offline -j 2 -p wang-cli` (dev/test debug level 0, no experimental switches or C compiler override) produced CLI SHA-256 `5DC81CF56721D94F5C23E20FDD9A148BCF518BB6FFFAD95AF20C674178AA99B1`. The generated table contained exactly the canonical FS, log, sync and types objects.

### Build-time role checks

The actual `wang-aot` build-script binary from this build (SHA-256 `92B554FDD9FCEF13ED48DF9BF382D4FBF802C419C8E02D6006E3250203676758`) ran directly against six disposable input directories. To reproduce, set `TARGET=x86_64-pc-windows-msvc`, `CARGO_MANIFEST_DIR` to each fresh root with the copies in `assets/`, and `OUT_DIR` to an empty directory. Keep changes to those copies. Do not compile or execute images from the test assets.

| Input relative to the new set | Observed |
|---|---|
| Add previous FS and types copies as `runtime-fs-x64-windows-backup.obj` and `runtime-types-000.obj` | Success. Each canonical name preceded its backup in the table. |
| Omit types | Success with the explicit incomplete-runtime warning naming types. This is not a native acceptance. |
| Replace canonical types with previous types; retain correct types as `runtime-types-000.obj` | Rejected: missing external `wang_hex_decode` definition. |
| Replace canonical FS with previous FS | Rejected: unexpected `wang_hex_decode` definition. |
| Replace types with plain text | Rejected: invalid object format. |
| Leave the decoder symbol name in the types copy but make its COFF symbol an undefined reference (zero value and section number) | Rejected: a reference does not define the function. |

The previous set was the Windows candidate at `75665361c99f7913d031245db3684d4568f0b7b7`. All four expected rejections exited 101 before emitting the table, named the affected object and showed the rebuild command. The check is specific to format and function ownership, not a general freshness, concurrency or ABI certificate.

### Public entry points

The unmodified `tests/text_byte_ingress.test.wang` passed 5/5 on each of `wang test` and `wang test --native` with `--strict -j 1`. The source VM, the isolated regenerated ABI 2 archive and one self-linked AMD64 PE (`bin-aot`, PE runtime, no plugins) each emitted exactly `text byte ingress: ok` followed by LF, 22 bytes, SHA-256 `60C9F73E5F53D0B5ED3780B40A20B129C1CF2B2494B87D31669267EDB6327474`.

- PE SHA-256 `3DA480FA5404FB0ACC70DFE833C40466EF455B2D3757DEAEF8BC7BDA1E3A7B8A`. The same executable served the positive run and all 15 isolated rejection cases.
- Archive SHA-256 `59D8CDB6A69C0E7F5BBF2E49FC390AA9C6B077AAB29304C6EFA270FE228F602D`. Verified three exact source records (entry, fs and io) before copying just the archive to the cold directory. The same 15 controls ran independently against this archive.
- All 30 negative runs exited 1 with zero stdout bytes and the expected operation prefix on stderr. The source-only negatives from the VM reference above were not repeated.

The integrated group used 46 bounded Windows Jobs: runtime generation and CLI build (120 s each), one metadata comparison (15 s), six build-script replays (8 s), seven positive test/build/run commands (30 s) and 30 negative commands (5 s). Each process was waited and each Job reported zero active processes before disposal. No other platform, full regression or hosted override was tested. No old or mixed native program was linked or launched.
