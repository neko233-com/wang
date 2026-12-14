## Context

The reader seeks to the final length and magic. The old writer copied all bytes from the runtime file, including every former payload and trailer, even though startup could reach only the last one.

## Goals / Non-Goals

For identical runtime and new payload bytes, a direct build and a rebuild using an earlier bundle must agree. This is not a runtime trimmer, executable validator, signature scheme or general-purpose overlay remover.

## Decisions

Parse at the end of a specified prefix of the same open file. Missing magic or a prefix too short for a complete trailer means plain data. A recognized trailer with a zero or out-of-range length is an error. For writing only, follow valid trailing layers until reaching a nonempty prefix; each step strictly decreases the end offset by at least 25 bytes. Rewind the handle and copy exactly that prefix without allocating or interpreting old payloads. Reject short reads. Continue using the existing exclusive staging file, flush and rename.

Startup still reads the last structurally valid payload once. A bundle used as input is not rewritten. An intentionally plain runtime must not itself end in a reserved WANGBIN trailer; magic embedded elsewhere has no special meaning.

## Risks / Trade-offs

The protocol identifies trailers by framing, not content authentication. Only contiguous terminal layers can be recognized. An unrelated overlay after a trailer is not scanned or removed. Release signing, if required, belongs after packaging.
