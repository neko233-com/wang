# Independent byte-window checks for Windows x64 (pending)

These are **expected bytes**, not a run record. The inputs are pinned relative to the source root. A dependency-identical candidate CLI may be reused for the fixture; no change to compiler or runtime is required by the fixture itself.

| Input | SHA-256 |
|---|---|
| [Embedded baseenc](../../../crates/wang-core/stdlib/baseenc.wang) | `793C353AD084B3398B68E098D9DE54EE35795E7EEA6E56F9BF682BF429E30013` |
| [Original five cases](../../../crates/wang-core/stdlib/tests/baseenc.test.wang) | `58E2B2C98BE065AA5E8ED3919848E40B203A328D2B797D3D26102FFB5753642B` |
| [Wire corpus](../../../tests/fixtures/baseenc-vectors.wang) | `24A00DAFA9B12B9A0B542660275623683B7D8A38A64D706BB1709AAF3D6A2F9E` |
| [Unchanged inventory scanner](../../../examples/inventory_code.wang) | `76BEBD7E7C0A0A83CDEFC7004800F92D62A861587DB6CE7FDB3429C6DAF104FA` |

## Reference data

A row is `mode:decoded-byte-count:encoded-text` with one LF, no BOM. The mode labels are Base64 (B64), Base64URL (U64), Base32 (B32), Base32hex (H32), each padded (p) then raw (r). For example, the two-octet case emits `U64r:2:-_8` and `B32p:2:7P7Q====` among its eight rows.

- Corpus: **152 lines, 6064 bytes**. SHA-256 `1EBB061BCA70631C91AABA7B6B48BC53F5A94F55D6A2C9D32E79EE733F12A3B9`.
- Inventory: **2 lines, 13 bytes**, exactly `-_8\n7P7Q====\n`. SHA-256 `2E71C719B47FC418255526A01AB2B7C7E0B7C503B2EE9418D31B5A69AF856D4D`.

Recreate the bytes in memory with pwsh 7. This recipe uses the entire bit string, not the package's running remainder. It never reads the fixture or the actual output. The labels and counts are part of the reference; do not trim whitespace, normalize line endings or use the VM as the oracle.

```powershell
$letters = [ordered]@{
    B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
    U64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'
    B32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'
    H32 = '0123456789ABCDEFGHIJKLMNOPQRSTUV'
}
$rows = [Collections.Generic.List[string]]::new()
function Add-BaseRows([byte[]]$octets) {
    $bits = ''
    foreach ($n in $octets) { $bits += [Convert]::ToString([int]$n, 2).PadLeft(8, '0') }
    foreach ($tag in $letters.Keys) {
        $digits = $letters[$tag]
        $width = if ($digits.Length -eq 64) { 6 } else { 5 }
        $quantum = if ($width -eq 6) { 4 } else { 8 }
        $raw = ''
        for ($i = 0; $i -lt $bits.Length; $i += $width) {
            $chunk = $bits.Substring($i, [Math]::Min($width, $bits.Length - $i))
            $raw += $digits[[Convert]::ToInt32($chunk.PadRight($width, '0'), 2)]
        }
        $padded = $raw
        while ($padded.Length % $quantum) { $padded += '=' }
        $rows.Add(('{0}p:{1}:{2}' -f $tag, $octets.Length, $padded))
        $rows.Add(('{0}r:{1}:{2}' -f $tag, $octets.Length, $raw))
    }
}
Add-BaseRows ([byte[]]@())
Add-BaseRows ([Text.Encoding]::ASCII.GetBytes('foobar'))
Add-BaseRows ([Text.Encoding]::UTF8.GetBytes('货架/42'))
$sample = [byte[]](@(251, 255, 0, 128, 127) + (65..74))
foreach ($last in 0..14) { Add-BaseRows ($sample[0..$last]) }
Add-BaseRows ([byte[]](0..255))
$lf = [char]10
$corpus = [Text.Encoding]::ASCII.GetBytes(($rows -join $lf) + $lf)
$inventory = [Text.Encoding]::ASCII.GetBytes('-_8' + $lf + '7P7Q====' + $lf)
[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($corpus))
[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($inventory))
```

The fixture uses the pinned literals even for decoding. In each mode it checks the output of encoding a selected byte window, then reads the expected text from byte 2 of a guarded frame. A successful empty buffer must report `ok`, empty code and `at = -1`. A changed first output byte cannot change the wire input.

The same invocation includes **96 expected value-level refusals**, not separate process exits:

- Eight modes × four bounds cases: 255-byte and negative decode limits on the full ramp, then a requested input range one byte too long for both decode and encode.
- Eight modes × two shape cases: one foreign digit in a second full group, and one extra digit after a full group. These report the absolute byte position of the foreign digit or the end of the selected window.
- Twelve partial tails (two per Base64 alphabet and four per Base32 alphabet) × four checks: toggle only the low bit of the last digit in both policies, then present each policy with the other one's padding. Errors report the last digit, first forbidden pad or missing-pad position. No partial result may be returned.

## One bounded group

1. Verify the candidate source, dependency record, exact embedded package and hashes above. Use a default Windows MSVC x64 CLI, no optional settings, no plugin and no beside-the-source copy of `baseenc.wang`. Use one pre-enrolled private Job per command, a 30-second hard limit, raw stdout/stderr capture, root exit and zero active members. On timeout or failure stop the group and retain evidence.
2. Run `wang format --check <fixture>`. Copy the original package test to an isolated directory with no project hooks; use `wang test baseenc.test.wang --strict -j 1` and the same command with `--native`. Require all five cases per mode, zero failures, skips or unsupported tests. Do not repeat the new corpus under a second test harness.
3. For the corpus and example separately, copy only that entry as `main.wang` into a fresh directory. Keep `import baseenc;` unchanged. Run `wang run main.wang`, `wang build-lib main.wang -o app.wanglib` and `wang build main.wang --no-plugins -o native` once each. Verify the current ABI 2 archive has the exact entry and embedded module. Check the pack's `bin-aot`, Windows x64 self-link metadata and the actual PE32+ AMD64 header. Record exact hashes.
4. Run each executable directly. In separate empty directories with isolated fresh homes, copy only the corresponding archive and use `wang run app.wanglib` without access to the entry directory. Compare all six normal results separately to the appropriate byte array above. Require exit 0, no application diagnostics and only the usual installation notice on cold stderr. No source fallback or output-only pass.
5. Validate `verify-baseenc-windows-corpus` and `stdlib-baseenc --type spec` in strict mode. Record measured evidence separately. Do not infer policy coverage from imports; the [Rust policy test](../../../crates/wang-core/tests/stdlib_policy.rs) and other platform, release and pruning gates are outside this group.
