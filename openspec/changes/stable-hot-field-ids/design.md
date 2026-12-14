## Design

Validate the opt-in contract using checked types, existing annotation syntax and spans. Limit the first version to nongeneric classes with bool, scalar integers and floats, string, bytes and JSON fields. Require identical checked type for a retained ID even when no value exists; any manual converter is a separate feature.

Pair declarations by the VM's existing logical module identity and class name. Before staging globals or running any initializer, reject a downgrade, schema ID change, class removal, an annotation-mode transition, omitted or reused tombstones, or an unversioned shape edit. A cold load starts a fresh history. Compare numeric ID maps so field order is immaterial.

Feed the preflight mapping into actual object migration. Keep the existing aliases, transactional snapshot, safe defaults and delayed field removal reporting. Do not change global initialization ordering or archived representation.

Ownership: private `hot_schema.rs`, one checker hook, VM preflight and object migration. No parser, AST, loader or editor syntax changes.
