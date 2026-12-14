# W44: ordinary direct and extension observers on Windows x64

Foshan, 2026-12-15 (UTC+08), default MSVC x64. **Nine named cases passed.**
The [paired W45 gate](../query-ordered-soa-rows/verification.md) used this same CLI.

## Exact inputs

- Public base `178adfe200871c741390718b4591bb0bc7abc9c7`. IR `352e5f02` and AOT `f67baf8a` were applied as `35b6f9b4` and `76602bf8`; both range-diff entries were equal. In the two shared files, both sets of changed lines were compared separately: W42's stderr lowering and tests remained intact. Those tests were not rerun.
- W45 `b5def61b` landed as `3e7a578a6a779e2b86afd3d96e78886947c4e173`. This first compile failed before any cases ran: E0308 at `f2_direct_strong_temporaries.rs:15,58`, because the new helper declared a bare checked project instead of the Arc required by both the builder and VM. Only its return type and the negative metadata copy changed. The second command reused the isolated build cache.
- Tested HEAD `dc1231ae5e18ba73031c908588f0a1bffd77fa2c`, tree `1c3fe5c3defc71e08042e131e8fd59ea8d7adabe`. The [four previously verified runtime objects](../lower-win64-text-stderr/verification.md) were reused byte-for-byte, without regenerating C or COFF. Only the missing ignored types, sync and log objects were copied. The CLI contained all four objects and the types marker `wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`.

## Selection and evidence

Default features, no Wang environment overrides, fresh target on the first invocation. Both Cargo commands used these exact filters; no unfiltered suite ran.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$names = @(
    'direct_and_extension_slots_are_relative_to_their_own_call'
    'returning_storing_forwarding_or_erasing_cannot_authorize_cleanup'
    'a_method_with_the_same_name_is_not_an_extension'
    'extension_resolution_cannot_override_an_incompatible_signature'
    'an_ordinary_observer_does_not_relax_the_propagation_contract'
    'shared_plan_marks_only_the_temporary_arguments_in_order'
    'unproved_inline_references_are_rejected_at_the_owning_expression'
    'native_case_tests::direct_strong_observers_use_the_same_owners_on_success_and_checked_exit'
    'direct_strong_observers::direct_strong_observers_balance_on_vm_cold_and_native'
)
cargo test --locked --offline -j 2 -p wang-core -p wang-aot -p wang-cli --lib --test f2_direct_strong_temporaries --test f2_result_strong_temporaries --test scalar_text_reads -- --exact --test-threads=1 --nocapture @names
openspec validate check-direct-strong-temporaries --strict
```

| Suite | Observations |
|---|---|
| Core direct (5/5) | Direct and extension slot order, borrowed companions, mixed new/clone, nested calls, scalar and Result returns, weak counts and original values. Returning an alias, storing, forwarding, erasing, a method lookup or an unproved constructor grants **no new cleanup**. Ineligible signature variants were inspected, never executed. |
| Core Result (2/2) | The existing propagation plan still owns positions 1 and 2. Unproved inline references still give `E_RESULT_TEMP_BORROW` on the argument. |
| AOT IR (1/1) | Both call forms consume the actual SSA values once. Normal retirement runs in reverse; the later-operand recovery edge sees only the lexical owner and first clone, the post-call recovery edge only the lexical owner. Structural inspection, not an injected runtime fault. |
| CLI (1/1) | The [harness](../../../crates/wang-cli/tests/support/direct_strong_observers.rs) adds a controlled loop to the [shared fixture](../../../tests/f2-direct-strong-temporaries.test.wang). Source VM, a copied archive in a new directory after removing the loose entry, and the default `build main.wang --no-plugins -o native` AMD64 PE all produced `32\ndirect temporary observers passed\n`. The 64-round PE changed just the first line. No unexpected application stderr. |

The PE emitted these counters under `WANG_AOT_MEMSTATS=1`:

| Rounds | alloc_n | free_n | alloc_bytes | free_bytes | cur_bytes | peak_bytes |
|---:|---:|---:|---:|---:|---:|---:|
| 32 | 146 | 138 | 5,200 | 7,952 | 208 | 464 |
| 64 | 274 | 266 | 9,296 | 15,120 | 208 | 464 |

Four new owners per extra round predict 128 additional allocations; releases also increased by 128. The count difference stayed **8**, not zero. This is an event-count comparison within one PE, not a byte ledger, a cross-mode layout comparison or proof of process-wide reclamation, RSS, or long-run stability.

## Receipts (SHA-256)

| Artifact | SHA-256 |
|---|---|
| CLI (32,240,640 bytes) | `DF55D3E3EB575967F3E2E3C683432611A6CCDD42F87F6E495CE935B73607463E` |
| CLI wang.d | `5B15D7D7D62859C7D37EA95AC301C9882C38FDF5236941048E1992757AC457B4` |
| scalar_text_reads-f743b3c457e27367.d (CLI path verified) | `7EDE5CBC036D6E1069C9A19483F6B139E259F3B90AB7166C06F61F7D7C6CAF0B` |
| Shared Wang fixture before loop injection | `7A18F94DCC8EDFF40D1AAED55053DFA88DA55D6B5B349FBC7B909F8770794228` |
| Cold app.wanglib | `75DE0E1C7A22B91BC4EDFD75B5DDC05CF79783B265B8731AC7ACF64620FA1C5C` |
| Self-linked PE | `285107025EC35D90C51F946C9F001DA749074402B9BFE6119FBF290B3759B5E2` |
| Initial compile stderr | `9259C0F7F312C62EEACAAF07E4A5293D352184CBB93E24F787D50A1B743855B3` |
| Passing Cargo stdout | `DA5A7E67BDA84B5D6AFC1DBDD0EB7D8ABB0D24A979FF5590C70808ED191FAC2D` |
| Passing Cargo stderr, including compiler and CLI diagnostics | `7913F3AEC1B26DF86EE41B00F6ED40A2CE3E869872BEA4804273DF971D7BA8BD` |

Each Cargo process was enrolled in a private Job before execution, with a 780 s deadline. PID 75096 exited 101 in 104.238 s, PID 35212 exited 0 in 21.993 s. The latter Job retained one unidentified member after the root and streams finished. Stopped only that Job's remaining member and confirmed both Jobs empty. The six CLI/PE images had individual 20 s budgets, status 0 and no supervision issue. W44 strict validation passed in a separate 25 s Job (PID 92272, 0.478 s, exit 0, active 0).

Not run: the separate `checked_ordinary_task_invocation_keeps_source_order_and_one_arc_claim` control. No new proof for ownership escape, unverified returns, scoped tasks or general panic unwinding. No claim for other platforms or full regression coverage.
