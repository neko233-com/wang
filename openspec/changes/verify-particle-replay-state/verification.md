# Windows x64: complete particle replay checks

Base `f8ce5f362cf0ca92c71bcd8953421a4e21d3d300`, candidate `examples/particle_replay.wang` SHA-256 `4920F7A6589763654D96768549BF5EDCBEFAA7E36BD1AC4F4313B6B9B93622C1`. The same Windows CLI (`E97E5C0E691D8A288E35770297BC214ED5760F09C8FEE39D450DFAFBF33AB81F`) ran both versions. Its embedded soa, binary and os matched the base byte for byte. The only changed executable source was the example.

## Healthy recordings

The old PE, new source VM, new Win64 PE and independent scalar simulation agreed on all 10000 lines per input. Phase 2 also matched a cold VM run from a fresh directory containing only the new archive. All four archived module texts matched the checked sources. Both native images were AMD64 PE files; the new build receipt reported `bin-aot` with PE runtime. The existing transcript comparator passed. The example's 320000 cell checks per run do not change its output.

| Input | Bytes | First / last | SHA-256 of stdout |
|---|---:|---|---|
| No arguments | 197909 | `1:6672:-8769` / `10000:1106562:-868683` | `1BC58C62A8B27610F76601A735ADE0E8FE4258B1FDF7CA6501E276CF6D402C7E` |
| `2` | 197911 | `1:6782:-8855` / `10000:1106672:-868769` | `CFC69AE4C97B5476C3F364C9537FBA3C89C4F70AE45D010CF9905AAD2F153DB2` |

Reproduction with the corresponding CLI on PATH and fresh scratch directories (run Wang commands with an owned process-tree deadline):

```powershell
$source = 'examples/particle_replay.wang'
$work = New-Item -ItemType Directory -Path "target/replay-$([guid]::NewGuid().ToString('N'))"
$cold = New-Item -ItemType Directory -Path "$work/cold"
wang check $source --json
wang format $source --check
wang build $source --no-plugins -o "$work/bin"
wang run $source
& "$work/bin/particle_replay.exe"
wang run $source -- 2
& "$work/bin/particle_replay.exe" 2
wang build-lib $source -o "$work/particle_replay.wanglib"
Copy-Item -LiteralPath "$work/particle_replay.wanglib" -Destination $cold
Push-Location $cold
try { wang run ./particle_replay.wanglib -- 2 } finally { Pop-Location }
```

For baseline traces, build the unchanged example from the base in its own scratch directory, with the same CLI and both argument lists. For the independent reference, use signed 64-bit arithmetic, generate all 32 starting cells by the recurrence below and advance each row directly. This uses neither the example's closed-form prefix nor its moment coefficients.

```powershell
foreach ($phase in 0,2) {
    $state = [long]233
    $rows = foreach ($i in 0..7) {
        $cells = foreach ($field in 0..3) {
            $state = ($state * 251 + 17) % 32749
            if ($field -lt 2) { $state % 1024 - 512 } else { $state % 11 - 5 }
        }
        ,$cells
    }
    $step = 1 + $phase
    $result = [Text.StringBuilder]::new()
    for ($frame = 1; $frame -le 10000; $frame++) {
        $x = [long]0
        $y = [long]0
        for ($row = 0; $row -lt 8; $row++) {
            $p = $rows[$row]
            $p[0] += $step * $p[2]
            $p[1] += $step * $p[3]
            $x += ($row + 1) * $p[0]
            $y += ($row + 1) * $p[1]
        }
        $step = if ($step -eq 3) { 1 } else { $step + 1 }
        [void]$result.Append(('{0}:{1}:{2}' -f $frame, $x, $y)).Append([char]10)
    }
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($result.ToString())))
}
```

## Two private negative controls

In two separate throwaway source copies insert **one** block each immediately after the second `try_add_scaled` assertion. Build each copy and run source and PE with argument `2`. Both moment assertions below still pass. There is no added option or alteration in the published fixture.

```wang
if (frame == 5000) {
    p.set(0, 0, p.get(0, 0) + 2);
    p.set(0, 1, p.get(0, 1) - 1);
    AssertEq(moment(p.load4(0, 0), p.load4(0, 4)), 556617);
    AssertEq(moment(p.load4(1, 0), p.load4(1, 4)), -438726);
}
```

```wang
if (frame == 10000) {
    p.set(3, 7, p.get(3, 7) + 1);
    AssertEq(moment(p.load4(0, 0), p.load4(0, 4)), 1106672);
    AssertEq(moment(p.load4(1, 0), p.load4(1, 4)), -868769);
}
```

On both backends each copy exited 1. Stdout was the exact healthy prefix of 4999 or 9999 lines respectively. The failure text included, in order of the two cases:

- `particle replay frame 5000 x row 0: expected 9639, actual 9641`
- `particle replay frame 10000 vy row 7: expected 1, actual 2`

All 18 process receipts reported zero active children. Each launch joined its own Windows Job before execution, with at most 110 s per command. Only this fixture was exercised, not a release suite, benchmark, other platform or general game-state determinism.
