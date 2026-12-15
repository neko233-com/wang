## ADDED Requirements

### Requirement: Checked synchronous TCP send windows

A checked `Net.TcpSendWindow` MUST require Net and Bytes, a direct unexposed local `Bytes.New` owner, and a synchronous immutable function-body binding. Operands are evaluated once from left to right. Both bounds and the signed 32-bit length are checked before any send. The owner is held through synchronous consumption without exposing a Wang view or copying payload bytes.

#### Scenario: Initialized subwindow only
- **GIVEN** a local owner filled by direct checked `Net.TcpRecvInto` and containing bytes outside the requested half-open window.
- **WHEN** the caller sends the checked window on a TCP stream.
- **THEN** only the selected bytes are sent; a valid empty window checks the socket and sends zero bytes.

#### Scenario: No authority for another view or use
- **GIVEN** an aliased, erased, escaped, wrong-owner, or asynchronous use.
- **WHEN** it cannot earn the exact checked send proof.
- **THEN** it is rejected before code generation or execution. Direct receive does not grant the existing growth or callback-window permission.
