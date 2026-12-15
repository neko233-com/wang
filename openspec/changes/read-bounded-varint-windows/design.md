## Design

Both public window readers use one decoder with a proven exclusive stop. Reject negative offset or count, offset past the current byte length, and count beyond the remaining length before the only endpoint addition. The legacy readers call exactly the same decoder with the physical end after their existing offset check. Relative size, ZigZag, full-width unsigned bit representation, overflow, canonicality, and failure payloads remain unchanged.

The framing decoder feeds only its initialized header prefix to the new unsigned reader. Its previous control flow already waited for a terminating byte or a tenth-byte determination; this change makes its logical boundary explicit rather than claiming an observed framing failure. A delivered frame remains independently owned; a caller can still reuse earlier input chunks as before. No raw view lifetime is introduced. Bounds describe initialized protocol bytes, not storage size or a new caller capability.

No compiler, VM, Native, object, file, socket or package registry change is required. Existing Bytes indexing implements reads on every route. An ordinary invalid window is reported as a value, never executed as an invalid program.
