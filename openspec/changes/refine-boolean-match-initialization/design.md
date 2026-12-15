## Context

The checker validates complete matches before cold-initialization analysis. Ordinary synchronous helpers share one summary across all argument values, so treating unknown values as false would mask real reads.

## Decisions

Scan the subject once. For a checked bool, start with the known value or both values. A bool literal tests one value; a wildcard tests the remainder. Scan the guard of each possible arm before using the existing short-circuit proof. A false guard keeps candidates and skips the result; an unknown guard keeps both possible paths. Only an absent or proved-true guard consumes the matching candidates. Stop once none remain. Unknown patterns cannot consume values. Other subject types retain the old conservative walk.

## Risks and rollback

No argument specialization, effect inference, new coverage rule or persistent state. Reachability affects read collection only. Reverting the initialization walk restores the conservative diagnostic without changing any object, ABI, archive or editor protocol.
