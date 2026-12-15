## Why

Two-stage local operations such as checking stock and applying a reservation can each return an ordinary recoverable error. The VM already follows both checked Result edges. With live replaceable strong locals, the Win64 admission proof currently accepts just one propagation site, so an otherwise ordinary second stage cannot use the same native path.

## What changes

Admit precisely two immutable Result.Try sites on a reachable straight-line lexical chain in the existing private synchronous strong-local proof. Reuse typed operand, scalar Result and ownership cleanup rules. Keep the existing one-site/range gates, public types, runtime, ABI, and unproved paths unchanged.

## Impact

Affects only default no-plugin Win64 admission of existing checked statements. No language syntax, host boundary, storage or task change.
