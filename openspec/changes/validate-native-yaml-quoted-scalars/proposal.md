## Why

The native Yaml.Parse branch for a flat mapping assumed that a leading double quote also implied a closing quote. Removing the last byte without examining it can cut a well-formed UTF-8 scalar. Keeping a backslash escape literally also changes the text returned to a config consumer.

## What changes

- Require a real unescaped closing quote and a complete single-line double-quoted scalar. Decode valid escapes, preserving embedded zero bytes from escapes. Reject malformed lines without publishing a partial object.
- Keep the existing UTF-8, JSON and YAML interfaces. Add a Wang consumer, a host-independent text oracle and focused invalid-input checks on a new matching runtime.

## Impact

Previously truncated or silently misread values now fail or decode correctly. Quoted values that need multiline folding remain unsupported in this native subset. No claim of a complete YAML parser, general plain-scalar or number parity, ordered JSON changes or a new optional backend. Existing native executables require rebuilding to use the new Types object.
