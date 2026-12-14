## Decisions

Certified edges are same-module named marked free calls, syntactically in
a return; they forward existing scalar parameters without a type change.
A template has at most one outgoing edge. Qualified template identities
detect cycles and missing proofs; paths admit at most 16 forwarding calls.
The 64-instance project limit remains shared across scalar specializations.

The original template is still checked for diagnostics only. Concrete
clone bodies use normal call checking and enqueue a newly discovered
callee only once; the FIFO drain runs outside caller scopes. The checked
resolution in an executable clone refers to the concrete callee definition,
never to its erased source template. No execution backend changes are needed.
