## Why

The same Windows C runtime compiled in two checkout paths produced different tracked prebuilt objects and stored an absolute development path in CodeView. That metadata is not linked into the self-linked executable.

## What Changes

Canonicalize CodeView and MSVC checksum payloads in the tracked freestanding object during the existing chkstk merge. Preserve the runtime section and symbol numbering.
