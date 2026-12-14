## Context

`FnState::temps` is a statement-local set of SSA values, not a general reference count. A literal's static data is copied by `wang_str_new`. Interpolation materializes new text, including a forced copy for a lone string reference. Non-destructive string addition calls `wang_str_concat_imm`; the existing assignment/append path is different. These are the two currently marked producer shapes.

## Decisions

- Use only the direct checked string operand and its exact lowered value. After scalar computation, remove that value from the ownership set before emitting the existing `wang_rt_free_str` call. A second claim on the same value fails. Do not scan descendants or drain unrelated entries.
- Restrict comparisons to two strings. Pass the original receiver expression to the checked string-method path. Do not extend the rule to byte views, string-producing methods, parameter reads, returned values, assignment or capture.
- Keep receiver, arguments, comparison inputs and runtime calls in their original order. The selected runtime reads are synchronous and return only a scalar. Existing error paths and short-circuiting are unchanged.

## Limits

The probe measures logical events, not retained arena pages, a physical heap bound or RSS. It is not a solution for indirect escaping values, every temporary inside an interpolation, asynchronous cleanup or general leak detection.
