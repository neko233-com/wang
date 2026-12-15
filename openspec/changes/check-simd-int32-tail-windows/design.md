## One guard for both element types

The checked SIMD operation supplies the existing exact bytes/int32 offset/int32 count and a concrete vector type for stores. Keep the literal count diagnostics and reject unsupported scope before lowering. The IR classifies full and prefix operations separately; a prefix carries the memory element and write direction without changing a full operation.

The VM checks a complete logical byte range before decoding or modifying any words. The native helper retains the existing header, signed-offset and count validation, length (not capacity), width and offset-at-most-length-minus-width guards. Zero at logical end returns without touching the payload pointer. Counts 1, 2, 3 and 4 use 4, 8, 8+4 and 16 bytes, respectively. No load-and-mask of a short range is permitted. Stored int32 words retain two's complement bits. The narrow integer result stays I32X4 with zero fill, using only integer registers and no Float32 round trip. The Float32 prefix still reinterprets the same raw words in the existing vector type; full loads and stores are unchanged.

## Packet witness

A small tile-delta packet keeps sentinels at both ends, clips active signed deltas with existing packed integer math, and stores only its original logical number of words. Test each length including zero, unaligned offsets, input immutability and the exact order of seven operand observations. No application or standard library path is retrofitted.
