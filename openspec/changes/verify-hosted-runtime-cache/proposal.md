## Why

A partial hosted runtime object was accepted as a warm-cache hit, leaving
ordinary package builds unable to link until the user manually cleaned it.

## What Changes

A hosted C runtime cache hit requires a matching digest of the compiled
artifact. Each compiler invocation owns a staging directory. Only successful
output is eligible for publication; missing or mismatched digests rebuild.
Default freestanding self-linking remains unchanged.
