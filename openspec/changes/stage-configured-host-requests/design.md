## Use and ownership

`wang_host::open_configured_request_service` takes trusted immutable
rules and record-declaration snapshots, a WNGR1 schema ID and exact bytes,
and fixed `ConfigSlot { argument, field_id }` pairs. The data-only
declaration is checked separately with no capabilities. Neither it nor
a record object is installed in the request VM. There must be exactly
one exported stable service, and the selections are nonempty and
one-to-one between zero-based parameter slots and positive field IDs.
Unbound values are supplied to `begin` in parameter order.

The real exact record decoder validates all payloads, including
unbound fields. Projection permits only bool/int64 with exact wire and
checked argument types. The WNGR1 schema ID, logical package/entry,
checked request symbol, code digest and runtime layout are separate.
A generation's existing revision digest still describes code, not
configuration authenticity. The caller is responsible for the trust
and persistence of the immutable input bytes.

## Publication

`prepare` stages the existing code offer and the full checked
configuration. It compares its declared schema with the installed
checked declaration and requires the same or next adjacent version and
ordinary read compatibility. Missing required fields are not supplied
or migrated. The owner may explicitly supply different values in a
valid record. Wire shape uses numeric IDs; field spelling/order is not
the binding.

Only the configured owner can consume this pair. It never exposes the
inner mutable publisher. `commit` first uses the existing opaque
owner/base comparison, then swaps the private configuration without a
fallible operation or external callback. Its exclusive Rust borrow
makes the pair indivisible to admission. The ordinary request lease
carries the selected checked code and copied arguments, not a live
configuration graph, lock, VM, pointer, or host. Old leases cannot
observe the new configuration or write any state back.

## Windows evidence pending

One owned Windows MSVC Rust host group with bounded clock channels:
- Old code and config are already executing at the checked clock when
  the owner publishes both replacements. New returns 252 first; old
  returns 22 after release and its graph retires. The illegal mixed
  results 1032 and 132 do not satisfy either observed result.
- Reject malformed data in an unbound field, wrong wire version,
  unreserved deletion and stale offer while keeping each actual current
  pair. An abandoned lease releases its graph.
- Reject duplicate or missing bindings, cross-kind typed projection,
  and wrong remaining arguments.

```pwsh
cargo test --locked --offline -j2 -p wang-host --lib verified_requests::configuration_tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate stage-configured-host-requests --strict
openspec validate hot-reload-modules --type spec --strict
```

No WNGR1, layout or ABI format changes, migration/backfill, file I/O,
network, arbitrary payload execution, engine change, or C/DLL/native
host integration. This is read-only configuration, not shared writable
hot state or general P0 reload closure.
