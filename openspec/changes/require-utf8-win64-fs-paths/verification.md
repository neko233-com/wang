# Windows x64 verification: UTF-8 filesystem path boundaries

Measured on `483666f5169ceb74e08c999b0b6ed05e0ddbf465`, using the [same exact default CLI, Types object, first results, cleanup and strict validation](../enumerate-win64-walk-components/verification.md) as the inventory group. No second CLI or Types build. The [original gate](validation.md) is preserved, SHA-256 `5D955B73DE95CB0D91C63844A744AE3AD3BD8CE5912024A3D3B68CAA0F2DE252`.

| Input or artifact | SHA-256 |
| --- | --- |
| [Consumer](../../../tests/fixtures/fs-utf8-paths.wang) | `3DAFEAD4E4EF5495FC6F10DC1F1D502C1A0F3513B33ADC6E3850AC18069E27E9` |
| ABI 2, main + fs + os, 17,719 bytes | `1698ABAB4FD3FDA0ABD7BFD08F067788A8AE63FC144D33F5B1A69607799AC7F0` |
| PE32+ AMD64, 70,656 bytes / pack manifest | `87F65A0C99D1830B8C6073AD895EFC89FC8ABE0822B2AD08B8D5AA38D458D14D` / `54FDB4FBA36A71F5B463DB2323595443B3B9715F3F351957A3BD7852265A3E71` |
| Source VM, 939 stdout bytes | `D654ADF03ECFA1AD94D672C09C83105D5CFF5026AEEE596563C96CD16CEF9140` |
| Isolated source-absent ABI 2, 947 stdout bytes | `FCFE5C1B514CBAE7C379503DED8A944FB6F238FC36D37083020096343C54157B` |
| Self-linked PE, 945 stdout bytes | `289B04981697EB02D601E641CAF46DEAA5E9DF79B9E525F030ED733D44EEEF5C` |
| Same PE, ASCII control, 9 stdout bytes | `EC2D8E87D3C4CA8906936787850DDEA0EC145F7669F7D28C6713CDE1258A2911` |

Each real mode ran in a separate directory ending in `资产🙂`. The host independently checked the four lowercase UTF-8 hex lines against the actual root, asset, new directory and file. Scratch paths and generated names differed by design. All outputs matched their **own** oracle exactly. Host enumeration found only the expected empty temporary directory and zero-byte file, with the complete Unicode prefixes and numeric suffixes. Both original files retained their spelling and bytes. The program also verified metadata, missing-path diagnostics, cwd changes and the existing test-root hook. Only the ordinary cold installation notice appeared on stderr.

The PE's on-disk import address table (FirstThunk RVA 91400) matched the lookup table (RVA 91008): 48 names from kernel32.dll including GetCurrentDirectoryW, SetCurrentDirectoryW, GetFileAttributesW, CreateDirectoryW, CreateFileW, FindFirstFileW, FindNextFileW, FindClose, AreFileApisANSI and both text conversion calls. No GetCurrentDirectoryA or SetFileApisToOEM import. This establishes the linked surface, not a dynamic call trace.

The source and cold readers returned `exact`. The independently selected default **file** code page was 936, not a console encoding. A strict host encoder refused U+1F642 in the full path. The native narrow reader returned `InvalidPath` with the original UTF-8 path and no value; the consumer emitted `unrepresentable`, then `paths ok`. This checks an unrepresentable **valid** name; it neither injects malformed text nor proves alternate code pages. The same native image in an ASCII directory refused four embedded-NUL inputs and one overlong prefix, retained the old test root, created no temp parent and printed `ascii ok` plus LF. The two original filenames were the only entries: `save.txt` changed from `old` to `saved` and `save.txt.tmp-00` remained `kept`.

## Limit of the claim

The current path contract is not general Unicode I/O. In [runtime_types.c](../../../crates/wang-aot/src/runtime_types.c), `t_sys_resolve_a` checks the requested path and its lossless projection. The older internal `t_sys_walk_into` used by remove-all still uses FindFirstFileA / FindNextFileA and private narrow buffers; its descendant names are not returned as Wang strings. The public result is success or an error on the original requested path. This does **not** establish complete recursive enumeration, descendant identity, depth handling or error propagation for deletion. No removal operation was exercised. Also excluded: races, device names, alternate root forms, maximum limits, forced failures, other operating systems and any complete strings-contract sign-off.
