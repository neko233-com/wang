# Windows cold extension readiness verification

Measured source: `bd04f039a773d6b014f379d04e13680b85807225`, tree `c1b9e2bc39653d7c7f56cffbce3f3e2f6d7e2df5`, Windows x64. These tests call the source checker only; no Wang initializer, VM, AOT, CLI, or native executable fixture was run.

## Focused checker gate

```text
cargo test --locked --offline -j2 -p wang-core --test global_extension_initializer_arguments --test global_interface_parameters -- --test-threads=1
```

- **4 of 4 extension tests passed.** The checked Extension and Fn spellings agree on additional formal arguments. Extension receiver zero selects the correct implementation; two call sites retain different argument contexts. Actual receiver and explicit argument reads come before the selected method. Moving the required declaration earlier admits the checked source. Forwarded, mutable, annotated and skipped controls retain their prior acceptance.
- **5 of 5 direct-call regression tests passed.** Formal position, implementation identity, shadowing, operand precedence and imported lookalikes remain distinct. Neither target had ignored or filtered cases.

Cargo PID **43016**, start ticks **639329191589618370**, was enrolled BeforeExecution and exited **0** with EOF on both streams and natural Active=0. No job member had to be stopped. Both preflight and launch measured zero other Cargo roots. No native assets were copied or generated. The gate records the checked inputs, exact argv, both Cargo `Running` images, actual dependency files and raw output.

| Frozen evidence | SHA-256 |
|---|---|
| `cold-extension-gate-bd04f039/gate.ps1` | `8F4B74EEC70EAD28F0B482AF3EA09F7FE9D9E9E041BEEE07F5E03AA2E4343619` |
| `cold-extension-bd04f039/sha256.txt` | `F7E0EF22BED8C0827871F2ABC64EFC95A43CC8949FBA119D6BA22C9A6917A32B` |
| `global_extension_initializer_arguments-9787988119edbb96.exe` | `D67DD5489AC0FC6A09B078B9C9210038A8D8B13E133ED8B5E5C35FABFE017608` |
| `global_extension_initializer_arguments-9787988119edbb96.d` | `44CC7C1B3C5375E6EEFC4F258CC765D396C460E8E61405D776500A6B792642C3` |
| `global_interface_parameters-9be43abff8f96904.exe` | `903662B151B3752256FE0D4C0BEEB82AF31BC2CD08D96AE7E887F16709896827` |
| `global_interface_parameters-9be43abff8f96904.d` | `2310F9C9AF0BCAB9513D180732A61862CC06EE73630468FC44B7D6B776A1C3BB` |

## Specification checks

Both scoped invocations passed strict validation: `prove-cold-extension-interface-arguments` (PID **39864**) and `language-core --type spec` (PID **75120**). Each was enrolled BeforeExecution, exited **0**, reached EOF on both streams and ended at natural Active=0. `cold-extension-strict-bd04f039/sha256.txt` is SHA-256 `B796AEE67015B6DD1E281B290487A4D358C5B42DEF3E2EB0497CCD03A16C986D`.

The proof covers an ordinary unannotated synchronous source extension with exact checked interface formals and a proved immutable global argument. It does not certify opaque, forwarded, dynamic or hot calls, change execution or ABI, or close general nullability.
