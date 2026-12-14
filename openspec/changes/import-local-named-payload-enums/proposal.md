## Why

Game logic in separate source files needs one named state declaration without exposing an external ABI. The existing parenthesized enum is confined to its defining file despite ordinary Wang modules already having qualified names and source visibility.

## What changes

Allow already checked source-visible unit/int32 enums through a direct project-relative quoted source-file import. Preserve local matching semantics and both backend carriers. No private-to-public signature change, package or host interoperability, new wire, or broader payload types.
