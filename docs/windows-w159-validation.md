# W159: authenticated release ordering and bounded resource catalog pages

On Foshan Windows x64, five targeted tests passed in two concurrent jobs.

- The in-memory release order component refuses old, duplicate and conflicting authenticated sequence numbers. It retains the first pending candidate and advances only after a successful commit. A higher sequence can reissue prior content. This is a component test; the component is not yet wired into the App update owner and does not persist across restarts.
- The pinned resource catalog page binds metadata to the project identity and reads into a caller-provided buffer via the existing 64-bit shard mapper. Tiny synthetic inputs checked cross-shard reads and offsets beyond 4 GiB and at 2 TiB, as well as refusal of wrong digests and invalid ranges. No large or sparse disk file was created. This is not a complete persisted catalog or a throughput claim.

Both jobs exited naturally with complete stdout/stderr, zero active processes and no remaining owned scratch directories. No broad regression or hosted CI was used.