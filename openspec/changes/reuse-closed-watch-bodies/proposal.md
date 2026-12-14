## Why

A value-changing leaf edit currently repeats type checking for every unchanged function even when 50 modules hit the syntax cache. A generic module interface cache does not fit the checker's current whole-project name resolution.

## What Changes

Introduce an opt-in in-process type/resolution replay for proven closed signed 64-bit scalar bodies, with fresh declarations, authorization and whole-project proof passes. This does not reuse VM IR, published bytecode, or object artifacts.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: narrowly scoped fresh-check replay after one body-only leaf edit.

## Impact

Source-watch checker, scoped telemetry and Windows verification only.
