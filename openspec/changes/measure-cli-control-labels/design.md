## Context
PLAN E07. The original example strips styles from a rendered table. The old scanner looks only for m/K/H/J and drops ESC elsewhere; it does not compose with hide_cursor, show_cursor or hyperlink.

## Decisions
- Scan a private UTF-8 copy, recognizing ASCII delimiters, skipping only complete control spans. The read index always advances, the compacting write index never overtakes it. Only full ASCII control sequences or entire OSC 8 wrappers are removed, so UTF-8 labels are preserved. Unrecognized starts keep their ESC byte and leave a later ESC eligible for independent recognition. Each lookahead stops at a non-parameter, control byte or end, avoiding a search through unrelated controls.
- Width remains scalar count, not grapheme or terminal cell width. Skip subtraction for nonpositive widths, and preflight the encoded byte cost of spaces plus original text. Pad to a fixed gap, placing any odd center remainder on the right. The caller still owns any practical memory limit within representable sizes.
- Existing plain text, color helpers, rendered controls, Table layout and public signatures are unchanged. No generic terminal parser or security filtering; no BEL-terminated OSC, arbitrary OSC parameters, C1 introducers, East Asian width, clipboard or terminal operations.

## Trade-offs and rollout
Stripping complete controls costs linear space in the text size, not a zero-allocation promise. Literal recovery intentionally changes unknown and truncated sequences. Do not send untrusted text directly to a terminal. Rebuild consumers to pick up the new Wang package; existing archives do not change in place. Roll back by restoring the old package and rebuilding, avoiding cursor controls and hyperlink labels in the old padding paths.
