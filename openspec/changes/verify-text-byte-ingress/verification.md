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

The following native steps are **pending a rebuilt Windows runtime and CLI** at this fixture commit. Do not use the old runtime. Require target `bin-aot`, the PE runtime in the pack, no compiler override, and a real AMD64 PE. Determine `$exe` from `retention.image.file` in the resulting pack.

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
