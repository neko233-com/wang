# Focused verification plan

Pending Windows x64 checks only. Use bounded owned process groups, capture both output streams and require zero remaining members.

1. With the default MSVC backend and no Hosted override, run `cargo test --locked --offline -j2 -p wang-aot --lib local_strong::tests:: -- --nocapture --test-threads=1`. Expect three cases: exact binding counts across regions, static non-admission of unproved stores, and Clone before old release followed by current-slot then peer cleanup in CLIF. Do not execute the excluded programs.
2. Copy only `tests/f2-local-strong-replacement.test.wang` as `main.wang` in a new directory. Use the reviewed default CLI to run it, pack it, link it with plugins disabled, consume the ABI2 library in a separate directory without loose source or shared cache, then run the resulting Windows x64 executable.
3. All three executions must exit zero and print `local strong replacement passed` and LF (32 bytes). Only the standard archive banner is expected on cold stderr. The sample checks weak expiration, old payload reads, clone sharing, early return, continue, break, normal scope exit and last-owner expiry with failed Upgrade returning None.
4. Run only `openspec validate replace-local-strong-owners --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive`.

No memory-byte counts, other targets, abrupt exits, arbitrary stores or whole-family closure are claimed.

## Windows x64 results

The isolated proof source was 8b6f92cc2fbf2c8dce8f06c665d7ca26dd94f17b (tree c71f563a080002e2e92e068c7fc86738c243f43e). One locked offline MSVC Cargo run selected the three named local_strong::tests cases exactly: 3 passed, 96 filtered. The branch/range case checked distinct places; the non-admission case checked unsupported bodies without executing them; the CLIF case checked the incoming clone before old-owner release and live-slot reads before scope exit. The executable wang_aot-f9e1ae16ef663a1f.exe was AA106352E4D69E76D89DCC54F0F3342EDCC08ABD99FF511F04B82D48B9F07369 (SHA-256); the proof artifact index was 217F141523AB49344E600201F00F720044BD60EBC3D2170B2C01924C07B6AB1E. The Cargo root was enrolled before execution, exited zero with EOF on both streams, and its Job reached zero naturally.

The single default CLI build used 6c63d4dfd40342f22c58cce3980319b800d6770a (tree 10d6468bcf66a825c474d977ebf8e0cecf05f67a). The frozen wang.exe was D809D4CCD673E68B9624E932864DF1FA69D19B7CF171A6CC0375ED6DBAA73E1F; the aggregate wang.d was 1B53753677DFEA824D7D113824D3F2BAF934D9B902ACB078DF890A4F7A64BE5C. The binary contains the four exact canonical AMD64 objects and the Types input marker 859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7. Neither runtime objects nor the embedded CLI source were regenerated. The CLI build receipt was 26D51837DC9585F5C45996AFFAD1EC0A3D838EA1AE17678120205D5C318F0D5A. A preflight initially required absolute paths in the unit .d; that file correctly uses repository-relative source paths. The exact aggregate .d contains the absolute checkout paths. Correcting that comparison did not compile or execute any Wang program before the first actual consumer run.

The authorized fixture SHA-256 was 45CFCE2DBECC99E3C34DCD653E8405040DDE6D7B8EE5FE5B1D3437F7B9B12DE4. All five consumer steps passed: source VM, packing, linking without plugins, cold run from a separate directory containing only the one-module ABI2 archive (zero links), and direct execution of the linked AMD64 PE. The three executions each returned zero and produced exactly 32 bytes (local strong replacement passed plus LF), SHA-256 979E83488420E011114A33488270997519A3DD0D4ABBE4511DCF9A25DDAA17B4. Cold stderr was only the standard installed-archive banner; the other executions had empty stderr.

| Consumer artifact | SHA-256 |
| --- | --- |
| ABI2 archive (also the isolated copy) | 465ABED078FA64E8F716146F5F643F1C70CFE8E03FBF3AE94BB2E1544CC79C01 |
| AMD64 PE | 095F72C5D168ECCD62F773E916012AD2EF7169282A96137DD2218BDE2C9B47B4 |
| Native package manifest | 2D499110F8AE886974550560650698B849DBBF503293C8C4B9DB962957E8FC63 |
| Five-step consumer index | 7A4B7CE72353850AB8D594BFEE2BA26606B67D400F9832C16A10075635FB73C6 |
| Consumer and strict-check bundle | B1CD380530134E5A8AFEA1C75075439A59629703EDDD9628916F2E388843D64A |

Both scoped OpenSpec strict checks reported valid. All seven Jobs were enrolled before execution, exited with both streams at EOF, and reached zero naturally. Cold and PE briefly still had one Job member at root exit; there was no forced process cleanup. These results apply to checked synchronous Rc/Arc<int64> local replacement, not the full ownership contract or Hosted behavior.
