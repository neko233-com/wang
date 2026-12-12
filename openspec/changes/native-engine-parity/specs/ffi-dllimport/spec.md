## ADDED Requirements

### Requirement: Native engine pointer operations

Windows x64 native AOT SHALL lower Ptr operations for allocation, access, pointer arithmetic, UTF-8 C strings, DLL lookup and supported scalar indirect calls. Unsupported forms SHALL fail explicitly. Pointer storage MUST NOT be interpreted as managed objects.

#### Scenario: Owned memory and native GPU calls

- **WHEN** a program prepares a buffer then passes it to a native library
- **THEN** new allocations are zeroed, the return width matches the selected call, and the caller can read output before freeing the buffer once

#### Scenario: Invalid pointer operation

- **WHEN** an allocation size is invalid, ownership is missing on free, or a null address is dereferenced or called
- **THEN** the program reports an error and exits nonzero instead of continuing silently

#### Scenario: Typed store operands

- **WHEN** the checker resolves Ptr.StoreI32, Ptr.StoreI64, Ptr.StoreF64 or Ptr.StorePtr
- **THEN** it MUST retain the value operand's concrete type rather than forcing it to any, including signed numeric literals, so native code cannot confuse a managed handle with a scalar

#### Scenario: Native host declarations

- **WHEN** a reachable extern declaration binds a Windows DLL with scalar parameters
- **THEN** native AOT SHALL resolve the declared symbol on invocation using the Windows x64 calling convention and explicitly reject missing bindings and unsupported signatures, never emitting a zero-return stub

#### Scenario: Mixed Win64 slot diagnostics

- **WHEN** an integer, float, integer, float and integer are mapped to Win64 slots
- **THEN** the diagnostic model MUST assign RCX, XMM1, R8, XMM3 and the first stack slot, not two independent register sequences
