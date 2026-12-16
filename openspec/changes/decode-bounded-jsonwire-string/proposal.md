## Why

A JSONWire span preserves exact key and value spellings, but consumers still need the decoded bytes without inserting the key into a DOM or deciding duplicate-key semantics.

## What Changes

Add opt-in bounded decoding of one quoted JSON string in the existing Wang module. Existing scanner, signed integer parser and JSON DOM behavior stay unchanged.
