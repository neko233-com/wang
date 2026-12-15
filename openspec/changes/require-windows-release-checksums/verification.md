# Windows release checksum verification

Measured on Foshan Windows at source `e0f2eaac7206aaba5b339f897e9573410e6df32d`, tree `55480d0c0df5d31a01eb104d1e156ab3143f3a6c`. The Windows installer and its checked-in site mirror matched byte-for-byte and retained their UTF-8 BOM (SHA-256 `6A484320BE3161DDC7B38F01B4368824D635E1D11CE57A2BEE09B15252658F34` each). Fixture `tests/install-release-checksums.ps1`: `44A1374547CFE5074A81CDE7E12BC145E6ABC1B25EE303DFF50BB35ABCD24612`.

`pwsh -NoProfile -NonInteractive -File tests/install-release-checksums.ps1 -ScratchRoot <private-empty-directory>` passed once. One AST/source-mirror check verified that both release-selected activation paths follow the required checksum gate, package bytes are verified before extraction or MSI invocation, and the existing explicit local `-Use` branch returns before the release gate. Nine local helper cases covered an absent table, an absent table URL, download and read failures, absent and malformed selected entries, conflicting duplicates, identical duplicates with actual matching bytes, and wrong package bytes. The test loads only the two production checksum helpers and substitutes local synthetic input for the downloader. Scratch was empty after the run.

The change `require-windows-release-checksums` and canonical `distribution` specification both passed offline strict validation. All three Windows Jobs enrolled before execution. Roots 129468 (fixture), 64756 (change) and 70944 (spec) exited 0 with both streams at EOF and zero active members naturally; stderr was empty, with no forced cleanup.

| Receipt | SHA-256 |
| --- | --- |
| `focused.ps1` | `6D69D4401BCC9B2C057684D3A41C9014FBDC8E3518DEA8536C045A2C2ADA03E3` |
| `focused.out` | `1A6E84985D165563BF988D640EF7A1C6A6F7B2FB2AC7722A8FC6F7410CC7D657` |
| `focused.job.json` | `6BF4FCC71F38937E93D6A450F66EEB65BD82CD351267D8F0D00AA45CC2AA14D9` |
| `change.out` | `1FFAC23EB23AADFB028F3740A16DE90B1DEADE496B166A2C405D39E4DABF03A8` |
| `change.job.json` | `8601EC277CBC36A83E3D18E5A36306F2831BD39BD3D6AE5A27F9705FBE61C2A6` |
| `spec.out` | `2A7A30A058E97EECD9F8EE05644A64EED806101DBFF2E04CB334A9D01A87BE92` |
| `spec.job.json` | `623E12425E537670D8CED4E9985BDCE5ED06B78E5871E425588C694C570FAE78` |
| `tools.json` | `74931167F4D294FD3A3A7534E21144665A916AF7726CC580437D58F1EF7C45B6` |

This establishes selection and digest checks against the chosen release's table, not independent release authenticity. A cached existing installation requires a valid table entry; it is not rehashed. No installer entrypoint, network request, junction switch, PATH change, extraction, MSI, `-Use` execution, site deployment, or non-Windows workflow was exercised. Actual install, first-shell binary selection, activation/rollback, and uninstall lifecycle validation remain pending.
