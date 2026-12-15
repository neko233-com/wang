## Why

The VM knew the selected extern declaration but gave the embedding host only its name and arguments. A callback could report success without returning the declared scalar. A name-only signature cache would be wrong for separate modules or a replaced program.

## What Changes

- Supply the checked return type at the actual non-DLL extern call and keep existing Rust hosts on the default forwarding path.
- Check embedded C callback status, kind and scalar representability before resuming Wang. Retain the public ABI, registration and error channels.
- Document that bad replies stop subsequent execution but do not undo the callback or earlier Wang effects.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `embed-value-handles`: preserve the prior result token and caller slot on an incompatible scalar callback return.

## Impact

The VM host trait gains a default method; existing implementations need not change. C callers returning the wrong kind or width must correct their reply. No new C export, layout, permission, external DLL, container representation or cross-thread behavior.
