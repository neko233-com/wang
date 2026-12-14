## Why

A byte tag selector can be expressed as if/else inside a checked read-only byte window. The equivalent exact scalar match is already valid in both string-free VM and native execution, but the common reader proof currently rejects the expression shape.

## Change

Use the existing exact scalar MatchPlan to admit Boolean and integer matches with a final unguarded wildcard in proved readers. Check every subject, pattern, guard and result, not only branches that will run. Keep the existing window's owner, permitted reads and descriptor.

No new lifetime, ABI, runtime operation, exposed view or type.
