## Why

`uri.form` is used by the order-link tool example. Each key and value currently allocates output as wide as its percent-encoded input, then copies the shortened result before UTF-8 validation. Malformed escapes also allocate that temporary before they can return the ordinary parsing error.

## What Changes

- Preflight complete percent escape syntax and size within the existing component before creating one exact-size decoded byte buffer.
- Preserve the existing public surface, UTF-8 error and form ordering rules, and returned immutable string ownership. No URL resolution, networking, capability, runtime, or package-format changes.

## Capabilities

- Modified: `stdlib-uri` (bounded component materialization and unchanged failure order).
