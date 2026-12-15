# Verification: checked local PackedList<float32> (Windows x64)

## Exact source

The production implementation and two Wang inputs were first pinned at
`07f13999f3b4215e30a9def75660c77827c94e43` (tree
`75e0d585cd1e0c27754c42af6b0787545c4430a4`, parent `6c63d4df`).
The final consumer source was `ed18e3efb5fd879f57ff1e16b6cdf64f8fd6d553`
(tree `3fe635a43b26770263f7d528f688492c5fc38ff8`, public base `620a1108`).
The two inputs were unchanged: functional
`75EF8A3EBBED6FD41CD9A81168B62291D27958ACA023862CBAAC3B498258A9F0`,
allocation `58FBBB4851BCC77AB65D031530BB9FDCB09299C0BB4DE7D5EF074C9B8DB5AA02`.
The build input manifest pinned the 45 combined paths and 12 other build
inputs; its SHA-256 is `866AF2214F1410B896998921F3BD52A434C90CE0ABD718BF8D5C14B986A44438`.

## Checked source and exact shared compiler

- On the first source pin, `cargo test --locked --offline -j2 -p wang-core --lib -- packed_float32_ --test-threads=1`
  ran five and passed five; 146 filtered out. It checked exact owner/alias
  identity, whole-value use and storage/erasure/escape rejection **at check time**, both snapshot
  capabilities, the arithmetic ceiling, the original backing and prefix
  after an injected refusal and stable owner identity through growth and
  release. No deliberately failing Wang program or OOM was executed.
- The actual unit PE and local dependency file were
  `wang_core-2f0902cb067af24b.exe`
  (`0195D60657DEF8A427A50431C61C921E7927DBE047C0F537CB9FE47FF019003F`) and
  `wang_core-2f0902cb067af24b.d`
  (`9616055EAFDD40F297DC2C31744A9CE6E0FE0BA74D1EA328E76D850BB5BBC97C`).
  The 11-entry unit receipt index is
  `DDB9FC7D7A1A74F178DEFDA10BAB54F95859145BBA2BF225B9424F0176689A66`.
- The later combined source produced one default CLI with `cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`.
  Both Cargo processes were enrolled before execution; PID 132100 (unit) and
  PID 50696 (CLI) completed with exit 0, both output streams at EOF, a reaped
  root and no active members without forced cleanup. No runtime C or COFF
  was rebuilt. The new CLI contained the four exact Win64 objects, the Types
  input marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`
  and the expected `cli.wang` bytes. This was not the earlier warm image or
  its earlier aggregate dependency file.

| Measured producer artifact | SHA-256 |
| --- | --- |
| `wang.exe` | `38D10A5F3D295BADE461B88549360320CB3E0514C9C9709E9749CBECCED7F0CC` |
| Fresh aggregate `wang.d` | `8B1DCBFCF1E0B9F03C0A261C6624FF06AD86277F021EA183E7DA610D4B6272F1` |
| Actual core `.d` | `5DCC1BD908CF6B629F06B7EC27AEE14E9BC08F9786C64437AD0E1CA9F3C4768E` |
| Actual AOT `.d` | `625EBCE747093FEB51115EB4B1F2A14F953908D6831D36377E4404BC6C215EDE` |
| Actual CLI unit `.d` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Producer `receipt.json` | `2B6E6DCD66E812FE754E1504A080DADD75862310D6C052678B16E91BADEFD866` |

## Observed Wang consumer results

The one frozen CLI served eleven jobs: two read-only fixture formats; source
VM, package build, normal self-link, cold installation/run and independent
real Win64 PE for the functional input; self-link and isolated execution
for allocation accounting; and strict validation of this change and the
foundation specification. All eleven first attempts exited 0 with stdout and
stderr EOF, natural active count zero, and no forced stop.

The three functional outputs matched the independent bit oracle exactly:
19 LF-terminated decimal lines and 111 bytes, including positive and
negative zero, smallest positive subnormal, largest finite value, both
infinities, numeric canonical NaN, an alias-observed realloc, independent
scalar value copies, a second zero-capacity owner, and the existing
`List<int32>` argument-order trace. The archive contained one source module,
no links, and both required capabilities `Bytes` and `List`. The temporary
source copy was removed from the cold path, which held only the ABI 2
archive, and the cold invocation received a new home.

In the separate quiet allocation PE, the code appended nine values, grew
8→16 exactly once, and released the one owner. The allocator emitted:
`wang-memstats alloc_n=3 alloc_bytes=296 free_n=3 free_bytes=296 cur_bytes=0 peak_bytes=296`.
There was no stdout. That is process accounting for the measured descriptor
and two small backings only. Deallocation accounting does not establish OS
RSS reduction, large-block recycling, VM-wide allocation counts or general
`@NoAlloc` behavior. The upper limit and failure handling were verified with
bounded arithmetic and a VM refusal oracle, not a real low-memory Win64
experiment. The work does not close arbitrary packed or dynamic List
layouts, cross-frame or async transfer, FFI, or another platform.

| Consumer evidence | SHA-256 |
| --- | --- |
| Identical VM, cold and PE stdout | `33C77B06E4D8828D8945AB6660B9899825FD6695D27D8B52FC60ED7992041205` |
| Source-free ABI 2 archive | `CF0FAA5511B4A3FE5EA7A6F193A06587D1E95BD9BE30CF2A5146F04341EA6D9A` |
| Functional Win64 PE | `604B1187E8E256535C07FACAAA88E5370DEB1821A26C43A889911CBF1CEE1C52` |
| Functional pack manifest | `A5B74A67282478DD9BB42BCEE574D306492518D4298A87A2CCE51D6D6B8435FD` |
| Allocation Win64 PE | `9E0D495BADCF0BD307FD87D156DD3240855AB97BC507B5C358BEC462B8FD2C6C` |
| Allocation pack manifest | `6FF33A86F3C6B239E5F9807839DE0028DF6443DCDABB2EC556B6B762184101A3` |
| Allocation PE raw stderr | `7C0601452DA033D3BF8DE890188DD5FDDB06D46984E523CBE29341B15160E0AD` |
| 85-entry consumer receipt index | `BAD9585C88F7A72B83BF445E1C99074FBAADED9CE95F26DF5108395FFADC8974` |
