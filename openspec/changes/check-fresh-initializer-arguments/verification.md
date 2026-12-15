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

## Pending healthy consumers

The healthy fixture `tests/fixtures/fresh-cold-initializer-arguments.wang`
is 726 bytes (SHA-256
`7F97B02E1041B1F0BAD803CE81DEAE4BB41CB6E7BCCAED062ED85DC5C09D98EB`).
Its expected stdout is `12\n23\n`, 6 bytes (SHA-256
`3F86D27058AA0C0149A1205FF35C5F8E6DCFFCBA43634AABE027543F205B378E`).
The source VM, isolated source-absent ABI 2 and directly executed
plugin-free Win64 PE must each produce these bytes: `Eager` runs
before the required view exists; `Deferred` runs only after its
initializer completes. These consumer checks and strict validation
are pending. The checker result does not close the broad errors,
nullability or types contracts.
