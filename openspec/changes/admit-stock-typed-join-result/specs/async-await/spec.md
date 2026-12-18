## ADDED Requirements

### Requirement: Scoped recoverable Int32 task observation

The stock Windows x64 MSVC fresh source VM MAY admit direct immutable `Task.JoinResult(ticket)` observations for eligible serial signed scalar launches in main or in exact checked call sites of its independently admitted private helpers.
It SHALL produce the existing checked `Result<int32, int32>` or `Result<int64, int32>` type corresponding exactly to the original checked worker result.

#### Scenario: Authenticate and select the authored rejection

- **GIVEN** the qualifying worker reaches its exact checked `Assert(false)` and wins terminal publication before cancellation
- **WHEN** the original root consumes the exact packet after worker body and receipt retirement
- **THEN** ordinary checked matching may select the `Err(1)` branch
- **AND** the owning CLI MUST prove physical pool retirement before reporting a successful process result

#### Scenario: Remain a hard failure

- **GIVEN** cancellation won before publication, worker failure is not the claimed authored edge, packet or ownership proof is invalid, or bounded observation/retirement fails
- **WHEN** the stock root handles the failed observation
- **THEN** it MUST NOT construct an Err payload for source recovery
- **AND** it SHALL retain the original CLI ownership cleanup and debt reporting behavior

#### Scenario: Compose through idle checked control

- **GIVEN** the first serial observation has retired its exact observer
- **WHEN** ordinary checked matching or if/else selects an int32 capture for another checked pair
- **THEN** both branch arms MUST preserve empty observer custody, and the later launch MUST consume the checked local capture
- **AND** a hard failure from the first observation MUST stop execution before the later offer
- **AND** an early normal exit or ordinary control while a ticket is live MUST be refused

#### Scenario: Close nested lexical owner blocks

- **GIVEN** a stock source root enters an explicit lexical block with no live observer
- **WHEN** it binds a local typed offer and its recoverable observation
- **THEN** both SHALL occur in the same block; only empty custody may cross its boundary
- **AND** straight-line nested blocks and later ordinary typed await reuse the same original owner
- **AND** an enclosing or nested wait on another block's ticket, a return from the owner block, or an alternative branch borrowing the enclosing ticket SHALL be refused

#### Scenario: Select a closed conditional owner arm

- **GIVEN** a checked condition whose alternative arms each own distinct source task rows and have no pending observer at entry or normal merge
- **WHEN** the original scoped VM executes its checked branch
- **THEN** only that exact condition and selected arm may introduce task publications; the other arm is not queued
- **AND** a later common launch observes only the ordinary scalar produced by the selected arm
- **AND** a hard failure in the selected arm MUST close the original scope and prevent a common subsequent offer
- **AND** no branch may merge a live observer, skip the required later offer by normal return, or pass an affine handle to an outer scope

#### Scenario: Repeat a closed typed owner range

- **GIVEN** original lowered signed half-open bounds and a checked non-escaping turn of typed source actions
- **WHEN** the VM runs the bounded range with the evaluated signed endpoints
- **THEN** every backedge MUST observe empty custody before authorizing the next turn
- **AND** equal or descending endpoints MUST make no loop offers; the upper endpoint, including a signed maximum, is excluded
- **AND** the original common continuation may resume only after exact empty-custody exit
- **AND** the root MUST enforce one shared limit of 32 typed turns, refusing unsafe/exhausted ranges with hard `E_TYPED_TASK_RANGE_BUDGET` before another offer
- **AND** hard observation/ownership/cancellation failure MUST stop the loop and later common offers under existing root cleanup
- **AND** unchecked calls or writes, `while`, jumps, early exits, unsigned/inclusive bounds and pending tickets across a turn MUST remain outside this route

#### Scenario: Cancel and retire only the exact owned ticket

- **GIVEN** one eligible stock-owned intact Int32 ticket bound in the same lexical region
- **WHEN** its original observer executes `Task.CancelAndJoin(ticket)`
- **THEN** it SHALL consume the same original slot and only admit a Boolean after the original active index and accepted worker body have retired
- **AND** `true` SHALL require an actual retired cancelled packet and evidence this observation owned the request, plus a witnessed worker cancellation gate or a valid completed body discarded at terminal cancellation
- **AND** an earlier hard worker failure MUST NOT become `true` when the legacy status later publishes Cancelled
- **AND** `false` SHALL require a completed retired Int32 packet, not an earlier state hint
- **AND** external/pre-existing cancellation, scope revocation, deadline/timeout, malformed or failed packets or unproved retirement MUST remain hard
- **AND** physical stock pool retirement MUST still precede a normal CLI process result

#### Scenario: Preserve the complete wide result through ordinary checked calls

- **GIVEN** an admitted Int64 worker returns a signed endpoint or a value above the exact floating-point integer range
- **WHEN** the original observer produces the canonical `Result<int64, int32>` and a checked callee matches it
- **THEN** `Ok` MUST preserve the exact signed bits independent of tag, and a proved `Err(1)` MUST preserve its separate Int32 payload with cleared unused bits
- **AND** no alternate callee, mismatched width, wrong scheduler or forged record payload may supply that result

#### Scenario: Borrow custody through one exact source helper

- **GIVEN** the fresh source entry directly returns one checked call to an unexported, non-generic, synchronous Int32 helper with an exact Int32 input
- **WHEN** the original helper body uses the existing closed owner plan for serial pairs, idle branches and admitted signed ranges
- **THEN** only the original call expression and function can activate that plan, using the entry's thread, scheduler and terminal cleanup
- **AND** no live receipt may cross a branch or escape the helper; a call outside the proved window, an alias, an unproved loop, cancellation or other hard failure cannot acquire or recreate the ownership plan
- **AND** ordinary callees may read a settled checked Result but do not borrow the task owner

#### Scenario: Reuse a closed helper at distinct direct call sites

- **GIVEN** main uses a bounded straight-line window of immutable direct call bindings to independently checked private recoverable helpers and returns the last binding
- **WHEN** an original call consumes its plan and returns its checked Int32 result
- **THEN** the next original call may use an exact literal or the exact recorded result of an earlier binding, on the same root scheduler
- **AND** its fresh template MUST NOT reuse a previous observer or branch decision; an unretired or failed invocation MUST NOT advance the window
- **AND** aliases, expression arithmetic inputs, nested or otherwise unproved calls into a task-owning helper, recursion, missing final bindings and conditional caller windows remain unsupported

#### Scenario: Replay signed ranges in a borrowed frame without renewing root fuel

- **GIVEN** an activated private helper range has exact evaluated-once signed half-open bounds and a closed local turn plan
- **WHEN** its original range enters, advances or exits, including across repeated calls to that helper
- **THEN** only the original range, function, activation and root scheduler can authorize a turn; the total bound MUST fit the remaining root-wide turn fuel before the next offer
- **AND** an empty range produces no range offer; only its proved continuation can proceed
- **AND** no observer or side effect is carried over the backedge; a hard error, exhausted fuel or cancellation prevents later turns and calls

#### Scenario: Compose a closed root pair and a borrowed helper on one scheduler

- **GIVEN** the original straight-line entry has immutable Int32 launch/await pairs and exact calls to admitted recoverable helpers
- **WHEN** a root await or a helper call returns its retired scalar receipt
- **THEN** later original actions may use that exact prior binding on the same root scheduler
- **AND** a helper suspends only the next unopened root actions, restores the exact continuation once on complete custody, and cannot resume it after cancellation, a hard failure or an unmatched observation
- **AND** mixed caller loops, root Result transformations, ticket aliases, and live overlapping ownership remain unsupported

#### Scenario: Select only an idle caller arm and merge closed scopes

- **GIVEN** an exact Int32 entry receipt is retired and bounds a lexical caller branch whose checked scalar condition reads only dominating retired bindings
- **WHEN** the original branch selects a helper-call sequence
- **THEN** only that arm's original actions may borrow the entry owner on its original scheduler
- **AND** branch-local receipts may feed later calls in the same arm but are not visible at the merge; the unopened suffix may use dominating receipts only
- **AND** an unselected call, live caller ticket, mutable or aliased input, impure condition, caller loop, or hard failure cannot acquire the selected continuation

#### Scenario: Do not mint authority from another route

- **GIVEN** the syntax appears in native, archive, hosted or reopened execution, or outside the checked serial stock ownership region
- **WHEN** checking or admitting that route
- **THEN** it MUST refuse without selecting a legacy fallback
- **AND** legacy Boolean Join and regular typed await remain unchanged.

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** Only an uncancelled, authenticated retired rejection from the exact authored `Assert(false)` edge SHALL become `Err(1)`.
- **AND** This value denotes that authored rejection only.
- **AND** The normal result SHALL become `Ok(payload)` with the exact signed worker-width payload; the Int64 payload and tag SHALL remain independent.
- **AND** The signed Int32 error lane SHALL use canonical padding.
- **AND** A mismatched packet width, nominal record carrier or malformed tag SHALL NOT synthesize a recovery value.
- **AND** No numeric sentinel SHALL indicate success or failure.
- **AND** An Int64 pair in a structured owner SHALL use its own exact JoinResult observer; a different pair cannot grant it a new typed await route.
