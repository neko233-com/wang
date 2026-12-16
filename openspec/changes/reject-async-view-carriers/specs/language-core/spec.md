## ADDED Requirements

### Requirement: Statically visible raw view carriers in async code

The checker MUST reject async parameters, results, implicit receivers and expression values or targets with `E_VIEW_ASYNC` when their resolved storage type contains a raw view. This includes arrays, collection elements, map keys and values, channels, typed references and concrete class fields. It MUST determine class containment by full checked identity and completed field definitions before checking bodies.

#### Scenario: Forward and cyclic class references
- **WHEN** a class reaches a raw view through one or more concrete field types, even across a cycle
- **THEN** an async boundary rejects that carrier regardless of declaration order, including an unused implicit receiver.

#### Scenario: Unrelated classes
- **WHEN** an async signature names a class whose fields form a cycle without a raw view, or another module has a same-named class containing a view
- **THEN** neither the cycle alone nor the unrelated name makes that signature a view carrier.

#### Scenario: Visible storage before conversion
- **WHEN** an async expression produces a typed view carrier before conversion to `any` or targets a typed view carrier
- **THEN** the checker rejects the expression even if no field is read.

#### Scenario: Proven view reaching an ordinary direct async source invocation

- **WHEN** a synchronous caller passes a raw view directly, through a checked erasure cast, as part of a fresh erased array, or through an immutable lexical Any binding and an exact same-module forwarding helper to a resolved async function or nominal method
- **THEN** the checker rejects the call operand with `E_VIEW_ASYNC` before losing the raw provenance.
- Independent byte copies and unrelated unknown Any remain admitted. An immutable binding of an erased aggregate is not proof that its contents cannot change. This bounded rule does not infer arbitrary heap state, function values, task captures, or foreign callback effects.
