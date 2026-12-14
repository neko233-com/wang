## Decisions

- Literal and index plans borrow checked operands (no data cloning). Sequence element type and index storage class come from existing checker results.
- A VM List result wraps the existing Rc when an allowed erased/legacy producer returned the Array variant. This preserves the original storage alias, does not validate additional casts or alter readonly/escape rules, and restores the concrete checked List identity.
- Cranelift continues to use the same packed sequence handle for supported arrays and lists. Native TypeOf labels only concrete statically known types. No new representation tag or host ABI.
- Leave contextual array checking and ownership permissions to the existing checker. Index byte bounds remain enforced by the existing VM and native storage accesses.
