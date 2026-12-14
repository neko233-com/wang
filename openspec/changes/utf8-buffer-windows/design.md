## Design

The common bounds check validates offset first and compares length with the remaining bytes. Only then may the reader, writer or stream compute an end offset. The allocating encoder and caller-buffer writer share a single byte emitter; the whole-buffer reader and feed method reuse the bounded versions.

A malformed window is a caller error: it returns failure without advancing or poisoning the validator. A malformed UTF-8 sequence inside a valid window is a sticky stream error at its leading byte. The logical stream consists only of supplied window bytes. A reader never borrows a continuation from later fields. This avoids per-window slices without making a static allocation or latency claim.
