## Why

Wang image and asset tools need a reusable zlib decoder instead of requiring a host codec or hand-decoding stored-only blocks. Add the decoder independently; this change does not expand the PNG reader.

## What Changes

Implement bounded single-stream zlib/DEFLATE decoding in Wang. Support stored, fixed and dynamic blocks without dictionaries, gzip, raw DEFLATE, or concatenated streams.
