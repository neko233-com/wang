# Windows archive retired checked graph

`owned_tests::watched_archive_old_graph_retires_before_live_successor_exits`
uses two finite, locally packed ABI 2 fixtures with the production Rust archive
owner and its actual watcher. A Weak is taken from the first checked package
before transferring that very package to the owner. It does not keep v1 alive.
The watcher must publish v2 with v1's retained state while the ordinary v1
worker is still parked. The v1 worker must finish using its original helper and
the Weak must report zero strong owners before the controller allows the
still-running v2 entry to return. Positive completion also requires the watcher
and the owner's ordinary OS worker pool to join without a worker panic.

The fixture uses fixed names in its newly created local directory, does not
change process cwd/env, and bounds both fixture waits and controller observations.
This is evidence for the checked project graph, separately from W85's public
example and shutdown receipt. It is not a claim that a native library, external
callback, caller TLS, or any foreign handle has retired.

The exact scoped Windows test passed on the frozen W86 candidate. See [W86 verification](../../../../docs/windows-w86-validation.md) for the result and release scope.
