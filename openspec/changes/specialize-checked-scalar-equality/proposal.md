## Why

A plain generic equality predicate currently type-checks through an erased operand slot. A Win64 executable compares float bits, disagreeing with typed numeric equality used by the VM for signed zero.

## Change

Recognize only a closed unannotated synchronous free function with one declared type parameter, two bare operands of that parameter and a single direct equality/inequality return of type bool. Reuse the existing checked scalar instance path; never execute the erased template for this shape.

No new operators, class layout, abstract constraints, public ABI or generic storage.
