## Design

The child acquires a parent scope slot after validated admission and before its handle becomes observable. Body return never publishes a parent with pending children. The existing terminal transition rolls child failure/cancellation into the parent and does not automatically cancel siblings. The process ticket covers an admitted frame and is released after frame cleanup/body completion; each living child has its own ticket until its cleanup.

Native runtimes index only active dormant frames under the same gate as target readiness. VM registration similarly observes the cancellation state under a shared index gate. A change to a task's request or an inherited bound token sweeps affected dormant frames, authoritatively claims them once and detaches their target subscriptions. Drops execute outside gates. Ready work rechecks at delivery, running work rechecks before rearm.

Target identity is validated in all captured Task slots, including forwarding to another independently checked nested callback. The existing ancestor rule returns false before registration. General dynamic wait cycles, mutable capture shapes and suspension outside the current bounded plan remain out of scope.
