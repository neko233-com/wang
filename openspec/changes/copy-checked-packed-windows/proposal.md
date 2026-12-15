## Why

A particle frame often reads the active window in one packed column and replaces a bounded window in the next column. The checked view types currently expose only scalar lane operations. Passing their hidden storage to `binary.copy` is not an acceptable workaround.

## What Changes

- Introduce one explicit `PackedWrite<float32>.CopyFrom(reader, dstStart, srcStart, count)` operation from a distinct active `PackedRead<float32>` in the same function activation.
- Check the full relative and absolute ranges on both owners before any store. A benign miss returns false and an admissible empty copy does not read or write a lane.
- Copy existing binary32 words directly while both lexical windows stay active. No reinterpretation, shareable value, raw backing, new ABI, reallocation or async permission is introduced.

## Capabilities

- Modified: `foundation`, checked transfer between local packed binary32 columns.
- Unchanged: ordinary List, type layout, external ABI, raw memview, retention and runtime assets.
