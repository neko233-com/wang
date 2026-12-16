## Why

The Wang RGBA8 PNG decoder currently accepts only stored DEFLATE blocks. Other standard encoders often use fixed or dynamic blocks even for a compatible image.

## What Changes

Add `png_compressed.decode_rgba8` using the bounded Wang zlib decoder. The existing `png` package does not gain any new imports. Preserve the existing stored-only API, its diagnostics, the writer and the lightweight inspector. This is not a claim of wider PNG chunk or format support.
