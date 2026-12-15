# Single-line quoted YAML validation on Windows

[Planned commands and reference vectors](validation.md) stayed unchanged (SHA-256 `EA30171A6EAA91ED01550DC7658268F4329D456C02BC24E8FE5FBEA3F4D1E20D`). The implementation originated at `3149b1fb20e0c6519fd9425c7cf1377d9bb31502`; the **tested** C inputs also include the later [in-memory response correction](../fix-native-http-response-lengths/verification.md).

## Results

- [Consumer](../../../tests/fixtures/yaml-quoted-scalars.wang) SHA-256 `2CC99689D51B574D238E22A7590CF9C159AB4E6F2938A5F1BA224584C279F1C0`. Source VM, source-absent wanglib/1 ABI 2 and real self-linked AMD64 PE32+ each exited 0 with **15 lines / 370 bytes**, matching literal reference and independent host scalar-to-UTF-8 hex one byte at a time. Output SHA-256 `CC8CE91F3DCEF396C96D2F27583AE72B692F57A082A1DFECF5933F424331CA59`.
- The 13 mapping rows include the unchanged bare value, empty and closed multibyte scalars, escape boundaries, literal whitespace, embedded escaped NUL and BOM. The final two rows exercise ordinary JSON paired-surrogate and NUL handling, not YAML surrogate syntax.
- Five selectors each in source VM, cold and PE: `open`, `escaped`, `raw`, `surrogates`, `json-high`. PE alone also checked `suffix`, `short`, `range`, `unknown`. All **19** returned 1 with zero stdout and the expected YAML or JSON language diagnostic. PE distinguished raw NUL from malformed double-quoted scalars. No malformed input was run on an old image.
- Cold directory contained only the archive after moving the source copy away. Both entry and os matched their original bytes. Archive 5,719 bytes, SHA-256 `2DF477EE3E97882978579F590488A7CCEF835F84FC590DA94B4ECB21CF7A61A2`; PE 43,520 bytes `721321C0ECC14CA55D38C0922FF5D0DB784DC47D36E984038BCCC567B70EED30`; pack manifest `A0776F7F66EC07B4D57B29CA5740FB09136C79AFCB1049B08EA628D5A7B6E6C1`.
- Fixture format, strict `validate-native-yaml-quoted-scalars` and `stdlib-serialization` passed. This is the flat single-line quoted subset, not all YAML, unquoted scalar parity, general JSON number parsing or allocation failure.

## Shared Windows evidence

Foshan x64, measured detached source `212e00665d1ca9cb1f3512bf0ead4e78c26b49da`, tree `6320d9a985dd23cf111a3dcb97b83c94dc929490`. SHA-256 below identifies physical bytes, not Git object IDs. The evidence covers this candidate, not later documentation or a different integration.

| Input or artifact | SHA-256 |
|---|---|
| runtime_types.c | `6714C7E47A019A4478FFC4CF8284E83F9E06AFF50B1EA8EFC110F5FBE4CA08BA` |
| Six-source wang_types_input_v1 suffix | `98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98` |
| AMD64 Types COFF | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Types index, 21 retained files including all six inputs and four objects | `28BEB16CFAEE6A7DA0A07EF634678F9ACEE546652503D301CBA18CAF207E170F` |
| Shared default wang.exe | `03030E3DB6B3F903021F8A747AD4E875BC612AE96B39B86FEB78DA951A555FEF` |
| wang.d | `F167E9A98B18781E0357784ECCD74A0DBEDAB56D04C3078AAFDB6F537E8D846A` |
| BeforeExecution launcher | `154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF` |
| Types runner | `19EB2F7D9837019494CB57FDF9B00D82CE2A6C56F730F36731C6B03C3D5621A3` |
| Consumer runner | `D3DB68461F1E81B58B3AC2BFD52560ECAEEF3706A6A22C894D33C8E81431B530` |
| Combined consumer index, 230 retained files | `E3F3B2436D17DBB3BBC548B67242056DDBCECBE6408C99C07FF21EBC697950AE` |

One TypesOnly rebuild (PID 37156, exit 0, both streams EOF). The Job still held one verified compiler helper (vctip 41092) after grace. Only that Job was stopped; confirmed exit and zero active members. FS, sync and log objects were unchanged. The shared executable contained all four objects and the new marker. No second CLI build.

The two focused gates shared **35** pre-enrolled consumer Jobs: five build/run steps per fixture, 19 expected refusal processes, two read-only format checks and four targeted strict validations. Fresh home per invocation; no network. All 35 reached both EOFs, confirmed exit and zero active members without a cleanup stop. No whole suite or cross-platform claim. This does not establish dynamic Any-to-string safety or close the language string contract.
