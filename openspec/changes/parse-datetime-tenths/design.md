## Decision

Keep longest-token matching: `SSS` and `SS` are recognized before `S`.
In the remaining branch, the existing ASCII digit counter looks at one
scalar only. Require one match before calling `parse_fixed`, whose empty
slice otherwise maps to zero. Scale 0 through 9 by 100 and advance both
cursors by one. This leaves any following literal or offset for the existing
pattern matcher. A quoted `'S'` does not enter this branch.

## Precision and compatibility

A whole-minute offset is divisible by every decimal fraction width supported
here. For instants and fields representable through the existing fixed-offset
calendar, discarding the last digits and parsing at the same offset therefore
returns the start of that precision interval even before 1970. No new rounding,
negative timestamp, extended year or overflow behavior is needed.

Accepting both old and new meanings based on the number of adjacent digits
would be ambiguous for literal digits and would still misinterpret one digit.
Migrate raw milliseconds to three digits and `SSS`; use the existing `SS`
for hundredths. The separate ISO scanner is not a fallback.

## Ownership

The production hunk is confined to `crates/wang-core/stdlib/datetime.wang`.
The other Wang files are its existing test and the healthy transcript in
[validation](validation.md). The instance-specific change and canonical
`stdlib-datetime` spec share DT5. No checks for unrelated malformed inputs,
new dependencies, ABI changes or compiler changes are required.
