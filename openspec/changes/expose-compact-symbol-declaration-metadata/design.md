## Decision
Project the owning module ID and checked declaration visibility directly from each serialized checked definition. Join module_id to the existing modules[].id table; do not infer the metadata from qualified names.

## Compatibility
The compact query keeps wang-symbols/1 and adds two fields; it retains private rows and all existing fields/order. This is declaration-level metadata and does not authorize a call. The non-flagged pretty output and the stable-symbols route are unchanged.
