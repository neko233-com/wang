## Existing ownership and sizing

`unescape`, `form_unescape`, and `form` snapshot their input string with `Bytes.FromString`. The private decoder receives only the whole snapshot or a component delimited by raw `&` and its first raw `=`. No callback or asynchronous operation can mutate that snapshot between scans.

The preflight counts one output octet per raw byte or well-formed `%HH` token. It cannot step beyond the exclusive end: the existing hex reader checks `end - i >= 3` first. The count is at most the admitted component length, so neither pass advances I32 positions beyond that length or reads/writes outside its window. The second pass uses the same hex reader, applies raw plus-to-space only in form mode, and emits exactly the measured length. The fresh decoded buffer is strictly validated by `utf8.valid` before creating the returned string with `AsString`; no raw or mutable view escapes.

## Observable behavior

Malformed escapes still take priority over malformed UTF-8 within one component. Form admission checks its pair budget before that pair, and decodes the key before its value and each pair in order. Failures still return empty values or no pairs. Matched windows do not use following delimiters or component bytes to complete an escape.

The extra pass removes an owned prefix slice and an encoded-width output staging buffer. It is not a general zero-allocation, peak RSS, or throughput promise. The owned input snapshot and final string still exist; UTF-8 validation may allocate its state, and earlier valid form pairs can allocate privately before a later failure.
