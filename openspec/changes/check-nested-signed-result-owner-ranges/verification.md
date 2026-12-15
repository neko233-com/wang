# Windows x64 W76 verified scope

See [the W76 local result](../../../docs/windows-w76-validation.md) for the three targeted proof cases, first-run SSA assertion and repaired exact rerun, and healthy source / ABI 2 / Win64 PE parity.

## Original source inspection (before execution)

Source inspected: `3973d4f0fa2efde5980f0988783eba7ae0907fae`, tree `118f91123dbcf99c10604f238b79e41599499bd1`, based on the exact adopted unsigned slice `14bab0981d2a0fb31eb46f4fc2e0af97a06d1433`. The earlier unsigned source, evidence and assertions are unchanged. No Cargo, Wang, OpenSpec, or release action was performed for this change.

## Static review

- `wang-core/src/ir/statement.rs` assigns a separate LoopId on each real checked Range and lowers break/continue to the current lexical ID. `wang-aot/src/local_strong/nested_signed.rs` pairs those two checked IDs with their input ExprIds and binds the one immutable inner Result site. The original `local_strong/result.rs` proof still must pass.
- The actual default no-plugins synchronous Win64 entry calls the proof before structured emission. The unchanged Range emitter has distinct exit/latch destinations and separate cleanup marks. It calls the existing cancellation check on the comparison's true edge, before binding/allocating that iteration's owners. Outer and inner cancellation cleanup see different live sets and jump to the same existing typed default return, not the Result Err block or either latch.
- The original Err block calls the existing propagated return; cleanup loads the current strong SSA variable and releases departing lexical entries in reverse order. Weak references retain their existing separate cleanup behavior. Static review is not a measured cancellation or leak result.

## Planned scoped evidence

- Three focused compiler cases: prove both actual ranges and one exact inner Result site; check only that narrower or third-level shapes receive no plan; compile the healthy fixture to CLIF through the genuine structured function entry and inspect signed headers/latches, cancellation paths, inner jump scopes and Result egress. No unsupported app execution.
- Healthy source: `tests/fixtures/range-result-nested-signed-zones.wang`, 1,950 LF bytes, SHA-256 `FA0F75C81536058D5358A3DE8FF5CA2B9423BF62BB0DCC1FA13B805999F9A2E4`. The finite assertions cover full and sparse scans, inner-empty and outer-empty ranges, the old owner's observed replacement and normal recoverable Err(-23). Expected stdout: 27 LF bytes, `nested signed zones passed\n`, SHA-256 `A890ABA7AF86CECFB869012FC267EF5716983DC0C265DE61D4F56D0FB08DB91D`.
- Later use one exact combined CLI for source, ABI2 pack and fresh source-free load, no-plugins self-link and actual AMD64 PE execution, plus this dedicated scoped strict check only when admitted. Record observed metadata, bytes and process results from those jobs. No application cancellation claim, general nested/unsigned owner support, or other-platform claim.
