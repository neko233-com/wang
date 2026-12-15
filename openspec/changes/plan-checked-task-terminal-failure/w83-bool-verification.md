## Windows proof: one checked Bool task operand

The existing certified ordinary and scoped Task failure path may admit one
by-value Bool formal. Only a resolved named synchronous Wang worker, an exact
ordinary/scoped launch site, and one exact Bool literal or immutable lexical
read qualify. The frontend still checks the closed worker body and existing
cleanup edge. Both VM and local default Win64 emission bind this same site,
worker, linkage, target ID and capture ID before using their current scalar
argument transfer. No new task mode, slot, scheduler, retention, ownership
transfer or C ABI is introduced. The old nullary cases keep their current
scope. The VM Bool path also needs the existing fresh ordinary ownership
authority (including an actual scheduler-owned child); it is not installed
by embedding, watch, or attached hosts. Hosted and cross-target native
compilation do not adopt the new Bool proof.

Passed the exact checked Core test:
checked_task_leaf::tests::checked_task_leaf_binds_exact_bool_operand_and_keeps_other_sites_legacy.
This only builds checked facts and does not run a task. The application fixture
passed with one measured shared CLI and real no-plugins default Win64 PE:
source VM, normally reopened source-free server ABI2, then PE. It observes two
deliberate normal application assertion failures as Task outcomes (one direct
and one linked), an independently successful subsequent worker, and the fact
that the failing worker did not run its suffix. The scope preserves the
existing task panic reason, parent precedence/retirement, and no changes to
timer, preemption or admission rollback. It is not a general P0 tasks gate
or evidence of reclaiming task-record or invocation storage.

See [W83 targeted Windows verification](../../../docs/windows-w83-validation.md) for the exact application receipt and scope.
