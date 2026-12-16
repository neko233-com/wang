# W197: Preserve aliases in direct hot interface arrays

An ordinary VM hot reload can now preserve a direct nonempty array of a supported local interface. It checks the declared array types and paired interface before consulting the snapshot cache, then verifies the concrete dispatch contract per distinct live type. Repeated elements and a separate concrete reference still share one migrated object. A previous direct array copy cannot authorize a nested alias or a read-only list alias. Empty read-only arrays retain their existing behavior.

Foshan ran two focused in-memory Windows x64 tests. One tested compatible alias preservation and rollback after an incompatible concrete method change. The other checked actual nested and read-only aliases, rejection before a cached copy could be reused, the old VM remaining runnable, and the empty-array control. Each process exited naturally, both streams closed, and the verified empty working directories were removed.

Measured combined source tree: 9df26d3f2a762c63532a956318702f5bd45cc409. The four W197 paths are byte-for-byte from that tree. This does not qualify arbitrary nested interface containers, other alias/layouts, persistence, or all of hot reload. No full regression, GitHub Actions, or other platform run. Overall estimate 79.30%; foundational contracts 7/25.
