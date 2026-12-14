## ADDED Requirements

### Requirement: Lexically proved immutable scalars across one int32 child await

In the private typed one-child profile the compiler SHALL resolve each
post-wait read to its lexical definition and retain only the distinct
pre-wait immutable int32 or bool definitions that it reads. This replaces
the prior isolated zero-local restriction only for those proved definitions.

#### Scenario: A scalar is used in an untaken branch or different terminal arm

- **WHEN** any arm, condition, helper argument or nested branch reads a pre-wait definition
- **THEN** the union selects it once and the layout is ordered by declaration ordinal, not use order or runtime outcome

#### Scenario: More declarations than storage words

- **WHEN** thirteen pre-launch definitions supply just one value used after the await
- **THEN** just that definition occupies the first slot, independent of its initializer dependencies, and the child delivery retains its own two words

#### Scenario: Capacity and source position

- **WHEN** a post-wait expression first reads an eleventh distinct pre-wait definition
- **THEN** checking fails at that precise read without installing a partial continuation; ten distinct reads and arbitrary repeats remain admissible

#### Scenario: A local name is reused or a layout is stale

- **WHEN** a helper, nested lexical binding or Ready payload supplies a value rather than a retained local
- **THEN** it cannot borrow the outer slot by name; mismatched IDs, use edges, masks, write permissions or types fail reproof even under a warm statement cache

#### Scenario: No crossing definitions

- **WHEN** the consumer uses only parameters and resumed locals
- **THEN** its original zero-spill single-Stop shape remains valid with no ownership, mutation or multi-wait extension
