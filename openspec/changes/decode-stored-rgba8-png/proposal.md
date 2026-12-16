## Why

Wang's existing PNG implementation writes stored-DEFLATE RGBA8 assets and inspects one-IDAT framing. Consumers cannot yet recover the actual RGBA samples without an external decoder.

## What Changes

Add bounded decoding in Wang for the same non-interlaced RGBA8 profile, accepting adjacent IDATs, reconstructing filters 0–4 and retaining RGB under zero alpha. Leave the writer and the existing lightweight inspector unchanged.
