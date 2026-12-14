## Decisions

The limit is 64 simultaneously loading modules including the entry.
A known module is reused before the limit test, so cyclic imports that return
to an interned module and any number of siblings do not spend another active
slot. Archive error text remains compatible; normal source checking uses
E_IMPORT_DEPTH. This is not a limit on total graph size.
