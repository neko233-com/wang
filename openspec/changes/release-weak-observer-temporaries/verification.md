# Focused verification plan

These are planned checks, not results. Use a reviewed Windows x64 checkout and bounded owned Jobs. Require both output streams drained and no surviving members.

1. Run `cargo test --locked --offline -j2 -p wang-core --test f2_weak_return_temporaries -- --nocapture --test-threads=1`. Expect three checked IR cases: fresh operand positions, legal but unproved call shapes, and exact receiver and return metadata for both arms. Metadata variations must never be executed.
2. Use one default CLI from the reviewed source. Copy `tests/f2-weak-return-temporaries.test.wang` only as `main.wang` in a fresh directory. Run the source, build a library, build a self-linked executable, run the ABI2 library from a separate directory without loose source, then run the Windows x64 executable. Keep the caches independent.
3. Expect each execution to exit zero and print `direct Weak cleanup passed` followed by one LF (27 bytes); allow only the usual archive banner on cold stderr. Internal assertions cover zero counts and None for both sole temporary owners, the earlier clone's lifetime, both branch results, restoration of named owners, live upgrades to ±4000000000 and expiry after scope exit.
4. Run `openspec validate release-weak-observer-temporaries --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive` only.

This group does not cover fault or cancellation routes, dynamic dispatch, byte reclamation or full-platform acceptance.

## Windows x64 result (FOSHAN, 2026-12-15)

**3/3 static checks, 5/5 positive fixture jobs and 2/2 strict checks passed.** The three static tests ran once on `c24f67bebe82bcba74fd39ece3e47b08ef18855e`. The command in step 1 used the three exact names below, with zero tests filtered out:

- `only_the_fresh_strong_operands_of_a_direct_downgrade_are_owned`
- `a_weak_type_or_method_name_alone_does_not_authorize_release`
- `every_return_must_match_the_checked_owner_and_result`

No altered metadata or unproved case was executed. The core build reported three unused-item warnings in reflection. The combined candidate `28e028bfd2408e831dce4b630e5503521ce0c334`, tree `d91ad57751804851c21ee6fda0a7a22ec5ab249c`, retained the original proof, fixtures and specification byte-for-byte. The following checks used its single shared default CLI, not a second build of the standalone change.

| SHA-256 | Artifact |
| --- | --- |
| `77F250BC2B0EC1B036169BB61A729809B8B08E88DB518C7B32F4CC8FCAEA469D` | static test executable |
| `C8088DE3BB6100E8D818EEFAE50C111E127432BDDF0A281352ED35604108EA47` | shared wang.exe |
| `0C8A38EB6AAC940CE9F1830BB48A249E6744F59FA7CB9921EE0FF3DB5523E112` | aggregate debug/wang.d |
| `DC1D4536EF8B61385CAA6D454FF80B61D6BB39D48A237934F17F19D41AB3EB00` | fixture and archived main.wang |
| `E92E57C2B0CF4771FCB40CBB4B6E550690DD05522BCE3D1BD63E41D84A811D28` | ABI2 program.wanglib and isolated copy |
| `CD3092C7FA5B1B270576A788718C9A6B174FE8F872A072BF89915AD8D7F4525F` | actual self-linked AMD64 main.exe |
| `46501B4DCAC279A1529B6E7061E3B46F1CBB40ABF2861264A1487DBC8D00D773` | each of the three execution stdout streams |

The five jobs ran `run main.wang`, `build-lib main.wang -o <archive>`, `build-bin main.wang --no-plugins -o <native>`, `run program.wanglib`, then the generated `main.exe`. Each used a fresh private home and temp directory. Before the cold run the loose input became a non-source evidence file. Only the archive (one module, zero links) was in the cold directory. All three executions produced the exact 27 bytes in step 3. Only the cold run had nonempty stderr: the standard install banner. The fixture verified both sole owners expired, surviving owners could still be upgraded and read, and a returned observer expired after its last owner left scope.

Both planned OpenSpec selectors returned valid with empty stderr. All scoped Jobs were bounded and enrolled before execution, returned zero, drained both streams and reached zero active members without forced cleanup. The static test and cold Jobs briefly counted one member at process exit; the PE Job did so at exit and EOF. All drained naturally. These observations establish the checked synchronous lifetime cases, not physical memory reclamation or a general unwinding guarantee.

Evidence indices (SHA-256): core `D1858C39717E1751B50D4AB5736D676588897258705409B30A75E153FAC89083`; producer `42160AC844EF95BC1D513076F0999D606624C1EDE43080F50E2F9B217617328E`; fixture and strict jobs `4ADA742CD88694D297913554D0A986CA60536F4B172500C89F474AF8B9EC929E`.
