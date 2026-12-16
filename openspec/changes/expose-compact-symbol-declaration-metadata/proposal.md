## Why
Agents cannot distinguish public declarations from private helpers or join a declaration to its source module without parsing names or reopening sources.

## What Changes
Add checked visibility and a module-table reference to each declaration in explicit compact symbols --json. Keep ordinary pretty output and stable symbols unchanged.

## Impact
F5 CLI query projection only. No changes to checking, execution, symbol identity, or editor protocols.
