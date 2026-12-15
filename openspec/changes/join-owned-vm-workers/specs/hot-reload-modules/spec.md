## ADDED Requirements

### Requirement: Terminal native VM worker ownership

A native VM owner MUST allow its accepted worker graph to complete before closing its queue and joining the OS workers it created.

#### Scenario: Descendants are admitted until the owner is quiescent

- **WHEN** an idle owning VM is consumed at its terminal boundary with accepted ordinary work still live
- **THEN** existing work can launch and join legal descendants and deliver their terminal outcomes before the queue disconnects
- **AND** the existing timer idle barrier is preserved and actual OS worker handles, including grown workers, are joined after releasing the pool lock
- **AND** the terminal receipt distinguishes joined workers and joined panics from an idle VM that did not create a worker pool

#### Scenario: Attached execution has no close authority

- **WHEN** an attached VM or a worker shares the original scheduler
- **THEN** it MUST NOT close the owner's queue, wait on itself, or report successful owner retirement
- **AND** dropping a VM without opting into terminal completion does not implicitly join worker threads

These guarantees concern only this VM's worker pool and its existing owned
idle services. They do not attest external server, DLL/FFI, callback or
caller-thread TLS quiescence, change reload publication, or authorize module unload.