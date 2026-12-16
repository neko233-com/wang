# W201: Read a verified range from a persisted partition index

The opt-in Windows x64 MSVC `wang resource-partition-read` command accepts an independently retained partition-index digest and a bounded byte range. It checks arguments before opening the store, follows the selected child only, and verifies the complete selected shard before returning bytes. It adds no writer lock, store mutation, fallback, or activation.

## Foshan verification

The measured source was commit `1f38289a6dbe46d3f1a18622630509be2fa4479d`, tree `113d556835d131134b5d35c8d3838dddc48c1b79`. The first compile failed with Rust `E0716` in the test fixture. Binding the uppercase test input to a local fixed it; the original failure receipt was kept, and no test ran from that build.

- The focused Core test verified that noncanonical arguments, out-of-range output and overflowing arithmetic are rejected before opening the deliberately invalid store. It passed once with empty stderr. Terminal SHA-256: `67BE6992D792AB792BB4A676148EE87D9A6D99D525348A730877ABEEFB831E10`.
- The normal CLI was run exactly twice against a 916-byte fixture, with the unrelated child and writer leaf absent. The valid read exited 0 and wrote exactly three raw bytes, `bcd`. The wrong pinned digest exited 1 with `E_RESOURCE_PARTITION_READ: resource partition index digest mismatch` and empty stdout. The file identities and bytes were unchanged in both cases. All three processes exited naturally and were reaped with both streams at EOF and no remaining Job processes. Only verified fixture files and empty owned directories were removed. CLI summary SHA-256: `A790D3658B6A356220EE1A73BE61CE28190116F34A8662929D7C8C1F5376AF02`; cleanup SHA-256: `1A92AE93BD9D3C74C5C47A2BA3E1990B3DA2A81FDF83C277343CC02CC82F9AFE`.

These runs verify selected reads and refusal without output, not automatic revision publication, an active pointer, crash recovery, actual large-project throughput, or other platforms.

## Focused Windows runner scratch retirement

The independent [focused-matrix scratch change](windows-focused-matrix.md#private-scratch-retirement) was checked on source `859674fa4e7868c75fccfd6a5605830e88f96f4c`, tree `9c6764ae1f259e467101427f349e417e98955cab`. One assertion-only PowerShell case used a one-byte fixture: the owned test leaf and its empty directories were gone on exit. The shell exited 0, and both raw streams were empty and reached EOF. The outer controller nevertheless retained the private scratch because it found unexpected redirected host-cache residue. That failed cleanup verdict remains in the original terminal receipt (`D00C346629B85C093785410D44B7862016343AC39B34A96B557464C77C95A912`). A separate identity-checked cleanup removed the exact owned cache (234,260 logical bytes) and empty directories, verified the private parent absent, and did not replay the test or touch real AppData (`82AECC19DF9BE0A7959EE6EA44A27EC8679C6CF92E9C59EA12E1001746B17D40`). No unknown data was removed; the count is not measured physical disk savings. This assumes a cooperating private root, not a hostile filesystem.

No full regression, hosted CI, or formal platform gate ran. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
