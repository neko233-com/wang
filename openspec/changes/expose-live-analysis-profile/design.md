## Decision

The analysis sink holds a weak association to the profiler already selected by its VM. During a snapshot, copy the view and acquire the profiler handle, then release the analysis mutex before reading and sorting completed samples. Recheck the binding before returning the rows so a terminal or replaced run cannot publish older live samples. The weak association does not extend the VM profile lifetime; the terminal rows are moved to an immutable report and copied outside the analysis mutex.

No profiler lookup or observation is added to ordinary function invocation. The existing wire commands use the same snapshot, and their existing profile schema is unchanged. Rows represent successfully recorded, completed invocation samples, not in-flight timing estimates.

## Witness

A real checked program completes one helper, then snapshots through a Rust host callback inside another still-active function. Its stack shows the two active Wang calls but only the already completed helper has a profile row. Completion publishes all three rows, and binding a fresh profiler without starting another run leaves the terminal report unchanged.
