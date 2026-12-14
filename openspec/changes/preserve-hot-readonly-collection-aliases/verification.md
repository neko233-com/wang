# Windows VM: hot collection view identity

Baseline: `6f087b426e9869c4c502ad6d49bcd21116dd6ac5`, Foshan Windows. Experimental typed async disabled.

## Actual source-watch failure

Verified Wang CLI SHA-256 `69D681424CDD135D5DB15E2186EB2B6D28197AFBDA8E8117B048F509E7D6583C`. Use a local package with `main.wang` as its entry and run `wang run --watch main.wang` under a private Windows Job (12-second limit):

```wang
hot var xs: List<int> = List.New();
hot var view: ReadOnlyList<int> = xs;
fn main() {
    xs.Push(1);
    Io.Println(xs.Len());
    Io.Println(view.Len());
    var tick = 0;
    while (tick < 100) { Time.SleepMs(40); tick += 1; }
}
```

After reading the first two lines (1, 1), atomically replace the source in the same directory with only `tick < 100` changed to `tick < 0`. The original build published the new program, printed **2, 1** instead of **2, 2** and exited normally. PID 67944, job active count 0 after exit. This is a state consistency failure, not merely stale editor output.

## Focused verification

```powershell
$env:WANG_P01_TYPED_ASYNC = $null
cargo test --locked --offline -j 2 -p wang-core --test hot_collection_views -- --test-threads=1 --nocapture
openspec validate preserve-hot-readonly-collection-aliases --strict
```

On Windows the runner split Cargo `--no-run` (180 s) from the exact harness (25 s) and reaped both handles. Unmodified VM: 0/4, including the same safe-point result 2, 1. Repaired VM: **4/4**, safe point 2, 2. The other cases cover three successive swaps with all four collection backings, equal but independent owners, multiple views, both field orders, an incompatible view, a failing initializer after a staged write, and a healthy retry. Rechecked owned PIDs 67944, 88352, 99560, 103696, 132968: none remained. The existing CLI digest was unchanged. No full suite, platform matrix, native benchmark or engine sign-off is implied.
