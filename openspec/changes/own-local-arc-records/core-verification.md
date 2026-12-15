# Local owner record: Windows core proof

## Scope and provenance

Base `794a98c08ea292bf9aac1342d8ac55f071d78613`. Production sources through `b4ccad360cf6a20b47e125c0c1897998634b22a0` stayed identical across the two focused test revisions. The first revision `461b194f36c2a93adbe8dc3fa3b5669266851c8e` made the record public by using initial capitals. All six tests stopped at checking with E_VALUE_LAYOUT (exit 101); no VM success inferred. The replacement is confined to seven test/fixture files: private spellings and explicit refusal of both ways to export an owner. No compiler check was relaxed.

Windows x64, default compiler, Wang environment overrides absent, debug info disabled. One pre-enrolled Job per revision; both stdout/stderr EOF and ActiveProcesses=0 on natural exit. No concurrent unbounded fixture or process-name termination. The second run reused only this group's local target. The first executable and dependency file were copied and their hashes checked before reuse.

```
cargo test --locked --offline -j2 --message-format=json-render-diagnostics -p wang-core --test owned_local_records -- --test-threads=1
```

## Measured result

- Commit `e6ca35306ff142d9338aa24150ef52d32c8e8b1d`, tree `b9a646eab4fb46d98ab7e882ef59191cfc368e20`. Six passed, zero failed, ignored or filtered. Exit 0. Job elapsed 6334 ms.
- Layout and nominal type checks separate owner and POD despite equal dimensions. The transfer proof distinguishes construction, retention, copy and reassignment. Scope tests exercise sole-owner self-assignment, both branch outcomes, early return, loop exits and the ordinary VM main.
- A Rust test host observes weak handles only. In the failed replacement case it observes two distinct live allocations with one owner each before the failed tag expression. The VM reports the assertion, skips the later observation, and neither weak handle can upgrade after unwinding.
- Invalid declarations and placement fixtures are checked, not executed. Rejections include hidden escapes, worker reachability, unstable source, both exports, packed rows and a direct member alias.

### SHA-256

| Material | Digest |
| --- | --- |
| Main fixture (LF) | `9F77758D83BA596C5C269CF164D0A074F3493407690487E4C9D4D8EE3DF108CA` |
| Rust test source | `AA238BFF6A316EA66F5E635689EA3CA5AAE8B3E5C069235EEFA33C1C47479FBE` |
| First executable | `5B86E4100C6D13AFAC77825DACBAA1835774BE9B6CE7EBF0D6B22C2DF7C8D23A` |
| First raw stdout | `2309870B28DDFC74E21F82292E7EC45E5ACD6749C6D72B29CA58D774322ADE6B` |
| First raw stderr | `EC836A2B6CF06055385EF0FC506CDF035F2791B0DEE733941166CCA178DF844A` |
| Passing executable | `6C54437DBA18702184E77BEB13B711D7B626CF2BA45461F3292EDAEF1847F4BB` |
| Dependency list (.d, same paths) | `235310726F0BB755D36B555BE5605084A126F1703DDA83A6A7174F15C31F9EEF` |
| Passing raw stdout | `C8C5E860D06312D6C83FB264DB7797F8DFDE7A7A8E55537612725152F457FCD3` |
| Passing raw stderr | `D69900992B1BA56965A52887913E0F08D21CCCB9415020D08A62AA0B9ED34247` |

This receipt covers the focused core group, not global acceptance. Native SSA provenance, CLI, cold reload and self-linked execution require their own evidence. Ordinary process-fatal traps are not recoverable exits. These results do not establish an external ABI, general reference aggregates, general destructors or physically aligned row storage.
