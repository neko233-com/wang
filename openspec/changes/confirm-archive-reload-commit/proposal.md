## Why

The archive watch tool announces a new install when it only enqueues a checked program. If a well-typed initializer subsequently rejects a candidate, developers and scripts see a false success before the real rejection.

## Scope

Emit the existing archive-install notice only once the watched VM commits the queued program and is about to re-enter `main`. Keep existing CLI archive observation, hot scalar state and rejection behavior. No change to source watcher policies, native plug-in, or mobile update mechanisms.
