## Contract

A `var` declaration may use the same exact initializer and nominal row layout as the existing `let` packed place. A checked direct index target carries its lexical declaration, exact layout and signed index. The RHS must already be an ordinary same-nominal record value. Ordinary row copies remain immutable records and cannot alias the local payload.

The shared plain Store plan evaluates RHS before index, as ordinary Wang assignment does. A failing RHS prevents index evaluation. Once the RHS and index are complete, bounds are checked before obtaining a writable range or performing a store. No partial row is observable: record creation and index checking can fail before any row word is changed, and the word copy runs without calls or borrowed row values.

The structured VM writes into its existing raw word arena only after all expressions return. Cranelift writes only the record's checked words to its existing exact-size stack slot. Other consumers see just the actual RHS and index operands in that order. Neither compiler annotations nor watched/verified execution or scoped task promises are widened.
