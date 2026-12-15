# Focused verification plan

Use one FOSHAN Windows x64 checkout of the reviewed candidate. These are planned checks, not results.

1. Run `cargo test --locked --offline -j2 -p wang-core --test f2_option_strong_temporaries -- --nocapture --test-threads=1`. Check the three named tests for caller-relative positions, unproved targets and constructor shape. Metadata variations are inspected only; never execute a modified project.
2. Use a single default CLI built for that candidate. Copy only `tests/f2-option-strong-temporaries.test.wang` as `main.wang` into a fresh source directory. Run the source, build a library, self-link the Windows x64 executable, run the isolated ABI2 archive without any loose Wang source, then run the executable. Use independent clean caches and pre-enrolled bounded Jobs with both output streams drained and no surviving members.
3. The three executions must exit zero and print exactly `scalar Option cleanup passed` followed by one LF (29 bytes). Allow only the normal cold-archive banner on stderr. The fixture observes an earlier clone while a later argument is evaluated, restores weak counts after Some and None, distinguishes zero, preserves -4000000000, and observes the Rc owner expire outside its scope. It does not measure allocation bytes, all cleanup paths or asynchronous behavior.
4. Run `openspec validate release-scalar-option-temporaries --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive`.

## Windows x64 result (FOSHAN, 2026-12-15)

- **3/3 static checks, 5/5 fixture jobs and 2/2 scoped strict checks passed.** Source `66cf588eebb42bd89618871dda35447ac4a7955e` was tested in `3008db7e25acab94f192fcfd983ea64743c317ae`, tree `6676b375ba270cb15ec6345311530368e96cc1d2`. The proof, both fixtures and ownership spec match the source commit byte-for-byte.
- Only `f2_option_strong_temporaries` ran, with exact names `scalar_option_temporaries_use_the_callers_own_positions`, `an_optional_return_does_not_prove_a_borrow_by_itself`, and `both_the_return_layout_and_constructor_arity_are_required`. No cases were filtered out. The latter controls inspect eligibility, not runtime behavior. Test executable SHA-256: `EFCB470FC2B7F75342416139FC360367EB0092DB4650861F1178A98DE1875C89`.
- One shared default `cargo build --locked --offline -j2 -p wang-cli --bin wang`, debug symbols off. Core, AOT and CLI emitted non-fresh Cargo artifacts. The CLI contained the existing four runtime objects. No C rebuild. Core emitted three warnings and AOT nine; the gate was not a warning-free build.

| SHA-256 | Artifact |
| --- | --- |
| `53F29A37181ED9C9230629B0EE6D13D5435330BA4CB5F2A44081963FCF5AF69D` | shared wang.exe |
| `27613F1568F22F0CB25BD472891994B7078A1759590F401E67AC8497FA77FAAA` | aggregate debug/wang.d |
| `B57F356123617DEF6C22568B0CB85AD3538348F75E3B2BCE81EA9EBE247D9023` | source and archived main.wang |
| `DD7AAEA2BD68599BED3F2297B4EE4D1F31888FAF0471B4967CB0E4341F00E55B` | ABI2 program.wanglib and identical cold copy |
| `B5E59B2AE802897F2A8374A361C5ACC551856D47EBB23ADBBD4029E6E7E5E83B` | actual self-linked AMD64 main.exe |
| `3305B1A45A83A230CAA2B96F30C60F44088FC61451EECDB90F73A0714DE0B2E0` | each of three execution stdout streams |

The five commands, in order, were `run main.wang`, `build-lib main.wang -o <archive>`, `build-bin main.wang --no-plugins -o <native>`, `run program.wanglib` and the generated `main.exe`. Each had a fresh private home and temp directory. The only source copy became a non-source evidence file before the cold run. The cold directory contained just the archive (one module, zero links). All three executions produced the exact 29 bytes above. Only cold stderr contained the standard install banner; source and PE stderr were empty.

Both planned OpenSpec selectors returned valid with empty stderr. Each Cargo command, fixture job and validation entered its own bounded Job before resuming. All exited 0 with both streams at EOF and zero active members without forced cleanup. The cold job briefly counted one member at process exit, the PE job at exit and EOF; both drained naturally. The proof covers the tested ordinary returns, not general unwinding, heap reclamation, other targets or a full test suite.

Evidence indices (SHA-256): core `FFBC73928C105FACBBC47200CF99DDEC0F52F822CD57744404E31967F36D28DE`; producer `52438666995891726C65227CE7E20B325A16D28E9A73C302E21213B14FC123DF`; fixture and strict jobs `78D51504E0D7224E716FC17BCED104809F646E49DA14ACB73B7C050EDE232BC6`.
