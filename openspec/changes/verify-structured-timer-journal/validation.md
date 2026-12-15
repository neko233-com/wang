# Windows x64 room journal: fixed inputs and oracle, not results

Use an ordinary pinned Windows CLI for the [entry](../../../tests/fixtures/room-event-journal.wang) and its two unchanged package sources, [timer](../../../crates/wang-core/stdlib/timer.wang) and [heap](../../../crates/wang-core/stdlib/heap.wang). Compare both embedded sources and the three archive sources plus the main → timer → heap links to the pinned originals.

## Five expected records

Time is the injected dispatch clock in UTC, not the scheduled deadline. At 36 ms, save is late by 31 ms, coalesces three additional deadlines and next fires at 45 ms. The second 36 ms batch delivers timeout, not another save. At 45 ms, the earlier registration wins the tie and is next due at 55 ms. A separate closed event fires at 46 ms. One-shots have no next firing (`-1`). The intervening DEBUG is evaluated, but absent from every sink.

The following five lines are the oracle, numbered from 1. Each line, including the last, ends with a single LF. Use UTF-8 without a BOM. The complete ordered journal is 936 bytes, SHA-256 `D5E11C914CE2D509B38D12660EB38FD23F38BBF80F4BCBAADB768FBF63676CBE`.

```text
1970-01-01T00:00:00.036Z INFO  [room] room {} due=5 key="save" late=31 meta={"a":[true,null],"z":"猫"} next=45 skipped=3
1970-01-01T00:00:00.036Z WARN  [room] room {} due=5 key="timeout" late=31 meta={"a":[true,null],"z":"猫"} next=-1 skipped=0
{"timestamp":"1970-01-01T00:00:00.045Z","level":"INFO","logger":"room","message":"room {}","fields":{"due":45,"key":"save","late":0,"meta":{"a":[true,null],"z":"猫"},"next":55,"skipped":0},"stack":null,"code":null,"span":null}
{"timestamp":"1970-01-01T00:00:00.045Z","level":"ERROR","logger":"room","message":"room {}","fields":{"due":45,"key":"report","late":0,"meta":{"a":[true,null],"z":"猫"},"next":-1,"skipped":0},"stack":null,"code":null,"span":null}
{"timestamp":"1970-01-01T00:00:00.046Z","level":"INFO","logger":"room","message":"room {}","fields":{"due":46,"key":"closed","late":0,"meta":{"a":[true,null],"z":"猫"},"next":-1,"skipped":0},"stack":null,"code":null,"span":null}
```

| Application sink | Records | Bytes | SHA-256 |
|---|---|---:|---|
| `events-1970-01-01.2.log` | 1, 2 | 247 | `6A7FA85EE885EF75A36F1E3BFC8822CDF2FAAA7D63BBEC07B86A551A5C1CDC6D` |
| `events-1970-01-01.1.log` | 3, 4 | 459 | `3656283684065497D456AAD33D0070D8263E9EC61075B1A54FAD2F1BE79EDD75` |
| `events.log` | 5 | 230 | `0519989B33CC7AD6152C0B0D0C0581834EFF8849444C218F7A23B795D0C50865` |
| `stdout` | 1, 3, 5 | 580 | `4F4D6E5F90DCA064BF4695F083F0752DCEE022DA4A4D41B78EC68E30A1BE2BEC` |
| `stderr` | 2, 4 | 356 | `24A2DD77DAB1F5ABB37F6C7930FBEE2BDBC02327B917A8AB045FAF6812E81635` |

Check each sink against the specified rows, not just the digest or a union of both streams. Require exactly these three journal filenames; extra or missing files fail. For cold stderr only, independently require and remove one leading CLI notice `[wanglib] installed main v0.1.0 (3 module(s), entry main.wang)` and its line ending. Preserve the full raw capture. Do not trim, decode and re-encode, normalize newlines, or assume any relative order between stdout and stderr.

## Eight bounded children

Use a fresh private ASCII working directory for each consumer, initially empty. Keep all inputs, redirected streams and Wang homes outside those directories in the same isolated scratch area. Use a fresh Wang home per route; do not reuse logs. Redirect both raw streams before execution, pre-enroll each child in its own bounded Windows Job, check exit 0, EOF on both pipes and zero live members. No plugins, experimental switches, downloads, terminal decoration or clock reads as game input.

1. Copy the fixture privately as `main.wang`. Invoke `wang run <absolute-main.wang>` with the VM's empty working directory. Build separately from the same copy with `wang build-lib main.wang -o app.wanglib` and `wang build main.wang --no-plugins -o native`. Verify the ABI 2 payload, self-link manifest and AMD64 image.
2. Move the private source copy out of scope. Put only the archive in the cold input directory. Invoke `wang run <absolute-app.wanglib>` from the cold working directory and launch the actual PE directly in its own working directory. Verify the exact files and both raw streams from all three routes.
3. Run `wang format tests/fixtures/room-event-journal.wang --check`, `openspec validate verify-structured-timer-journal --strict` and `openspec validate logging --type spec --strict` at the candidate root. This is not a full log, retention, replay or platform suite.
