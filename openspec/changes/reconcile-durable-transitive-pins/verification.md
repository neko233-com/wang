# Acceptance plan — not run

Use the current default Windows x64 MSVC target and matching runtime objects.
Use a private Cargo target and temp directory, no optional Wang environment
flags, dev/test debug info disabled and native Git first on PATH. Pre-enrol
each outer process in a private bounded Job and record its exit, both streams
and remaining member count. No separate CLI build is necessary.

```powershell
cargo test --locked --offline -j 2 -p wang-cli --test identity_application_lock -- --nocapture --test-threads=1
openspec validate reconcile-durable-transitive-pins --strict
openspec validate package-registry-git --type spec --strict
```

The fixture creates only disposable, locally initialized Git repositories.
All subprocesses have fresh environment blocks, a private home and config,
disabled Git transport, and a 25-second Job bound. No fetch or push is needed.
Record the tested source/tree, actual CLI, fixture, dependency files and
archive hashes. These are expectations, not a result:

- One healthy ordinary source run should print 42. With the same two
  `shared` dependency keys, package display names, namespaces, versions,
  module paths and declaration IDs, two exact origins and commits must
  produce distinct identities. Stable source and archive-backed queries
  must agree. No archive is executed.
- Leaving out the application's transitive row must keep the proven IDs.
  Another key, another origin and a spelling differing only by a final
  `.git` must not supply the row. A selected conflict must fail in ordinary
  checking, provenance publication and source-backed verification, without
  replacing a previously valid archive, modifying locks or moving Git HEAD.
  A direct call to a private imported function must still be rejected.
- With a deliberately uninstalled Git leaf of a local path package, require
  the lock error rather than a cache miss for absent or misreferenced
  declaring pins and conflicting, malformed or duplicated application rows.
  Matching locks must proceed only to the expected missing-cache refusal.
  No test grants a durable identity to a path package.
