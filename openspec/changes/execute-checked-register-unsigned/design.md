## Design

Register kinds carry checked Integer signedness and semantic width independent of the shared i64 machine-word carrier. Accept the existing int64 and bool kinds plus all unsigned scalar widths. Typed unsigned values use Value::UInt at VM call and return boundaries; require canonical narrower values before loading or exposing words. uint64 accepts all 64 bits, including checked WideInt, and comparisons use unsigned interpretation.

Use Compute.integer for add/sub/mul/div/mod and checked Store.ty for compound operations. Verify the computation width matches both slots and the destination. Same-kind comparisons use existing scalar comparison and ordering. Constants, copies, guards, call arguments, results and returns keep their exact kinds. Preserve shared numeric wrap and division-trap dispatch. No private implementation of unsigned arithmetic or implicit conversion.

Mixed widths or tags, casts, unsigned negation/ranges, narrow signed widths and the existing annotation/watch/task exclusions aren't expanded. Unsupported bodies or host argument words stay on structured execution before any effects; a started register frame never retries.
