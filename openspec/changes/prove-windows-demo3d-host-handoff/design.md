## Design

The existing snapshot probe's opt-in mode builds controlled v1/v2 archives in the Wang scratch directory. The compatible v2 changes only its staged wrapper's right-orbit input calculation; the true template and full record identity remain pinned. Two independently checked negative archives change either the record identity or the actual restore result by +0.25 in x. A truncated copy probes archive decoding.

The existing owner thread keeps one live generation with its engine and session. Export its explicit checkpoint to bytes, cold load an isolated candidate engine, import a detached DTO, and build a new candidate session. Release the DTO; both the candidate re-encoded checkpoint and zero-tick frame must agree with the incumbent. No handle crosses an engine boundary. A single swap of the owning generation pointer is the only publication point; candidate ownership is destroyed on error and retired ownership is destroyed after success. This assumes trusted scratch code and a serial host, not executable trust, arbitrary external-effect rollback, same-VM or parallel frame replacement.

The real reference uses two fresh sessions reconstructed in an independent v1 VM to prove that the new candidate's identical key input now chooses the opposite real trajectory, not an approximated pixel or simulation.
