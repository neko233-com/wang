## Why

An exact synchronous constructor can hide a raw byte view in a readonly class field declared as `any`. A class signature alone cannot distinguish it from an independent byte copy.

## What Changes

Reject the proven raw carrier at the exact class-producing call inside async code. Preserve synchronous use and the same class holding copied bytes. Limit the proof to checked same-module single-return constructors of a concrete class with one readonly `any` field.

## Scope

No class-wide taint, mutable or nested aggregate tracking, dynamic dispatch, FFI, or continuation migration guarantee.
