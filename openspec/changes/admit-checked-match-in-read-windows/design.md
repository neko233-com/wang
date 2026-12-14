## Closed reader proof

The checker borrows the same exact scalar MatchPlan used by the checked register lowerer and ordered match execution. It requires compatible exact subject, pattern and result types, a final unguarded wildcard and checked Boolean guards. All arms are proved, including constant-false guards and results that happen not to be selected. Pattern operands are only checked scalar constants; a wide unsigned pattern must retain its ordinary checked uint64 constant.

Read checks still permit only Len, Get and indexed reads of the actual window parameter, plus previously admitted scalar computation. A subject, guard or result cannot delegate the view, create a new one, use global state or capture it. Nothing is placed in the runtime beyond the existing VM view and native caller stack descriptor. Evaluation order and error handling already belong to MatchPlan and normal checked execution.
