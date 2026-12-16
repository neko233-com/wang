## Why

The public native C host validates each plugin image, but its current initial and replacement paths do not carry the baked module policy into the VM. The explicit Rust owned-host path is a separate consumer.

## What Changes

- Make the native-plugin archive checker hand the public C host an opaque program-and-policy packet for initial and watched installs.
- Compare and commit the effective baked policy through the existing VM transaction. A later replacement cannot widen it.
- Preserve C symbols/status, existing watcher and initialization behavior, and distinct worker/owned-host semantics. No change to VM bundles, source execution, or native asset selection.

## Impact

- Affected specs: module-gating.
- Affected code: Core archive observer and staging, native C host.
- Focused acceptance uses inert scalar archives and a deterministic real observation/offer instead of a background watcher or standalone native linking.
