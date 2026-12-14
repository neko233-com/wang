## Why

A fresh explicitly hosted Windows x64 build of ordinary hello fails to resolve Windows synchronization and Winsock symbols. Default PE self-link already succeeds and must not become a fallback.

## What Changes

Supply the Windows synchronization object and SDK Winsock import library only to the existing explicit MSVC hosted link. Cache the object for repeated builds in the same output directory.
