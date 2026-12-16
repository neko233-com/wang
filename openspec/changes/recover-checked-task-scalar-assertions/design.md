The checked-leaf proof reads the resolved assertion and its original ordered operands. For equality
or inequality, both checked types must be `bool` or the same concrete integer type, including signedness
and width. Each operand must independently pass the existing closed scalar/helper proof. The launch
site, its checked body, and initialized-owner cleanup still need the existing admission proofs.

Both executors already implement the shared assertion plan and their respective checked failure exits.
Only the proof that admits a site changes. A checked failure stops the worker, cleans initialized owners,
and publishes the existing Failed state without changing scope membership or the cancellation rules.

Mixed types, different widths, floats, erased or owned operands, and unsupported expressions or helpers
gain no checked admission. Legacy assertions, detached or resumable execution and hosted builds do not
gain a new recovery route.
