# Windows x64 verification: native any → string

Measured on `5c162e9fde934f6682eb58425839f3764909c5c9`, tree `416af2628d4bde1ffb23a2b85d9cf4f988e2a33e`. This combines the local literal check from `d8301ef89379fdb4b8dd84a43de68f51bc10139e` with independent owner work. The eight changed hunks of the AOT source had identical added/removed lines; the merged lib.rs SHA-256 is `957BE3512C665AC84D98AE12EA525AB8ECC4E17F58CD85FA96F7A04E52B316BF`. The original [gate](validation.md) (SHA-256 `2B5B57D4E8A0275927C6D75F9812E5C74EBBD4F79F3FE9423AA8C82FD6C2841A`) is retained unchanged.

## Results

- Shared locked offline build: `tests::native_any_string_requires_literal_value_provenance` passed 1/1 (76 filtered out, Job root 83500). The positive lowering covered consecutive aliases, replacement by another literal and empty text. The same test checked eight compile-only refusals: number, replacement, dynamic parameter, typed parameter boxed as any, branch, loop, field and ordered Get as string. It required the specific diagnostic; none was launched. The combined CLI was built once (84264). Both Jobs reached both pipe EOFs and zero active processes naturally.
- Separate local consumer gate: **10/10** bounded pre-enrolled Windows Jobs reached both EOFs and zero active processes at root exit; no forced stop. The healthy [fixture](../../../tests/fixtures/native-any-string.wang) produced identical 28 bytes, including the final LF, in source VM (51560), a new directory containing only the ABI 2 archive after moving the private source copy (132680), and the verified self-linked AMD64 PE32+ image (79408). Packaging (81488) retained one exact module and entry, native linking (59824) used no plugins. No CLI or runtime rebuild.
- The representative numeric sample passed frontend `wang-check/1` with `ok=true` (33220). Only its native **build** ran (68004): exit 1, empty stdout, `E_NATIVE_ANY_STRING: cannot cast` on stderr, no product or fallback files. No invocation of a rejected image.
- Read-only format check passed (125160); both strict OpenSpec checks passed for the change (50544) and type-system-generics (33296).

## SHA-256 receipts

| Artifact | SHA-256 |
| --- | --- |
| CLI | `D3D28D6A99ED8288B10308DE23DDA1E0BD3732B44352D492E728DB387DB62E63` |
| CLI dependency manifest | `BCD990AF204259A70B2A79A6852918E2AC98B14029BB4D160E934538D1DE6918` |
| Reused Types object | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Fixture | `F6E921819C8800AB07B533D7650486D094BC2B9E12746EE8CB71F19C9AED0FD2` |
| app.wanglib | `67C7689E4BF48F51B85BF9D763C21AED137F8068C6EB2F7C813F5C38735F411C` |
| main.exe | `900E79A48C7A3D9C82158D5F15BAD687CC8CE5AB992E433C66E943117184A77F` |
| wang.pack.json | `6953631610584A2A6D0DDF534F3DA5EF49A3D266EED0BCE6D6F715CE555B65B7` |
| Three matching stdout streams | `F33F2CBFC0FC2A0EC98E3DE33C0751E610B1C78AE6E8F6804E4E7F0D1091B8ED` |
| CLI rejection stderr | `816D06F2C45E999435719F60EB39D271D8A11347F592A1F5AEE0C2771295CC18` |
| any-codegen.stdout | `7648719F86D470C8F25CAE7A6BF20B8BFA8F18D4497E0A4A4A8CEC1922F93355` |
| Shared artifacts.json | `B9F0C2A5218F3AA865413DE2678811BBA5096C3260D6E496C1C9D07A3DD1B1D9` |
| Local consumer gate script | `C2C3852B5C619199F1863640C5E33105D42B7797F9E973CA9BA78A8BC5EFE290` |
| Local receipts.txt (72 entries) | `C15F38BB2BC0D7DB913E3213C1317E476FCB5EBEFA34161095B99EB7C55ECCF3` |

This proves only the exact literal-identity slice. The positive typed string and explicit Json.Order.AsString control are not a proof for arbitrary stored JSON slots or aliases. General dynamic casts, ordered-container isolation, complete P0 strings and other platforms remain open.
