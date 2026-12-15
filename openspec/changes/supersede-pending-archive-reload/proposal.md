## Why

A compatible archive can remain queued while the VM completes an old nested call. A later archive can fail validation while that offer is still pending. Leaving the earlier offer in the slot allows an obsolete image to install after the refusal.

## What Changes

- Classify refusal of an observed complete archive separately from an unavailable input or an unproven envelope.
- Withdraw only a different archive offer still in the CLI mailbox. Keep the installed image, hot state, diagnostic and later compatible recovery.
- Expose a queue count under existing opt-in watch statistics, without adding default output or reporting publication as installation.

## Impact

- Affected spec: `hot-reload-modules`.
- Affected code: archive observation, CLI archive offer handling and the pending reload slot.
