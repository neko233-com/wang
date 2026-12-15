## Authority and admission

Consume the existing verified `ScalarRegisterGraph`; never read a generated graph from an archive. The verifier owns operand widths, initialization, legal forward jumps, closed regions and the hidden induction slots. Native preflight admits one adjacent signed `RangeStart` / `RangeCheck` pair and its matching `LoopNext` immediately before the exit. Ordinary signed int64 / bool storage only; signed int64 result. Calls, another range, while, division/remainder, return inside the region and native test mode take the prior path before emitting any instruction. The previous no-loop scalar and direct-call admission is unchanged.

## Native control edges

Capture both bounds before defining the hidden cursor and limit. Use Cranelift Variables for reaching SSA values, including loop-header arguments. Compare `cursor < limit` as signed int64; the false edge goes directly to the checked exit. The true edge calls the existing native cancellation routine and takes the existing typed default-return edge if it reports stop. A normal synchronous helper can run under an ordinary worker's TLS, so the poll is not optimized away merely because the function is not a task entry. Statement markers add no native poll; the latch advances by one and jumps to the single header. Continue targets the latch and break the exit, with no reconstructed source-variable or lexical cleanup plan.

VM/checker and existing structured native statements are unchanged. While is not a second spelling of this checkpoint: VM polls before evaluating the condition, whereas structured native while polls only after its true condition. That mode remains structured here.

## Evidence to collect

Use the exact real compiler function-body route and compare its graph instruction count with the checked input; inspect actual CLIF CFG, SSA and poll import. Use only benign values for finite signed, empty, descending and maximum-exclusive cases. Coverage of cancellation placement comes from the generated control flow; do not claim dynamic cancellation or dead-code execution. Share one default CLI build if another lane is ready.
