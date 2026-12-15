## 1. Implementation

- [x] 1.1 Admit exact checked runtime int32 read operands and keep existing literal behavior.
- [x] 1.2 Share exact nominal field and finite slot proof; add VM and native projection without boxed storage.
- [x] 1.3 Write the normal finite consumer, check-only controls and updated contract.

## 2. Windows verification

- [ ] 2.1 Run only the two directly affected core test targets, including slot/mutation identity and pure signed bound controls.
- [ ] 2.2 Run the one normal fixture through source VM, no-loose-source ABI2 and actual self-linked Win64 PE from a single verified default CLI; format and validate scoped specs.
