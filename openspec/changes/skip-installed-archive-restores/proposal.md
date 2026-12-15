## Why

Recovering a watched CLI archive by restoring the bytes of the still
running program can restart its entry and reset ordinary globals after
an incompatible image was rejected. The observer and VM need separate
notions of observed and successfully installed content.

## What Changes

- Bind the watched offer to the bytes actually decoded.
- Compare the offer at the existing VM safe point against the installed
  image, after the offer has had a chance to replace pending work.
- Keep the CLI rejection and success paths and unchanged C/host modes.

## Capabilities

- Modified: `hot-reload-modules`.
