# Verification: withdraw obsolete source-watch offers

Measured Windows x64 source: `ee6fe7731450c89ac382f99f8ba2bed2437141ec`, tree `fe4427383c6c0b461de087558c4af1db6f3da26b`.

```text
cargo test --locked --offline -j2 -p wang-cli --test watch_source -- --exact --test-threads=1 source_watch_withdrawal_requires_different_confirmed_bytes source_watch_rejected_new_edit_withdraws_only_pending_program
```

Two tests passed (13 filtered out). No other tests or spec validators ran.

- The byte-evidence test used an actual checked source offer. A missing file and a return to identical bytes did not authorize withdrawal. When a newer, type-invalid file arrived after an unavailable sample, its real rejected check provided the differing bytes. This test did not run a Wang program.
- One live CLI watcher tested four ordinary local revisions. A printed its first nested hold marker. B checked and queued while A was held; C's check failed before that nested call was released. A resumed with hot state `11`, obsolete B never served, and the same CLI process later installed D at the next controlled safe point, preserving `11`. The fixture required an exact stdout sequence and did not execute C. No restore or archive was run.
- Cargo was enrolled before execution (180-second cap), returned 0 and reached both EOFs and zero active processes naturally. The nested Windows watcher was enrolled before resumption, with inherited ownership and its own deadline, and reported `exit=Some(0) stdout_eof=true stderr_eof=true active=Ok(0) issues=[]` for the same PID observed by the fixture. No forced cleanup was needed. This receipt covers process termination, not a separate join guarantee for the CLI's internal watcher thread.

| Physical evidence | SHA-256 |
| --- | --- |
| Source/tool/COFF manifest | `21E611332B04A0CF5283B6C3E0FAE4305CCE0056F2BA064173704569DC02650A` |
| Cargo stdout | `4B1824668EAB929D3D2540AE1F2F3ABA4049FCD64506EFC3710826CDA2905553` |
| Cargo stderr (contains actual nested Job status) | `A411A48E4A957D36583CFCFFA20594BF8AE299CA1306E6ACBC15B96A45480B01` |
| Cargo Job | `7B4EADE15588E7B21C138EDFE253D142FCF17EC78A0A65A06FF6788044A20112` |
| Cargo-selected test PE | `EAE1A1A31526493C39D93C5CCB2BC7F712E0475E7ACEB9F4920FC875D4C71700` |
| Matching dependency receipt, including the actual CLI selection | `1F3F8B0A1D2B045ACEED530D7EAB0642124570B90BEACEBEF1D96D31C6C121D1` |
| Actual CLI PE | `611F3736BDF09A5010D36355462D0A0C04EC288547C26DC5C0CC5A9673EDBB38` |
| Artifact receipt | `3598B1DC4D0FAA504FFF91CE1B313175DCFF632D76D62E78CB8A4B4DA2D87C29` |

Only the positively observed source-watch mailbox case was verified. It does not revoke any installation already taken by the VM, promise knowledge of unseen writes, or establish ABI2/native/host/cross-platform reload parity.

## W73 integrated verification

The dedicated change passed strict validation on `605cda5d`:
genuine Job SHA-256
`41CB74CA317C6855933F6F65AF7285245A55EED57D36224F6DF32F613439A27C`.
The same affected canonical spec passed at the integration docs tree
`82a14d9757153ce82757c3cdfd4cf6acbabdedab` (tree
`291862edbcbcbc0565ab58b38258c57e0c7bd127`), genuine Job
`F37C1B7D190A3F974270A7BA6ADB929324B48AE7D44F9387444A51711685497D`.
The existing exact two-test record remains the actual live watcher
proof; the final unified CLI was not used to repeat that scenario.
