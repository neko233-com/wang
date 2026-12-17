## Why

Win64 opt-in native incrementality currently keeps one complete checked-root
object. Alternating between independent game and tooling roots evicts both
even when only one root's exact declared dependency closure changed.

## Change

Keep a bounded number of independently checked root objects in the same
ordinary local cache trust boundary. Same-root replacement prefers its own
way; a cache miss still compiles and links immediately. Existing Win64 lane
admission, defaults and explicit opt-in remain unchanged.

## Non-goals

No standalone cache import, shared cache, workspace build command, partial
checking or intra-object/module code generation. No large project fixture,
other-platform claim or output rollback guarantee.
