## Why

A scalar optional result vanishes at the next call boundary unless Wang can keep its exact Some/None value in class state. Begin with an existing one-word carrier rather than interpreting a zero payload, a raw pointer, or erased data as absence.

## What Changes

Permit exactly Option<int32> on ordinary non-generic class fields, with the existing requirement that explicit constructors supply all fields. Ordinary typed field reads and assignments reuse the checked sum and class storage. Reflected writes, implicit/default construction, class hot-state migration, value-record/general storage, expanded payloads and external ABI are outside this change. An ABI 2 archive rechecks the same source; it does not serialize a live instance.
