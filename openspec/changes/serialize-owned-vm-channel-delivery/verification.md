# Windows verification: owned ordinary channel delivery

Measured source `175685f7651e96b47143d7d1836d5b407f588092`, tree
`1495653c021599d5eadd5bcd397137739c723e5b`, directly on
`053447547c97c9302b9bd8999d281c481453d4cc`.

One actual Windows x64 command:

```text
cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests::channel:: -- --test-threads=1
```

**3 passed, 0 failed, 0 ignored, 0 measured, 203 filtered** (0.07 s reported
by the test harness).

- In the full-send case, the genuine worker had waited with a fully backed
  capacity-one queue. After close was observed, a worker with independent
  ownership received the original element. The canceled sender appended
  nothing and emitted no following marker.
- In the empty-receive case, the real worker reached the wait and was paused
  before reacquiring the channel. After close, an independent owned sender's
  value stayed available to a different receiver exactly once; the canceled
  receiver did not emit its following marker.
- The positive case covered both directions with the peers providing
  readiness before close. Each transfer committed once and was not undone
  by a later close. In all cases the channel stayed open through measurement
  and accepted a normal follow-up FIFO round trip.

The tests separately inspected the first root error and quiet drain, real
Task outcome, body retirement, ledger retirement and the original Arc
capture returning to a single reference. Each arrangement joined its own
two scheduler workers with zero panics, after the measured oracle.
The test-only wait fences were acknowledged, not timed out. No socket,
watcher, standalone CLI, source-free archive or native Wang program ran.
The tests execute benign finite checked Wang function bodies in the Rust VM
harness only. No existing case or OpenSpec gate ran.

## Raw evidence

Local bank: `w73-owned-channel-175685f7`. Cargo PID **51976** was the sole
member at before-execution enrollment, with zero competing Cargo roots.
Root exit **0**, raw stdout and stderr EOF, natural Job Active=0, no forced
stop. The Job result recorded 60,461 ms under the 180-second guard; this
elapsed time is not evidence for cancellation or resource-release latency.

| Artifact | SHA-256 |
|---|---|
| Guard script | `43520563EF4A33D7285BBD918CA426E758EDB2B82F03DF17BBEF0C4BCF45BAC8` |
| Receipt index | `C8FAB6FCCC6EEBFCE8D7409D6D51DD897D06D352472EE10A6DEBE625A14D2A3A` |
| Exact argv | `D20CD2AA268E4DA1F03A9054EBFF3A98F6DC9FB86E08D4CD87E347BA1E3AF372` |
| Job result | `A7134098164F447D3B885964C924E5336C9D7EA1242CB4D5BF6F88B77BA3405D` |
| Raw stdout | `9CE2E230EE1A7F36524D39BDA8A5577910EE6DA074C20218AB9F09249ADC9C73` |
| Raw stderr | `AB989B54CEA001D2FF67251F4ADEF1517A58BA2F6E1916C990E212F229CE45CF` |
| Actual `wang_core-2f0902cb067af24b.exe` | `AEB05CCDADF35505D075B4DC7AEAF174F8012BEAD16474B6B626FEEAB568664A` |
| Matching unit `.d` | `98C6CBB2AFA737E3010E79A4A6622383E8150A07CD3D73E68A43084E5090FC7B` |

This is not a proof of growing sends, all waits, application termination,
shutdown timing, embedding or broader ownership readiness. Unexpected
timeouts would be failures, not evidence of quietness.

## W73 integrated verification

The dedicated strict check on `25e7aacb` passed, SHA-256 of the genuine
Node Job receipt `BE1DBF26A1B703F088A1E081BA48BF18ACBF7D0B3BEA0176A7DD2AEABB15D6EA`.
The affected canonical `coroutines` spec passed independently on
`82a14d9757153ce82757c3cdfd4cf6acbabdedab` (tree
`291862edbcbcbc0565ab58b38258c57e0c7bd127`), genuine Job receipt
`F186F04A78AB62A9A5EF4FF964680A7624E81B70EBD07B5347D2B43E35C9670F`.
Only the three previously recorded local VM unit probes are runtime
evidence here. No new standalone CLI race or growing enqueue proof is claimed.
