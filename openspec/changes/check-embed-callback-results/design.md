## Context

A registered function is indexed by name. The actual checked Wang function has its own return type and can change on each load. The host's success code alone cannot establish that type.

## Goals / Non-Goals

Require valid replies for void, bool, signed and unsigned integer widths, floats and UTF-8. Do not change dynamic values or extend container, enum, pointer or handle payload support. No arbitrary address checks, concurrent use, callback re-entry or recovery of prior effects.

## Decisions

1. `Host::call_extern_checked` defaults to calling `call_extern`. The interpreter passes the current function's result after the existing committed-effects guard. The DLL route is unchanged.
2. `EmbedHost` borrows arguments through conversion. A nonzero status terminates first. Verify a supported result tag before following a string view. Check the nonempty string rule, use the existing sized UTF-8 copy and share numeric width and float32 normalization with host arguments.
3. Keep runtime failures on the VM's existing error path. It reports a diagnostic without calling the engine's result writer. Failures after entry are not argument validation errors or transactions.

## Risks / Trade-offs

Hosts must fill the required result, keep any string data valid through copying and fix callbacks previously returning a mismatched kind. The C ABI remains version 1. The linked integration fixture does not establish separate DLL loading or managed runtime behavior.
