## Why

The build treated malformed locks like missing locks and accepted unknown
versions. Source watch did not consider lock addition, replacement or removal.

## What Changes

Distinguish absent, valid, and unusable locks, reject existing invalid
versions, and track optional lock and manifest paths on source watch.
