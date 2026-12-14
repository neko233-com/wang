## Context

Release evolution allows adding required fields. The reader requires them even where an unrelated hot default exists. Reading with a new schema alone cannot prove removal history or tell if an absent field was never written.

## Decisions

1. Select the same ID on the two installed projects, require `old.version.checked_add(1) == Some(new.version)`, verify release evolution, and require at least one new ID. Ordinary compatible reads remain on the old API.
2. Share the strict field decoder. Migration also requires exact versions and all active fields, including the removed old fields and the ignored retained portion of the seed. A previously readable but older record cannot stand in for the specified writer.
3. Encode in reader ID order using the input whenever the ID was active, otherwise the seed. Old names are never looked up in the new declaration. Apply the same 1 MiB limit during final encoding, even for a size query.
4. Reject identical engines, null required arguments and overlapping writable regions before borrowing. Live engines and valid sized ranges remain trusted caller obligations. No engine is borrowed mutably during encoding. Only owned bytes or an owned error survive; diagnostics go to the reader. The existing export copy protocol runs only after successful construction.

## Limits

No general converters, automatic history traversal, provenance checks, schema inference, persistence, defaults or runtime application. The host remains responsible for selecting trusted declarations, explicit seed data and when to import and apply output.
