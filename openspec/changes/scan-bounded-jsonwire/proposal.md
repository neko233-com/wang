## Why

The existing JSON DOM can collapse repeated member names and does not retain exact numeric spellings or source offsets. Ingestion and diagnostic tools sometimes need the original wire notation before choosing their own semantics.

## What Changes

Add opt-in Wang `jsonwire` with bounded token spans over an owned UTF-8 source copy and an exact signed Int64 window parser. No changes to the existing JSON DOM, built-in JSON semantics, or CSV/YAML dependencies.
