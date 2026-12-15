# NativePlugin owning watcher: restoring a live image

The opt-in Rust `run_owned_archive` watcher now keeps the digest of the
exact checked ABI 2 bytes on initial install and later mailbox offers. The
owner VM compares that offer with its actually committed image at the
restartable safe point. The watcher does not decide when bytes are live.
An already-installed image can still supersede an older pending offer, but
does not itself restart the entry or change the reload count. If an intervening
image really committed, an old image instead takes normal checked replacement.

`owned_tests::owned_archive_digest_skips_restored_live_bytes_at_vm_boundary`
uses a real NativePlugin archive observer, checked local packages, and the
production owned installation/mailbox path. It checks a benign initializer
rollback, exact restored v1 bytes, and a genuinely different later commit.
It observes the VM reload count; it does not spawn its own watcher thread.

For a full outer owner witness, reuse the three ordinary fixtures in
`tests/fixtures/owned-archive-rollback-recovery` and the unchanged Rust
`owned_archive_live_reload` example. After the predicted failing initializer
has rolled back but before opening its old-root probe control, restore the
initial bytes with an exact same-volume atomic replacement. Require the
owner's post-enqueue v1 message, then open the old-root probe control. The
v1 root and worker readiness markers must occur only once; require its
unchanged probe, the genuinely different v3 entry and worker, original worker
completion, and normal joins. Merely observing a file or a watcher message
does not prove publication or absence of a restart.

Legacy C owner and CLI interpreter routing are unchanged. This is not a
foreign DLL, TLS or callback teardown claim.
