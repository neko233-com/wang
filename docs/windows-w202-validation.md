# W202: Boolean sequence coverage and direct erased array view checks

The verified source and specification is commit `a624a3c4d11b503d451ae666e182e9b5ec5c0420`, tree `eafffcbc593067f8e65b64515635f5ae9a77a5ab`. One warm Windows x64 build on Foshan supplied both original test executables.

- `complementary_bool_sequence_heads_cover_only_the_nonempty_lengths` (PID 15616): unguarded `[]`, `[true, ..]` and `[false, ..]` cover exact Boolean sequences. The VM output asserted inside the test was exactly `0\n1\n2\n`. Missing coverage and guard-only combinations were checker-only refusals, not runtime cases. This does not prove general nested or suffix exhaustiveness. See the [language reference](language-reference.md).
- `direct_erased_array_literal_rejects_only_the_proven_raw_element` (PID 75680): a proven raw view from the narrow direct, same-module `[any]` literal return is rejected at the async call with `E_VIEW_ASYNC`. The raw-view case was checked and refused, never executed. An owned byte copy and inert scalar were allowed; the safe VM control output asserted inside the test was exactly `68\n`. This is not general alias or nested-container tracking. See the [byte view rules](bytes.md).

Each selector ran once in a separate one-process Job. Their post-resume lifetimes overlapped by 49.3382 ms. Both passed and exited naturally with code 0, empty stderr, both streams at EOF, and zero active Job processes after reaping. The tests created no fixture files; the two verified empty working directories were retired. The earlier V1 controller refused before launch (zero test births); its refusal and two empty directories were preserved because the original directory identities were not recorded. There was no replay of either launched test.

Scoped receipt SHA-256: `02AFBF668D70B14E9411B0F13E994F7F23D123192C5A0AEF80D70E46D1107B17` and `4B89E096D9C0BDD16098B07AC65BD2373B651349304C64CA1DAF223B00B2AAB0`.

No full regression, GitHub Actions, or formal platform acceptance ran. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
