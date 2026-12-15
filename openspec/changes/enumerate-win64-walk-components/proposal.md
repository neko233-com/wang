## Why

A source or asset inventory must contain every relative path once and in the documented order. The VM visits sorted siblings and recursively emits each subtree. Windows x64 currently shares mutable child buffers across recursion, sorts joined names, ignores nested failures and stops below depth 24 without reporting an error. A directory with several children can leak the previous path suffix into a later name. A source count can miss deeper modules entirely.

## What changes

Give only the public read-only walk primitive its own iterative traversal, strict Unicode child naming, component order, bounded admission, search-handle cleanup and all-or-error publication. Retain the Wang wrapper, the previously checked caller root and the unchanged removal implementation. Add focused tests, a tree-inventory fixture and a check using the existing source-report script.

## Impact

No change to signatures, permissions, VM, path resolution, removal, atomic saves, filesystem locking or async workers. Existing Windows x64 consumers must rebuild against a matching Types object and CLI. Listings that previously depended on an incorrect flat order, truncated success or code-page substitutions can change.
