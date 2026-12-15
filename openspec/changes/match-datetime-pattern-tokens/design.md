## Context

Pattern and text cursors count Unicode scalars. Token width and input width are independent. The existing formatter already defines fixed English name tables and Monday-based weekday numbering. The ISO entry point does not use this parser.

## Goals / Non-Goals

- Share the exact name lists and preserve offsets, the case convention and date arithmetic.
- Keep weekday labels informational. No weekday/date consistency check, calendar-range redesign, locale database, timezone support, Unicode normalization or new quote-escape syntax.
- Keep existing numeric and AM/PM behavior except the documented `E` label. Not all arbitrary patterns are unambiguous.

## Decisions

- Search at most 12 month or 7 weekday names at the current scalar position, using the existing bounded `starts_at` and advancing only by the matched name's length. Use the same lists for formatting. No prefix fallback from a long token to a short one.
- Require a proper close quote before consuming a quoted literal. Every ordinary literal consumes exactly one matching scalar. Check the final cursor even when the final token is a name or the text ends in NUL.
- Retain ordinary outer whitespace trimming. When the pattern has literal whitespace at either edge, parse the whole untrimmed value so a significant space cannot disappear. With the existing grammar, removing the pattern's quote delimiters for this decision leaves literal whitespace and all field letters intact.
- Keep language `Panic` as the parse failure mechanism. Run refusals in separate processes. The name lookup has fixed bounds but scalar slicing may scan UTF-8 and allocate; no linear-time, allocation-free or locale-aware claim.

## Risks / Trade-offs

Callers relying on default January, arbitrary weekday text, ignored separators or suffixes must repair the input. Checking full consumption can also expose existing incomplete numeric input. Revert the change as a unit and rebuild the embedded library if the targeted native path fails. Do not substitute a VM fallback for unsupported native code.
