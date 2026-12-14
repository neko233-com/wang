# Win64 UUID: W43 joint receipt

Foshan, 2026-12-15 (UTC+08). The [joint gate](../lower-win64-text-stderr/verification.md) records source and object identities, the exact offline Cargo command, both test names, raw report digests and Job cleanup. The W42 change required a full FS + types build instead of a separate `-TypesOnly` invocation. One Cargo invocation against `b86638aa72d4794d02559ca5fc521dae3db509e9` ran the exact case `uuid_fields_in_source_cold_archive_and_win64_pe` once (1 passed). No second UUID run.

## Measured artifacts

| Artifact | SHA-256 |
|---|---|
| runtime_types.c, raw CRLF | `61B6C8F07C617DCAE02EDDB0C7F7DBC69B0AB340FF8F3F7168D328DFC79BAA5F` |
| crates/wang-cli/tests/support/uuid_windows.wang | `CFD4499AB85FCB8B748059383C0314B8FE78078C2968A0E9989F14379E3EE518` |
| uuid_windows-0c0d3cf2e81a4349.exe | `C43C6AA0F57C1FA8EADE31BB788FD406B6A7E3B790371498B4560EEE4BC711DD` |
| uuid_windows-0c0d3cf2e81a4349.d | `D3CC0849855ADB847C7B78F08D822DBEFFD6DDC46B36BAF9D60D1F97E5A459BE` |
| wang.exe | `9CB382819A250BA3F13A9E8541DF7945C93AD3F37749B86F5B6B7062DB17F8D5` |
| Cold archive, ABI 2 | `416F4E17FFA065BB1FB8B8B02D382F6E4AE2A6D9DB9846E5CE37312B1284BA23` |
| Self-linked AMD64 PE | `72636549BC09AE48041EA59DA25640FE0954D03C22EDFADA02AA89B51C0AABF7` |

The six source inputs produced `wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`. The CLI contained this marker and the complete selected types COFF. The test checked the PE's loader and clock imports and the RNG entry name before execution. The cold run used only the copied archive in its new directory after removal of the disposable source.

## Observed samples

Each path returned 0 and produced 128 LF-terminated ASCII records (4,736 bytes), alternating 64 v4 and 64 v7. No application stderr after the cold-only installation notice. Each 36-character identifier passed the lowercase hex and hyphen checks, version nibble 4 or 7 and variant bits `10`. All 128 records were distinct within each path. Each path had 64 distinct ten-byte v7 tails after removing the timestamp.

| Path | Accepted Unix ms window for v7 | Observed stdout SHA-256 |
|---|---|---|
| Source VM | [1797289266922, 1797289267067] | `96C3E60BCE657E417634444EA6607E187C31E414C41CF8468B1619F7425DE797` |
| Cold VM | [1797289267061, 1797289267209] | `7DE29E6F85D508A6E4249F9D5CF0F13E19235E23839B94083FFC37F567F94048` |
| Default PE | [1797289267085, 1797289267248] | `9B958744899415AC3BE670CA48A45A4EB9E78298B2CF0750D406938210B852CF` |

The oracle reads the first six v7 bytes as a big-endian timestamp and checks it modulo 48 bits. Each window uses the earlier/later wall-clock endpoints padded on both sides by elapsed milliseconds plus 32 ms. These are acceptance windows, not measured timestamp extrema. The hashes identify these samples only, not golden outputs. No cross-run equality, strict ordering, global uniqueness, cryptographic or generator-quality guarantee. No injected loader/provider/release failure, hosted native harness, other targets, concurrency or performance testing.

Refresh the matching runtime and CLI before rebuilding affected executables. Previously stored identifiers are unchanged.
