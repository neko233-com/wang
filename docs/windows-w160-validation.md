# W160: App commit ordering and lazy project catalog lookup

On Foshan Windows x64, three focused tests passed across two concurrent jobs.

- The explicitly ordered signed App fixture rejected stale and conflicting candidates while protecting the pending release. The release stamp advanced at a genuine VM commit, not merely when the run call returned. A failed initialization left the active state and sequence unchanged. A valid higher-sequence reissue and a metadata-only advance were exercised. The fixture used tiny in-memory snapshots. Existing unordered APIs remain available. This is in-session behavior, not persisted rollback protection after restart.
- The pinned resource directory selected a single bounded metadata page for a requested asset. The test read across shards near a virtual 2 TiB offset and refused invalid root or page metadata before payload I/O. No huge or sparse physical files were created. This is not a physical capacity or throughput measurement.

Both jobs exited naturally, their stdout and stderr closed, and no active process or owned scratch directory remained. No full regression or hosted CI was used.