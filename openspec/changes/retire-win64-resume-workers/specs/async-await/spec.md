## ADDED Requirements

### Requirement: Retire freestanding Win64 resumable workers by original handle

The freestanding Windows x64 AOT runtime SHALL account for each accepted resumable worker until its original Windows thread handle has signaled and has been closed successfully. This physical retirement SHALL NOT change the existing logical Join and cancellation outcomes or extend support to another scheduler or target.

#### Scenario: A logical outcome is observable before physical retirement

- **WHEN** a resumable stage gives up its frame and publishes its final logical result while its Windows worker has not yet returned
- **THEN** the checked observer can see the existing logical result and the original physical lease still counts toward root drain

#### Scenario: A stage reparks and a new stage uses the frame

- **WHEN** a stage parks on a subsequent dependency or a later continuation is dispatched for the same frame
- **THEN** the earlier worker's physical lease remains charged independently, and retiring a later worker does not discharge it

#### Scenario: A retirement claim cannot establish signal and close

- **WHEN** retirement claims a tail for its original handle, generation and thread ID
- **THEN** wait and close occur outside the graph lock, timeout does not close or discharge the lease, and a proven signal plus a successful close discharges that same claim only once
- **AND** an ownership, wait, close or revalidation contradiction keeps the debt and prevents a successful root drain

#### Scenario: Logical work is exhausted with an owed worker

- **WHEN** root drain finds no remaining logical work but resumable physical debt still exists
- **THEN** it SHALL NOT return success until the original handle debt is retired, and SHALL fail closed if that retirement cannot be established within the bounded final drain
