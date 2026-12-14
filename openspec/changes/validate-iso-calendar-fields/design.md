## Context

The general pattern parser and calendar constructor permit normalization. Reading a date and clock separately through those helpers, then extracting fields, loses the reason a local input was wrong. The prior suffix scan can skip ordinary trailing text.

## Goals / Non-Goals

- Reject impossible local fields before applying a fixed offset, consume all suffix bytes, and keep the accepted precision and output of valid inputs.
- Do not implement the entire ISO standard, alter the general pattern parser, or infer named zones, daylight saving or leap seconds.

## Decisions

- Scan the trimmed input's UTF-8 byte copy. The accepted grammar is ASCII; bounds-checked fixed slices are two or four digits, with no whole-input integer conversion. Check actual month length via the existing Gregorian helper before calling `of_at`.
- Advance once across the fraction, validating all digits but accumulating at most three. Validate the remaining width before reading signed offset components. This is linear in input bytes, with a byte copy and no per-digit substrings or normalization of bad fields.
- Keep the package's extended and compact fixed offsets, including hour-only two-digit offsets. Reject abbreviated single digits, empty fractional parts, out-of-range fields or a suffix not fully consumed. The offset bound is syntactic, not a statement that such a time zone exists.

## Risks / Trade-offs

Applications relying on rollover or partial reads must validate or correct their source timestamps. Keep the original short-input and date/time separator errors. New field errors identify the category without echoing the input. A rollback restores the package and rebuilds the CLI; there is no layout or persistence change.
