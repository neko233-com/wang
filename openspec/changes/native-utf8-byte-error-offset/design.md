## Design

Track the lead byte's offset in the existing bounded native scan. Return the entire input length on success and the malformed sequence's start on failure; keep a wrapper with the original boolean semantics. Only the existing AsString dispatcher arm formats a diagnostic, using bounded stack storage for the byte offset and the existing failure path.

The offset is relative to the provided bytes or memview. Mutable byte storage still cannot alias an immutable string. No other file, text, network, binary or lossy consumer changes behavior.
