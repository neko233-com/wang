## Context

The VM already enforces resolved builtin namespaces as well as package imports and typed intrinsics. The archive's wire list describes package and intrinsic requirements plus any extra declarations, not an inventory of all resolved builtins.

## Goals / Non-Goals

Match VM admission for source compilation and cold archive checks before initialization. Do not alter the wire format, add trusted metadata, infer capabilities from file stems or enable new host integrations.

## Decisions

Run the same module check for qualified builtins and for known free builtins after user-function lookup. Only a field chain is a dotted call: a user function named like a namespace still resolves as a bare user function. Use the callee span for a bare denial. Reuse checked resolutions for VM and archive admission: the first component of a dotted builtin is its module, while a bare name is its own module. Preserve header requirements first, then check resolved references against one effective allow set. Skip the work for the unrestricted default.

## Risks / Trade-offs

Previously accepted, under-declared restricted projects may need to add an intended capability to their allow list and rebuild. Existing valid archives, user-function shadowing, explicit host overrides and unknown-function diagnostics keep their semantics.
