## Why

The VM already trims Unicode whitespace. Native previously trimmed only four ASCII bytes, leaving non-breaking and ideographic spaces behind.

## What Changes

- Align native Trim to the Unicode 17.0 White_Space contract.
- Cover all 25 whitespace scalars and preserve non-whitespace and arbitrary valid interior UTF-8.

## Capabilities

### Modified Capabilities

- `language-core`: Backend-independent string trimming.

## Impact

Native runtime and string semantics documentation only. Other case, number-parsing, and normalization rules are unchanged.
