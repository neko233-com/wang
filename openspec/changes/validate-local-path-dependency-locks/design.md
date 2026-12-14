## Design

Use the existing lock reader for each selected path dependency, even a leaf with no outgoing Git edges. Treat missing child locks as optional, matching the compiler loader. Propagate an effective-Git flag during the existing traversal and only write the root lock when it is true. An effective path overrides other declared metadata; its presence alone cannot trigger a write. The existing mixed graph's records, traversal order and Git pin resolution are unchanged. Do not delete outdated or existing lock files.
