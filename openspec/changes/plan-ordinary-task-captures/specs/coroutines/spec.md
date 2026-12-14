## ADDED Requirements

### Requirement: Ordered compiler ownership plan for bounded ordinary task captures
For the private checked Win64 ordinary launch plan, native lowering MUST evaluate
ordered operands once. The plan MUST distinguish a non-owning checked scalar, an
Arc claim retained from a checked local, and an Arc claim transferred from a checked
owned result. It MUST NOT add admission, cleanup, unwind or record lifetime
guarantees.

#### Scenario: Checked scalar operands surrounding a supported Arc
- **WHEN** a named synchronous non-generic ordinary Wang procedure is launched with exact scalar slots and an `Arc<int64>` local or supported owned result
- **THEN** the compiler uses the ordered plan to retain only the local borrow and transfers the owned result without a second retain
- **AND** supported successful execution retains its original body and thunk behavior

#### Scenario: Ordinary channel transport remains outside this proof
- **WHEN** an existing ordinary launch passes a channel in addition to supported values
- **THEN** it keeps its existing lowering, without receiving the private checked capture plan or changing channel semantics
