# W186: Known fresh async view carriers

The checker now rejects a known borrowed memory view hidden in the single mutable any field of an exact, fresh checked constructor before its result is captured across an async suspension. It uses the same narrow same-module provenance proof as the existing readonly case; it does not mark all any fields as borrowed, track arbitrary later assignments, or change the readonly diagnostic.

Foshan ran one newly selected Windows x64 integration test after an offline compile. Its negative example passed through the checker only; it asserted the diagnostic and offer(b) source range without executing the view. The positive controls ran detached byte-copy and scalar values and both produced the expected 68. The test process exited naturally, closed both streams, and left no job processes. Its empty private directory was removed.

Measured source tree: 3a154cab80b320bdcbaa7756a6a3f6e3d3c842ef. The product files were merged alongside disjoint W185 packaging files. This is not a general async ownership/lifetime sign-off. Overall estimate remains 79.30% and complete foundational contracts remain 7/25. No full regression, hosted CI or other platform run.
