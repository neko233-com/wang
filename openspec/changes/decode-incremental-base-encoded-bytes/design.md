## Design

Hold a fixed alphabet table and one scalar quantum between pushes. Use a private snapshot of only the admitted chunk to dry-validate all bytes, then allocate the exact number of complete output bytes and replay on that snapshot. Transient memory is at most one admitted copied input chunk plus its exact output (and constant state). Work is linear in admitted input; no full-value buffer accumulates. Callers choose chunk size as well as two cumulative limits.

Offsets in wire errors count from the beginning of this value, independent of source-window offset. Invalid windows can be retried without changing state. Malformed bytes or exceeded limits latch a stable failure and publish no part of that feed, even if it started with complete quanta. The input_count and output_count methods report committed bytes; successful earlier results cannot be rolled back. A client needing whole-value atomicity must withhold its own downstream commit until finish.

The selected one-shot alphabet and padding rules are preserved. Tail length, required padding and unused bits are checked before publication. One successful finish may return a short tail, subsequent finishes return empty, and future feeds are refused. There is no automatic whitespace skip, repair, mixed alphabet, parallel use or implicit reset.
