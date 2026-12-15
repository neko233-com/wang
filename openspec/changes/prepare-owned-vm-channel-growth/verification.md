# Windows verification: ready blocking send with initially empty backing

Measured `9d0575af0ca4fefbdfd5bf318e07a47fa836bb18`, tree
`66b4aa1ac575be817d1e646e3ad431ef24410a0c`, on measured W73 product
`73302f07f9cad83373cb2992393fb5e0e5166cae`. The previous channel unit
test file is byte-identical and its cases were not replayed.

One actual Windows x64 command:

```text
cargo test --locked --offline -j2 -p wang-core --lib -- interp::ordinary_ownership_tests::channel_growth::owned_initial_channel_send_prepares_stock_growth_before_serialized_delivery --exact --test-threads=1
```

**1 passed, 0 failed, 0 ignored, 0 measured, 206 filtered** (0.01 s reported
by the test harness). The single finite fixture covered both orderings:
zero-backed, logically ready capacity-one channels grew to the same real
backing capacity as a separate unowned stock first Send. Its bounded,
acknowledged fence observed real backing preparation with length still zero.
The positive case committed the payload once before a later close. In the
other case the owning close flag was published before release to the final
gate: no payload, no later marker, channel still open and normal independent
use still possible. The grown backing was not rolled back.

The original root assertion, actual Task terminal, body retirement,
ledger retirement, Arc capture release and join of the fixture's worker
were checked separately from queue order. No external endpoint, watcher,
CLI, source-free archive, native Wang program or spec validator ran. The
fixture executes only its new finite checked Wang bodies in the private
Rust VM unit harness. It is not a proof of heap bytes remaining unchanged
after a racing close, or a latency/preemption claim.

The installed toolchain identifies Rust 1.100.1 (`20ddd0171`); its local
rustdoc copies of VecDeque and RawVec source substantiate the same
one-element amortized path for full nonzero-sized backing. The audit is
not an OOM injection or heap benchmark.

## Raw evidence

Local bank: `w74-owned-channel-growth-9d0575af`. Cargo PID **116060**:
before-execution enrollment with zero competing Cargo roots, real return
**0**, both raw EOF, natural Active=0, no forced stop. Recorded 60,464 ms
under 180 seconds; not used as cleanup proof. All digests are SHA-256.

| Artifact | SHA-256 |
|---|---|
| Guard script | `A6960FC02EC1B35F471564B5DB5728B46141720559EF1B6A8FDF9FACED54D9A0` |
| Receipt index | `219500CACF548A471886B429A93A7E911E40B6E8BABD6E5E4D8AA9FE38E5A923` |
| Exact argv | `E2E2A66C673DDA77F333D9D59CE4C6019F705D2C896C1915E40EF26BC7AFA9B0` |
| Root result | `8B41C188F2DBBE72DEFDFAC955E7FD5E21CE62FD5DE347510E3AD19D0BDD1A9D` |
| Raw stdout | `4FC96C513EA9FC6FD198C09C0E8DB35504A363D17D80816A45266CC81BC5E506` |
| Raw stderr | `C9EC5AD53FF3A6DDE0F86E0FDA7F640E68F3A0ED1C4AC44F5C7C1EA6C4DF3509` |
| Actual unit test executable | `D3E6BDEC8810A0EA84CCA7D9970ADE485D813779F9F4D020D81B7D32A349E84A` |
| Matching unit `.d` | `B42F96DBC87954A97B09047A1A9D9B33F2B7206213C2F409AA76F38939FE4073` |
| Local VecDeque source HTML | `D0220684C30DA1ABA64E6658FAD1EC41B6C3D2B8631180157EA67AC7F14E5CC8` |
| Local RawVec source HTML | `A8D57236ECA09DB2DB0AE2FB3B213D29B9B3B8F9BBCC56A859F6C3E044642569` |

## W74 integrated verification

The original measured VM unit remains the runtime evidence. On the
older producer-only parent, the dedicated spec initially validated
syntax but could not preview archiving because the W73 canonical
requirement was absent (index `9418BE71F717C9FF15849ED28F09C6E7677D16D4360648F007F67708D88FA007`).
On actual W73 ancestry the next exact check found that a MODIFIED
delta must retain the old scenario heading (index
`4A5C871DA63435CDBF61BB3DB0C59B58CFFCDB35FA53B0813DDED4B1890B983F`).
Restoring only that heading produced a clean dedicated check on
`6b2ac13f`; actual receipt
`D36A711530E77E645D5ABC782B23A7EE231BF30AE2E153E543B514CA7D666BB9`.
The canonical coroutine spec was validated separately on the integrated
docs tree, not by repeating a VM unit or claiming a standalone CLI race.
