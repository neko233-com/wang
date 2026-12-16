## ADDED Requirements

### Requirement: A certified ordinary Join bridge admits its caller's retained values

The Windows x64 MSVC VM SHALL borrow caller locals and evaluated arguments
at a unique non-first same-stack await of a certified Task-to-Bool bridge
in an exact direct Wang call. The bridge SHALL bind an immutable local to
Join of its Task parameter then return that local. After operand evaluation,
the real Join SHALL check caller and callee roots with one graph bound.
Refusal SHALL precede waiting and all subsequent caller arguments and effects.

#### Scenario: An earlier unnamed argument contains a raw view

- **WHEN** the actual argument prefix holds a class containing a raw MemView
  and the certified child reaches its ordinary Join
- **THEN** the VM reports `E_VIEW_ASYNC` at the child Join and does not execute
  the caller's remaining arguments or pending call

#### Scenario: The bridge operand creates a raw view in a caller object

- **WHEN** evaluation of the Task argument mutates an alias of the caller's
  retained object to contain a raw view before entering the certified child
- **THEN** admission sees the updated caller object at the child Join and
  refuses before waiting

#### Scenario: Independent copies and pure same-stack calls remain usable

- **WHEN** the caller retains only checked safe values at the real Join, or the
  same-stack call does not satisfy the certified bridge shape
- **THEN** the safe real Join can continue, and other same-stack calls retain
  their existing evaluation behavior
