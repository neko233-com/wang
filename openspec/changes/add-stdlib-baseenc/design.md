## Decisions

Use one power-of-two residue algorithm in Wang with explicit codec flags. Factories distinguish the four alphabets; each accepts a padding policy. Uppercase Base32 and Base32hex are exact alphabets, not case-folded. Missing padding is not guessed.

Lengths are calculated in int64; public indexes and limits use int32. A decode scans the window before output allocation and rejects invalid letters, malformed final quanta and insufficient output allowance. Error offsets refer to the caller's original bytes. Raw decoded bytes never pass through string conversion.

## Scope

Whole values and caller-selected windows are in scope. MIME whitespace folding and incremental streams are not. A codec is not a signature or secrecy mechanism. No external dependencies or shared mutable tables are used.
