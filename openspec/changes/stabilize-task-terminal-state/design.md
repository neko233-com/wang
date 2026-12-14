## Decisions

Records hold independent request and token flags. Completion captures the cancellation result, publishes it to waiting joiners, and never consults a later token change for terminal state. Cancel only changes a running task that does not already have a pending cancellation. The freestanding trampoline owns its thread handle; joiners read the same record without having to race to close the handle. VM joining workers poll for their own cooperative cancellation while waiting.

This change does not propagate task failures, reclaim task records or implement structured parent scopes.
