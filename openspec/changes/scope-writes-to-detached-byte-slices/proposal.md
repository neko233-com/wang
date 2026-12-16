## Why

A checked Byte Slice already copies into an independent allocation on the VM and Win64, but an unexposed directly bound copy could not be edited by a scoped writer.

## What Changes

Add only a scoped-write permission for the exact checked local copy. Preserve the source-allocation facts and read, growth, and TCP eligibility from the previous Slice contract; this changes that contract's denial of a write window for the copy.

## Impact

Mandatory ownership proof and its tests. No VM, native runtime, or ABI change.
