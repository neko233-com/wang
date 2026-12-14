## Why

An unannotated match joined each arm after prematurely defaulting builtin `Option.None()` to `Option<bool>`. It rejected a result that a typed scalar Option sibling could already determine, without changing outcomes by swapping arms.

## Scope

Only the ordinary shared checker joins direct checked builtin None with one exact scalar Option layout in an otherwise valid match without an outer expected type. No general generic inference, new Optional payload, backend, representation, wire, effects, or guard change.
