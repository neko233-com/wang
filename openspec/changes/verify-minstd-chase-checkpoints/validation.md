# Focused Windows x64 replay plan (not results)

Use the same pinned ordinary Windows CLI for the [fixture](../../../tests/fixtures/minstd-chase-replay.wang) and its one unchanged built-in package [minstd](../../../crates/wang-core/stdlib/minstd.wang). Verify the package bytes embedded in the CLI and the two archive module sources, including the checked entry-to-minstd edge. No compiler or runtime rebuild is needed if both the measured compiler and the package bytes are unchanged.

## Eight bounded children

Run only in fresh private directories with separate Wang homes, captured raw stdout, stderr and exit, Job enrolment before execution, deadlines and a check that all members exit. No platform switch, debug override, plugin, network, system clock as game input or task dispatcher.

1. With an exact private copy of the fixture called `main.wang`: `wang run main.wang`, `wang build-lib main.wang -o app.wanglib`, `wang build main.wang --no-plugins -o native`.
2. Verify the ABI 2 payload and the self-link pack manifest and AMD64 image. Move the private source copy out of scope. Run `wang run app.wanglib` with only the archive in the cold directory; run the actual PE directly in a separate empty directory. Require successful exits; the only consumer stderr allowed is the ordinary cold install notice for main with two modules.
3. `wang format <fixture> --check`, `openspec validate verify-minstd-chase-checkpoints --strict`, `openspec validate stdlib-minstd --type spec --strict`. This is not a full effects, performance, replay or platform gate.

## Independent oracle

The reference derives each nth MINSTD state directly from its exponent, not from the previous RNG word. It keeps two positions separately, using conditional one-lap correction instead of Wang's packed-state arithmetic. It derives ticks from a literal cycle, not the fixture's index formula. No floating-point division is needed.

```powershell
$expected = [string[]]::new(10000)
$x = 4094
$y = 4090
for ($n = 1; $n -le 10000; $n++) {
    $dt = @(3, 1, 2)[($n - 1) % 3]
    $power = [bigint]::ModPow(48271, $n, 2147483647)
    $rand = [long](([bigint]233 * $power) % 2147483647)
    $x += $dt * (1 + $rand % 17)
    if ($x -ge 4096) { $x -= 4096 }
    $distance = $x - $y
    if ($distance -lt 0) { $distance += 4096 }
    $y += ($distance * $dt) -shr 2
    if ($y -ge 4096) { $y -= 4096 }
    $expected[$n - 1] = '{0}:{1}:{2}' -f $n, $rand, (($x -shl 12) -bor $y)
}
$oracle = [Text.Encoding]::ASCII.GetBytes(($expected -join [char]10) + [char]10)
```

## Diagnose before comparing digests

For each capture compare exact decimal fields and LF bytes, in order. Latin-1 maps each byte to a distinct code point here; no trimming, newline folding or replacement of invalid input. Return the first failing one-based frame, 10001 for excess data, or zero for exact agreement. A missing LF does not complete a frame.

```powershell
function First-ChaseDifference([string[]]$reference, [byte[]]$capture) {
    $lines = [Text.Encoding]::Latin1.GetString($capture).Split([char]10)
    for ($i = 0; $i -lt $reference.Count; $i++) {
        if ($i -ge $lines.Count - 1) { return ($i + 1) }
        if (![string]::Equals($reference[$i], $lines[$i], [StringComparison]::Ordinal)) {
            return ($i + 1)
        }
    }
    if ($lines.Count -ne $reference.Count + 1 -or $lines[-1].Length) {
        return ($reference.Count + 1)
    }
    return 0
}
```

Report the route, first differing frame and expected/observed row on failure. For a private control clone the expected lines and change **only** the last field of line 5000 from 278581 to 278582. Serialise the clone with one LF per row; require 5000 from the comparator. Never edit tracked source, the archive or real captures. This is a host-side diagnostic check, not an extra Wang run.

| Frame | Leader | Follower | Independent checkpoint |
| ---: | ---: | ---: | --- |
| 1 | 34 | 24 | `1:11247143:139288` |
| 5000 | 68 | 53 | `5000:1677171917:278581` |
| 10000 | 3436 | 3430 | `10000:687772300:14077286` |

Expected only: 10,000 lines, 237123 bytes, SHA-256 `475BAE9D35843FB2B4D93D70BF633D429BA0C2DF8695808AE577502C4B4594E6`. The last line including its LF has SHA-256 `DAEF15C15895E24DC55E156C0DB1E06B507DA090ADE71CE06DA09B822E6B2F97`. Hash checks supplement comparison of every complete state.
