## ADDED Requirements

### Requirement: Varint reads respect logical byte windows

The signed and unsigned window readers MUST validate the entire half-open byte window before any index or endpoint addition. They use the existing canonical 64-bit rules and return relative size. Invalid windows return `invalid_window`; a legal window with no terminator returns `truncated` unless an in-window byte already proves overflow. Failed size and value are zero. Bytes outside the window cannot affect the result and no input byte is changed.

#### Scenario: The next byte belongs to another logical window
- **GIVEN** one backing contains `AC 02` at an offset, with the current window covering only `AC`.
- **WHEN** the caller reads that window, then retries with both bytes.
- **THEN** the first result is `truncated` with size and value zero; the second returns 300 with size two. The input remains unchanged.

#### Scenario: Preserve existing varint distinctions
- **GIVEN** a legal empty window, an out-of-buffer window, and a ten-byte field whose last byte exceeds the original limit.
- **WHEN** the caller reads each window with the signed or unsigned entry.
- **THEN** an empty window is `truncated`, a bad window is `invalid_window`, and only a window containing the tenth byte reports `overflow`. The legacy full-remainder entries keep `invalid_offset` and their prior decode behavior.
