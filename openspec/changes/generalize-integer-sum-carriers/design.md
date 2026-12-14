## Decision

Use `SumWidth::W64` for both signed and unsigned codec families. One type classifier recognizes the nine admitted scalar types. The checked maximum of the active arm types determines the carrier: up to 32 bits keep the existing I64 tag position; any 64-bit arm uses the same separate tag and raw 64-bit lane as the existing split Option and Result. VM encodes/decodes signed integers using exact two's-complement; native uses the already shared typed codec. Neither encoding reserves a sentinel.

Result.Try already decodes the selected arm before repacking and requires the exact same Err payload on input and return. The existing binder/direct-return forms suffice, including a wide Err, without an ABI or control-flow extension. Such an Err keeps both layouts split; narrow Err may transfer between carriers as before.

Unsupported float, ref, erased, generic signature, aggregate, hot/global, host, FFI and task forms remain outside the admitted family. Split values are also refused in unresolved generic bodies, which cannot prove a legacy erased parameter actually supplied the declared scalar. Existing packed locals keep their prior behavior.
