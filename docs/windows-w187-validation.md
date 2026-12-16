# W187: Verified range reads from an explicit resource receipt

The ordinary Windows x64 MSVC CLI adds the read-only [resource-read command](resource-pack.md). It takes an explicit V2 receipt digest, namespace, asset ID, range and verification budget. It does not take the writer lock or change the store. A nonempty read verifies the entire selected shard and its EOF before releasing the requested bytes; it does not open unrelated shards. The binary response is limited to 1 MiB. Empty ranges need no payload read.

On Foshan, two Core cases ran once in parallel. One put a 2 TiB logical offset before a six-byte in-memory shard; the other rejected four invalid or over-budget requests before opening the payload. No large or sparse files were created.

Two real ordinary CLI invocations used a 571-byte fixture. While the writer lock was independently verified to be held and an unrelated shard and page were absent, the read returned exactly three bytes (nde) without a newline. After the controller changed one byte outside the requested range in the selected 11-byte shard, the CLI refused with empty stdout. Both processes reached their expected exits and were reaped; the exact temporary fixture and working directories were removed.

The verified W187 paths were measured in combined test tree 1c84efebc0f088a8a8a17441d0f3ecb15506a977 and merged byte-for-byte; separate symbol-query changes in that test tree were not included in this milestone. This is not a claim of real multi-TB throughput, production application integration, crash recovery, or authenticated partial-shard streaming. D08 remains open. No GitHub Actions, full regression, or other platform checks were run. Overall estimate: 79.30%; foundational contracts: 7/25.
