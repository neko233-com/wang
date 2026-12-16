## Why

A synchronous Wang helper can hide a raw window in `any` and return it to async code without tripping the existing visible-type check.

## What Changes

Reject a proven erased view at an exact same-module call inside async code. A checked, single-return synchronous helper (including a direct ordinary `any` identity) may supply the proof. Scalar results, independent copies, unrelated erased inputs and the synchronous window contract are unchanged.

## Scope

This is not proof for dynamic dispatch, foreign calls, mutable/aggregate provenance, retained worker or channel payloads, or physical continuation migration.
