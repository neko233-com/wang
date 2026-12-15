## Authority and ordering

The Rust caller opts in by calling `run_owned_archive(path, watch)` on
its owning thread. The local archive still passes the normal checked
NativePlugin consumer/target decode; the caller trusts the archive bytes.
No C or CLI entry automatically selects this mode, and it adds no
authentication or package/native trust inference.

Only the new first-install phase refuses ordinary/resumable/worker
or deadline admission at the compiler-resolved existing worker effect
boundary. Other native and embedded loading phases remain unchanged.
After a refused initializer there has been no Wang worker to wait for,
and the watcher has not started. This is an admission guard, not rollback
of all prior argument evaluation or synchronous initializer side effects.
The diagnostic tells the owning caller to move worker starts to main.

A successful install uses the existing actual once run or scoped archive
watcher. Runtime errors are reported before watcher stop/join. An initial
or runtime error remains primary if later cleanup also reports a failure.
The worker receipt comes from consuming the now-idle original VM after
the existing run drain. This does not add a deadline for arbitrary
accepted application work.

## Explicitly not covered

The result describes a successfully joined watcher and the single
VM's scheduler, not the lifetime of unrelated TCP threads, unmanaged
callbacks, external DLLs, library code, or caller TLS. It is not a
native module unload proof or an ABI extension. The existing loader,
archive format and C signatures are unchanged. In particular a legacy
host does not gain a lifecycle witness from an ABI version check.

## Verification plan

One focused local Windows `wang-host --lib owned_tests::` group, with
fresh temporary ordinary ABI2 archives and its real Rust host path:
once with an actual Wang task; watcher seeded from an actual old archive
before replacing its path, then true upgraded output based on the old
hot value; cold worker refusal; a separate original initializer error.
Use the real diagnostic streams and a bounded owned Windows Job. No
standalone DLL unload, old problematic program, artificial OS thread
failure, or whole suite.