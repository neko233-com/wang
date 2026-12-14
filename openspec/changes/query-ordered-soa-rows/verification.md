# W45: ordered SoA row queries on Windows x64

Foshan, 2026-12-15 (UTC+08). The first targeted run passed. See the [inputs, commands and independent linear oracle](validation.md) and [W44 compiler receipts](../check-direct-strong-temporaries/verification.md).

## What was tested

The eleven changed blobs at `b5def61baa096cb6184d07730ef85f2548e62aec` and the unchanged binary package were identical on combined HEAD `dc1231ae5e18ba73031c908588f0a1bffd77fa2c` (tree `1c3fe5c3defc71e08042e131e8fd59ea8d7adabe`). The frozen W44 CLI was unchanged before and after this gate. Both package sources occurred as exact bytes in it.

| Input | SHA-256 |
|---|---|
| wang.exe | `DF55D3E3EB575967F3E2E3C683432611A6CCDD42F87F6E495CE935B73607463E` |
| soa.wang | `25E91EA9724A0733016C6BF52009A0D2D045D93A7E40077DB8076B0375F50272` |
| binary.wang | `95E51460B8E2AF036618CB29F3922ADB351DEA8F93AC4EB1E48EC4543A7C48DF` |
| soa.test.wang | `0B4CD2385019CF4047E86E4DC477747C2F0D750D92BDC3B3220791EB0ADFD6BD` |

`wang test soa.test.wang --strict -j 1` passed **16/16** without skips. The same test file under `--native --strict -j 1` passed **16/16**, zero unsupported. These checks exercise validation, ties, extremes, empty windows, malformed inputs and preservation of the backing bytes.

For each consumer, the three outputs below were compared independently with the expected bytes. Each run used source VM, cold VM from a copied ABI 2 archive after removing the temporary entry and changing home, and the actual self-linked x64 PE from `wang build main.wang --no-plugins -o native`. Both archives contained the exact three sources (entry, soa and binary). The cold install message was the sole stderr on those runs; neither the source VM nor the PE emitted application errors.

- **Example:** two lines, 27 bytes, unchanged particle output.
- **Independent batch:** 14 lengths × 2 directions × 12 intervals = **336 lines, 5,305 bytes**. The reference counts qualifying rows directly; it does not sort, call Wang or reproduce the binary search. The consumer also checked that the queries left the columns and neighboring storage unchanged.

## Artifacts (SHA-256)

| File | Example | Independent batch |
|---|---|---|
| main.wang | `6B6C1D8ED11AE91738F74D1C4EB3E1BE7CA33E1DD021BD302A5070F5263EE36B` | `9681BDCAFE40F96F8584E6EBF0CCDD4BFB8697C52D2E0861049FACE57EE19948` |
| app.wanglib | `DED3142C2534CAB557F725FB90BB512BB472C80D5BD2FB16FA750D91D374593A` | `6712B8DF1D3F74E59E9EB90987D8A1A08DD32B8CAD0B101D9949CD5E4833F36B` |
| native/main.exe | `14AADE8D6DF583301AF1F4F0A7934DACD51243846B407A955E0AEF613105224D` | `A126627A5C12385881C0B280087EB6DAF465058CB8B2AB612D9EB93D2B5A47A6` |
| native/wang.pack.json | `8107D5FB71F55026151ABEDB4C0623BC44F0A8EA0319ABDAE95375319ABA088B` | `A1D68E8C7A96264D8B3838E536D4A17534F006252B6C6846EBA9552D04E1C1AD` |
| Reference and each of three stdout files | `C3261744537DAA476D6E26BF00CE8DA6B5C18E28A50EEBDCF45AFCD1591CD9B5` | `5A7EDC3B0ECC93E8EF956B1A1263E1859595C09A0C73D9D20EB268F1555A62E3` |

## Process accounting and limits

All 14 Jobs were enrolled before execution, exited 0 and reached zero members naturally. No forced cleanup was needed.

| Step | PIDs (in order) | Deadline per command |
|---|---|---|
| SoA file: VM, native | 93016, 122576 | 30 s |
| Example: VM, archive, link, cold, PE | 74468, 117808, 85408, 52832, 81032 | 20 s, except 30 s for link |
| Batch: VM, archive, link, cold, PE | 78464, 51860, 111784, 105544, 99888 | 20 s, except 30 s for link |
| OpenSpec strict: `query-ordered-soa-rows`, `soa --type spec` | 61320, 25264 | 25 s |

Both strict checks passed on W45's unchanged change/spec files. Test stdout hashes (this run only, not golden timing): VM `C6A55C8DA061221CA993148A1226F0C01111F591D12DAEA0CF6F9198931C35A3`, native `437E59397BC6AE03445596848D1ECD7C7AB407A4FAD47AA0F591F31B6413CB1D`.

The fast bounds queries validate only the row IDs they probe. They require an already ordered window; if the keys or index may have changed, sort again or require a full `is_ordered_rows` check before searching. Neither concurrent mutation nor arbitrary aliases are covered. No throughput, allocation, other platform or full-suite claim.
