# Windows owning archive: failed initialization, then recovery

This is one Rust-owned archive watch session, using the unchanged
`crates/wang-host/examples/owned_archive_live_reload.rs`. It covers rollback
after ordinary initialization starts, not decode or schema refusal.

Pack the three files as separate ordinary ABI 2 `server` archives. In newly
owned source directories, copy the corresponding file to `main.wang` and
write a minimal `wang.toml` with `[package]`, name
`r12b-owned-rollback`, entry `main.wang`, and the version below. No
dependencies, build hooks, or external sources are needed.

| Source | Version | Role |
| --- | --- | --- |
| `V1.wang` | 1.0.0 | Installed owner and gated old worker |
| `Rejected.wang` | 2.0.0 | Same hot schema; benign invalid setting in a new global |
| `Recovery.wang` | 3.0.0 | Compatible publication and new worker |

All watch controls are fixed leaves in a fresh, private
`r12b-live-<nonce>` directory, initially containing exactly the v1
`live.wanglib`. The fixture programs neither launch external processes nor
write files. Their clock/short sleeps only bound and pace control waits.
The supervisor atomically replaces complete archives on the same volume.

1. Require both `W87_V1_ROOT_READY` and `W87_V1_WORKER_READY`.
   Keep both control leaves absent and install 2.0.0. Require the actual
   watcher offer and the VM rejection diagnostic naming `candidate_setting`,
   the failed assertion and the old module remaining installed. Reject any
   `W87_REJECTED_ENTRY_*` output.
2. Create only `allow-v1-rollback-probe`. The live v1 root must print
   `W87_V1_ROLLBACK_PROBE_107_POINTS_11` while its original worker still
   waits. Value 11, not the candidate's staged write 77, proves rollback of
   the scalar; helper 107 proves the installed project was restored.
3. Install 3.0.0 with the original worker still gated. Require its real
   watcher offer, then `W87_V3_ENTRY_211_POINTS_11` and `W87_V3_WORKER_229`.
   Only then create `allow-v1-worker-return`; require
   `W87_V1_WORKER_117` from the old worker.
4. Require VM exit 36 and the unchanged example's natural watcher and
   native worker-pool join receipts, with zero worker panics and no tracked
   child process left. Negative/time-out markers cannot substitute for a
   successful ordered outcome.

Unlike W85's direct successful replacement, this exercises a rejected staged
initializer followed by a successful reload with an already-live worker.
It does not repeat W86's Weak proof, attest C entry points, or authorize
native library/foreign callback/TLS teardown.
