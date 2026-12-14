## Why

Ordinary game and file formats use four-byte floating fields. The existing optional package exposes only binary64, even though Wang already supports checked scalar binary32 bits and four-byte integer fields.

## Change

Expose explicit little- and big-endian numeric binary32 reads and writes in the existing package. Compose the existing Wang integer windows and checked scalar bit casts. Do not add native primitives or change the raw integer API, binary64 behavior, or Math policy.
