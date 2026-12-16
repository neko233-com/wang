# W168: Win64 activation record reopen across test processes

On Foshan, three separate, sequential Windows test processes used the same isolated scratch directory. A passing process and its on-disk readback were verified before the next process started.

1. Enroll A at sequence 41 and install B42; verify the persisted activation record.
2. In a new process, reopen and authenticate B42, reject both stale A41 and equal B42, then accept a newly signed A43 carrying the earlier A content.
3. In another new process, reopen and authenticate A43 and reject all older and equal offers. Confirm that file identity, hashes, size, creation time and last-write time are unchanged from phase 2.

The fixture computes expected records and wire hashes from pinned test inputs, not from the record on disk. All three processes exited naturally with code 0; both streams reached EOF and no processes remained in the bounded Jobs. Peak fixture disk contents were five small files totaling 490 bytes. Only those verified files and four empty scratch directories were removed; validation receipts were retained.

This verifies restart of separate test processes with a test-only store. It does not establish production VM wiring, application restart, protection against external modification, or crash and power-loss durability. No full regression, cross-platform gate or GitHub Actions ran.
