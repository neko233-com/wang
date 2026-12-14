## ADDED Requirements

### Requirement: R12-windows-consumer-cooked-player — Independent cooked-player executable evidence

An opt-in Windows x64 consuming probe MUST package its own gameplay source archive and actual scene/texture resources into a standalone native host EXE built against the existing Wang Embed ABI. It MUST exercise the unmodified BlackEngine WGL and keyboard emitters on a hidden surface. Only the EXE and matching Wang DLL may be required in the execution directory; the proof does not cover the production installer, updater, visible interaction, save migration or other render backends.

#### Scenario: A hidden cooked player runs on its own embedded resources

- **WHEN** the host starts with only its EXE and DLL and receives right, pick-up and reset messages on its own HWND
- **THEN** the cooked mesh, material and real project poses render to GPU pixels, movement and pick-up change the readback, and reset matches the initial BGRA bytes
- **AND** the bounded acceptance process exits successfully without generating Wang C++ or editing the consumer checkout
