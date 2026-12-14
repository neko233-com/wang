## Why
Game state often gains a phase or mode as it evolves. A newly added enum field has no implicit zero, and numeric literals cannot identify a member safely. Currently even a checked candidate with a valid class initializer cannot preserve old instances while adding that field.

## What Changes
Use the existing annotation grammar to opt into one named member of the exact checked enum for a newly defaulted field. Refuse missing or invalid defaults and preserve all checks on retained values.

## Impact
VM hot class migration only. No new parser form, dynamic initializer, user-defined hook, host ABI, archive representation, record type or marked schema field support.
