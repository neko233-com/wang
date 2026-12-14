## ADDED Requirements

### Requirement: A checked integer weak upgrade distinguishes owned presence from absence

`Weak<int64>.Upgrade()` MUST produce a local `Option<rc<int64>>`. Each successful upgrade MUST acquire exactly one strong reference to the existing cell and return Some; an expired upgrade MUST produce None without acquiring a strong reference. The declared operation MUST NOT return an empty raw Rc or provide Arc transport authority.

#### Scenario: A retained Some remains valid after the original strong handle leaves scope

- **WHEN** a live Weak from a local Rc or Arc is upgraded and the Option outlives the original strong owner
- **THEN** its Some payload is an ordinary local Rc over the same live cell
- **AND** the Option and each match binding release their retained ownership on all supported scope and guard exits

#### Scenario: Expired Weak and unproved use

- **WHEN** the last strong owner is gone before the upgrade
- **THEN** matching sees None and the strong count stays zero
- **AND** code expecting a bare Rc, choosing an unsupported Weak payload, or exposing the Option to a non-checked transport fails before execution
