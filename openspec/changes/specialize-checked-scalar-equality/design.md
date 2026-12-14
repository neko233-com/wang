## One checked instance

A declaration certificate recognizes two distinct direct parameter operands and exactly one == or != operation, without interpreting an operator. Qualify both source input slots by declaration identity, keep a fixed bool result, and require equal concrete bool, signed/unsigned integer, binary32 or binary64 operand types. No annotations, indirect calls, containers, strings, explicit erasure or mixed-width conversions in this small domain.

The existing project-local instantiation budget, module-qualified key, fresh expression IDs and instance body checker remain authoritative. Both VM and Cranelift call the same concrete instance and consume the ordinary checked scalar comparison. No new runtime interpreter, tag, float rule or backend equality operation. Other fixed-return legacy generic shapes are not claimed.
