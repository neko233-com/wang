## Decisions

Check every explicit worker and its closed synchronous free-function call graph before compiling. Deny unproven foreign, dynamic, detached and callback edges. Track only the existing supported lexical ownership cleanup for Arc locals and the task capture thunk; do not allow arbitrary owned temporary operands.

On native, a dedicated Panic hook records and reports failure in the current opted-in task and returns to a generated cleanup edge. Checked direct call returns test the flag before using synthetic results or consuming subsequent operands. No C nonlocal jump, exception, or generic runtime ABI change. VM stops the same body by propagating its runtime error and marks that exact Panic as already reported. Other runtime failures and unlinked legacy tasks do not opt into this treatment.

Terminal failure has precedence over cancellation. It does not request cancellation of peers; the parent observes failure after it and all linked descendants finish.
