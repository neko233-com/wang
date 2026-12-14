## Why

Task status could change after a successful join, cancelling a handle affected siblings sharing its token on some backends, and Cancel returned different booleans between VM and native.

## What Changes

Store one immutable terminal cancellation result, separate per-handle cancellation from a shared token, and make repeated join and status queries observe the same result.
