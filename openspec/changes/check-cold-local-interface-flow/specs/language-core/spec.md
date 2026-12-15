## ADDED Requirements

### Requirement: Local interface dispatch during cold initialization

A reachable synchronous interface call on a lexical local tracked from a fully checked class construction or fixed nominal source MUST contribute the checked implementations possible at that call to cold global read analysis. A tracked local with an open candidate set MUST use the full checked implementation set for the resolved interface selector. This rule does not award a proof to unrelated dynamic or external calls.

#### Scenario: Collect only the reaching assignments
- **WHEN** a cold initializer reaches a helper that selects a local receiver on branches or through a loop
- **THEN** the checker joins reachable definitions by lexical binding, preserving a possible zero iteration, without carrying returned or shadowed locals past their scope
- **AND** any candidate reading a required global too early is reported as `E_GLOBAL_INIT_ORDER` at the initiating call with the reader and declaration notes

#### Scenario: A tracked input cannot be resolved
- **WHEN** another possible assignment provides a receiver of unknown nominal identity
- **THEN** the checker does not use the previous assignment as a proof or discard the call edge; it conservatively checks all implemented methods of that exact interface selector

#### Scenario: All possible readers have initialized dependencies
- **WHEN** the tracked implementations only read already initialized globals on reachable edges
- **THEN** initialization remains valid and runtime dispatch still chooses the actual object's method
