## Why

The predictable output sibling could overwrite an unrelated existing file;
multiple publishers also shared one staging name.

## What Changes

Use an exclusively created sibling per publisher, flush a complete image
before atomic replacement, and remove only our staging file on error.
The wire format and host ABI do not change.
