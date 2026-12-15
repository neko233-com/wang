## Context

An immutable record is a nominal value, not a class pointer. Both execution paths already use four private 32-bit words, independent of the logical size in `wang layout`.

## Goals / Non-Goals

Enable unsigned lanes and natural alignment within the existing bound, preserving declared evaluation order. Do not expose an address, extend fixed-field indexing to expressions, or infer a public calling convention from a register.

## Decisions

1. Allocate an even word pair for uint64, low word first. Round each child offset up to its own alignment and retain its entire padded size. Round the end to the largest alignment. Reject a range past word four rather than reordering. A Vector3 remains 12/4, not 16/16.
2. Keep each initializer's actual checked width. Normalize a fitting literal to the destination; widen already unsigned narrower values only after expression evaluation. Require explicit casts for signed values or narrowing. The checked field identity, literal lane and element kind must agree, even at equal sizes.
3. Start constructors and extracted child carriers at zero. VM and Cranelift pack/unpack uint64 using unsigned 32-bit halves. Whole-value copies, synchronous arguments and returns retain the carrier. The hash domain and pre-existing field type IDs stay unchanged.
4. `ir/packed_record.rs` admits only align=4. Neither the VM's word arena nor native packed stack rows promise an eight-byte base. Keep the existing borrow, external signature, async and storage exclusions.

## Risks / Trade-offs

This does not close the full layout requirement. Reference members require a different ownership plan: `Value::Record` and the native vector currently copy bits, and `ownership::is_owning_struct` excludes values. Before allowing references, both backends need checked retain/move/release for construction, partial failure, overwrite, return, scope exit and unwinding, plus liveness and destructor tests. General arrays and physically addressable eight-byte rows likewise require new placement proofs, not only a larger stride.

## Migration Plan

Opt in by specifying an unsigned field. No old layouts change. Keep explicit casts where conversion is intentional. Roll back the bounded field forms and their fixtures together if any execution path disagrees.
