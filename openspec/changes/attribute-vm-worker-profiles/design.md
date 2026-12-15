## Decision

The VM owns the optional profile. An ordinary, detached or resumable job holds an optional reference to that profile at submission. A fresh worker VM attaches this reference before any normal observed call and passes the same profile to child admissions. A resumable job retains its reference across dispatch turns; only its existing instrumented function calls are counted.

The observation hook snapshots the recorder and tag with the entry clock reading. Without a profile it takes no timing sample or profiler lock. The optional reference never owns a VM, task or scheduler. Explicit low-level callers may still use the process-level profiler functions, but the VM does not use them to select an owner.
