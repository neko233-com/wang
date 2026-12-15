# Win64 atomic text: focused verification

**Measured source:** `726e72a261d8f1a4e4b4f3837ca3547e721f7695`, tree `460b099f56e35bf19a9a3b2baf560fb7e470a4f2`, on Foshan Windows x64. Its eleven W54 files match `e6782fd94c56f8474cf6548d125a3d127dc6ff58`. The following evidence is for that combined source, before this notes-only update. The [original procedure](validation.md) is preserved; its pending label describes the pre-verification plan. All digests below are SHA-256 unless noted.

## Build identity

One private `-TypesOnly`, then one default `cargo build --locked --offline -j 2 -p wang-cli --bin wang`, debug information disabled, no optional modes. The dependency file identified the measured tree. The sealed CLI contained the exact four objects, new source marker, fs and os modules. Neither the prior public Types nor the three companion objects were rebuilt in this gate.

| Input or receipt | Digest |
| --- | --- |
| Original validation.md | `B4A841A63BACBAF293917E22C626F175031DEC1F0CDBF200424622B9ACF160F7` |
| Original tasks.md | `FE35D74DFBB1DB07E5740B7933074DACBC50E51D5C2E9916762A7D3BA6454102` |
| runtime_types.c, physical CRLF | `22B5DC4FC0B8A83475195CB9BAC5867842DFB8A0A3292EA52C5C95FA9ACBA2EB` |
| Six-input marker after `wang_types_input_v1_` | `42a7126b39ca6d6b6eb7f627292535c40f37910b5b8366482c01423fbd6b73cc` |
| Previous public Types, excluded from candidate | `E4209285A16FEF0E43E324E9033B27E4EF38F4399CDFEA88059DA35527F06147` |
| Candidate Types | `BFC3352EE880308E0D12D68D3E7868B49A01C66F01E09CF1E659C4B316C09E2F` |
| FS | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| Sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| Log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| wang.exe | `289AE73DADC9B13207D252268D1C56C2F101A9BC1259496882249D61778E45B5` |
| wang.d | `DE2FB44B9B9DA3208DC1FF8D61ACFE3C4FEF914CA7F2F07A1BCB356E019995CE` |
| tests/atomic_text_save.test.wang | `6F0FBDBA596B484861C4AA64B9D8D772E4B8A39EC63E64CEBE882E1A722B6A59` |
| tests/fixtures/atomic-text-save.wang | `3B73CA98F59A1D1DB43025144069C309837A3C4D551D33599C8208E806F1A60E` |

## Observed results

- [Focused tests](../../../tests/atomic_text_save.test.wang): VM **3/3**, strict native **3/3**, no skipped, unsupported or failed cases. Missing directories, replacing a longer file, empty content, embedded NUL, a preoccupied sibling and failed replacement of a nonempty directory were exercised. Both changed Wang files passed read-only format checks. Strict OpenSpec passed for `commit-win64-atomic-text` and `stdlib-fs` on the measured source.
- [Save fixture](../../../tests/fixtures/atomic-text-save.wang): source VM, cold ABI 2 VM and actual self-linked AMD64 PE each ran in a separate new directory. Cold execution began with only the archive, the copied source removed from its input path and a fresh package home. Only the normal three-module installation notice was emitted on cold stderr. The archive contained the exact entry, fs and os sources. All three produced the same 16 stdout bytes (`atomic save: ok` plus LF).
- Each on-disk checkpoint matched the independent 65,548-byte reference: 65,536 copies of 0x78 followed by `00 E5 AD 98 E6 A1 A3 F0 9F 99 82 0A`. The NUL and all following UTF-8 bytes survived. The existing `.tmp-00` retained `neighbor`; the nonempty destination directory retained `locked/kept.txt` with `unchanged`. The error envelope included the caller path and nonempty kind/message. No additional stage was present. The three complete file/directory inventories matched.
- The same PE in another directory with `occupied` returned the expected `AlreadyExists` envelope for all 16 names occupied. The independent final inspection found exactly the original `live` target and 16 unchanged `neighbor-<digit>` files, not merely a nonzero error or a guessed filename.
- An unchanged [order_report](../../../examples/order_report/) built with the same CLI produced a real second PE. Its paid-only invocation wrote just `weekly exports/2026/paid report.json` under the previously absent output root: 200 bytes of UTF-8 ending in LF, CNY net `60.17`, paid IDs `0001` and `0003`, no stdout or stderr. Input digests were unchanged. Both PE manifests identified bin-aot with PE retention data; both images contained the names FlushFileBuffers, SetFileInformationByHandle and AreFileApisANSI.

| Artifact or measured result | Digest |
| --- | --- |
| Save archive, 17,361 bytes | `905D3BA20EE1B91C39174D0BEDD31EE1E00BB4901753DC2420A6194E92CAA66F` |
| Save PE, 57,856 bytes | `3C94F1CFEE09D2CBF19E0154108F3B798F611193D0331381665338004C6E859E` |
| Each checkpoint | `138F6428C9A4BBB0BB3D7DD0DE67A4EF3288BBC953B73A287F25BD3155C11773` |
| Each save directory inventory | `86CBA35511D6A08541D441FB783FE446B0E73AD6CBC5C6B18F3CAE40B8AF11DA` |
| Occupied directory inventory | `80F2EEB6769281195EAECC6B3142C08FC9B083978B27908F197BFF7CD1B01833` |
| Report PE, 133,120 bytes | `19CC4B93DF88DDE89FEBBF2D0A1AE8FC68079817838611A9712E574F2FCD1763` |
| Paid report | `7507F36CA24B92E47CF90C5F028FDFED5563E086DA53CD0680F7A965C55EE654` |

## Process ownership and limits

All 16 bounded Jobs were enrolled before execution. Each root exited 0, both streams reached EOF and the final active count was zero. Fourteen drained naturally. Only the two compiler Jobs needed helper cleanup: Types PID 58960 owned vctip 110428 and Cargo PID 131760 owned vctip 11452. Both were stopped through their own verified Job, not by image name. No repetition. Local receipt set `wave54-726e72a261`: `types.sha256` digest `39BCCA85A67CEF818A644101438B015D5D35A9C8BF5AA5D114262C1B4C1CB434`, `cargo.err` digest `809DED2E36E94B7AA2A2B9ABDAA5D658B5ADF69384CBBEE829C6C689AD9F200A`, `summary.txt` digest `A615B1267DB2219179051DF67C553E88A78DFB595B646553B8291D55F4634558`.

By implementation review, a successful rename on the exclusive staging handle after a complete write and flush is the commit point. Before commit, errors retain their first mapped category and cleanup requests disposition on that handle only. Failure to mark or close may leave residue. A close fault **after** commit reports a committed replacement; callers must not assume rollback or blindly retry. No OS fault injection, crash recovery, power-loss durability, concurrent namespace change, exhaustive code-page coverage, non-Windows backend or wider filesystem acceptance is claimed.
