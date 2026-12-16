## Captured input and output extent

Validate geometry and input budget before taking one private byte copy. Reuse the JSONWire scanner's UTF-8 and string checks on that exact capture. No leading BOM, framing whitespace or second token is accepted. A BOM code point inside quotes is ordinary data, and controls may appear only through valid JSON escapes.

Replay the validated capture once to count exact decoded UTF-8 bytes under an independent limit, and once into the exact private allocation on success. Return no bytes on failure. The decoder converts escape sequences, not Unicode normalization or key comparison; the caller decides key equality and duplicate policy.
