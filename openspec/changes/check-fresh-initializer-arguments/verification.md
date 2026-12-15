# Windows verification: fresh interface arguments in cold initializers

Measured source `235de36ae0548ea18610b52750ba2eecd58ea5d5` (tree
`86b522cd97595c75105e961fe72f4fa280e03d37`), on public
`54fb19788c761e59613b2051f1c7ba0e040d0e88`. The new checker fact
applies to one resolved direct synchronous argument. No runtime, ABI,
archive reader, or executable IR changed.

## Measured checker-only gate

One `cargo test --locked --offline -j2 -p wang-core --test
fresh_initializer_arguments -- --test-threads=1` run on Windows x64
passed **5 of 5** on the first attempt, with none filtered out:

- `fresh_argument_does_not_hide_prior_operand_reads`
- `fresh_argument_premature_receiver_has_the_actual_reader_and_declaration`
- `fresh_argument_recovers_only_the_resolved_class_after_interface_coercion`
- `fresh_argument_skips_unreachable_calls_and_respects_shadowed_formals`
- `fresh_arguments_keep_same_helper_and_parameter_context_separate`

The healthy checked source has no preexisting class or interface
global to supply a receiver fact. Its initial string ends the separate
constructive prefix proof. The test checks the constructor resolution
and interface-typed operand explicitly. At the premature read the
checker reports `E_GLOBAL_INIT_ORDER` at the initiating helper call,
with the actual `Deferred.sample` reader and later declaration; the
earlier direct operand read wins when both are present. These cases
called the checker only. No Wang program was executed.

The single bounded job (PID 2304) was enrolled before execution,
exited 0 in 21.595 seconds, reached EOF on both streams, and naturally
drained to Active=0 without forced cleanup. The issued test executable
and its compiler dependency file were matched to the reported Cargo
test invocation and checked against the actual test and included
fixture sources. No CLI build or runtime invocation was started.

| Evidence | SHA-256 |
| --- | --- |
| Job record | `EFF8FDF1551BBC886E2CA2EF309666EE691E3C7105921635E27A5EA8582E4609` |
| Receipt | `F20F58F727413664286F4C10B9EB6109D9FDA12317FCC55D99AAF35A929DA477` |
| Artifact manifest | `1960C509A3BF85AF4C04E53D39D50908322943DFC39516A5D40D41A899D9F189` |
| Actual test executable | `A45D575A97C0EF9D2183A5A3453D23A33294839B15F524CB27E167F85BFBC26D` |
| Actual test depfile | `ED0E2EA833364BE67D04687A43D348BB990AC1962A024B32DD8E10C457B13202` |
| Stdout | `4CA1FEE941E7852B05A676275A9C98119EFBAE605C3639D3A6D77FAD82582215` |
| Stderr | `FEF5C42C8458023F4C1A9E63CCECFF3D7BC362245B372B977CC6B79933A6D3D6` |

## Measured Windows consumers

The ordinary shared CLI build used aggregate source
`caa630a612b2f1f39346c2347ef5202bf5afcff9` (tree
`e19d9b1ecd5aeaaa3dfaaeb475ef90baace189ce`). The checker changes and
healthy fixture were byte-identical to the checker-only gate. The
first aggregate build (PID 126548) exited 101 with both streams
at EOF and Active=0; its unrelated checked root-eligibility match
did not yet handle `CallTarget::Fma32`. That Job produced no CLI.
The one repaired build classified Fma32 as opaque for that check;
the stock CLI build (PID 61904) exited 0 in 23.503 seconds, both
streams at EOF and Active=0 without forced cleanup. Its Core, AOT,
and CLI compiler-unit proofs and fresh aggregate dependency
record were verified against the actual build, along with the four
stock Windows runtime objects.

The exact 726-byte fixture ran from loose source, a separately
installed ABI 2 archive, and a directly executed AMD64 PE32+
image. All three emitted exactly the six LF bytes `12\n23\n`.
The archive embedded one byte-identical `src/main.wang` and
recorded empty required and linked capabilities and the default
module policy. The original loose source and manifest were both
removed from their normal paths before cold execution. The cold
Job started from an archive-only directory with a fresh private
home; its only stderr was the standard 95-byte archive install
notice. The native program was self-linked with `--no-plugins`
from an independent exact fixture copy, and the new executable
was run on its own with empty stderr. The healthy fixture confirms
that Eager runs before the required view exists and Deferred
runs only after its initialization.

The five healthy Jobs (PIDs 88884, 113772, 83580, 25024, 6552)
and one strict validation of this change (PID 124496) all exited
0 with both EOFs and natural Active=0. Archive, cold, and PE
Jobs briefly reported Active=1 at root exit before naturally
draining. No Job used forced cleanup. No rejecting fixture was
executed. The synchronized canonical language-core validation
is tracked separately and was not rerun by this gate.

| Evidence | SHA-256 |
| --- | --- |
| First aggregate build, failed Job | `6CA6AC9608928AAAD8C955A3F1ACCDD26931199212316BBB97CD9DDD11F9A6BE` |
| Repaired stock CLI Job | `E7F4FB3ACEDA1B57FCF6DF849DE8A83D09516EE4CE26A6EC0A165A6B3DB806EB` |
| Repaired stock CLI executable | `16D072F6FE782C0AE43DA86A72AF0C63887034896079C9A15B1A1986E222D1ED` |
| Repaired aggregate depfile | `9010608A1945BD3615F1477D770A00D43C34DDF3454F98819F4AA982EEA957FF` |
| Repaired CLI receipt | `D8F23BE61D8BA0B061DCC6D8D59424AAD5B3A811B3B58B2BA8E15E43255F9724` |
| Input source | `7F97B02E1041B1F0BAD803CE81DEAE4BB41CB6E7BCCAED062ED85DC5C09D98EB` |
| Input manifest | `8F3E51A80D3DFCBDE5BBC81E6E9AE7AEBB9C38C1FDA1166AD28EE63F5CA31DC0` |
| Cold archive | `9F532D9F8CF6A4AB1572DBAB8CFEC82B0C6E9D933C143D3801EC3D822861D7A0` |
| Source-absent isolation record | `3BC5F6E1462C6E1D6BAB1ABF1E62483F8135347459CA7F8D19DB96DCF8AC740A` |
| Cold install notice | `312E220DF76D885168B39F4CEAEF87FFBD305AC4D6D5A98ABE1EAED5D916A3B0` |
| Win64 PE | `4D682B08BD3C6F6F0170574997DA7930DEF2E536346A223B607F4A1A59E66993` |
| Native pack metadata | `EDA80FA9B242880170D3490AE95DEA218E9BC7C2B15631225521DD73247E11E9` |
| All three healthy stdout streams | `3F86D27058AA0C0149A1205FF35C5F8E6DCFFCBA43634AABE027543F205B378E` |
| Consumer artifacts | `90458939A0EE238F17126712BE3464ECAFBE82D4EDEAA70431FFDEC198505EF8` |
| Consumer receipt | `E85A5937517794159CC2C8DBE9C4FC68F13A081D006C99F1F26929329852CE4E` |
| Dedicated strict Job | `14A175ABACC4A90C0D8DF347081A5A49153ABC06C1DA11E221C4B969BB313A15` |

These results cover only the checked fresh argument distinction and
the named healthy consumer on Windows x64. They do not establish
general receiver escape or dynamic dispatch analysis, new archive
policy, cross-platform behavior, or complete errors, nullability,
or types coverage.
