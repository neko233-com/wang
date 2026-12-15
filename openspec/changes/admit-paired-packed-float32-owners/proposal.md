## Why

Game updates need two independently owned packed columns in one invocation, for example a read-only velocity column and a writable position column. Two aliases of the old single owner do not provide that storage or authority.

## What Changes

- Admit up to two existing packed float32 constructors and preserve the identity of each direct alias.
- Scope checked read/exclusive write spans by owner. Growth and lexical exit on one do not invalidate the other.
- Retain the narrow synchronous local scope and existing bounds, float bits and capability checks. No generic list or byte handle changes.

## Capabilities

- Modified: `foundation`, paired owners and windows over packed binary32.
- Files: core checker/IR/interpreter packed paths, AOT packed lowering and cleanup, two Wang fixtures and relevant documentation.
