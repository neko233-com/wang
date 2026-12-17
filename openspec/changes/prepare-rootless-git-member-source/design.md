## Design

`wang get . --install <direct-member-alias> --commit <full-oid>` names one
repository source; aliases with that same exact origin and named ref may
share it. Other declarations still need installed checkouts. The explicit
operation is separate from legacy root `--update`; existing pins constrain the
transaction instead of being advanced.

In a fresh same-volume owned stage, initialize without templates and acquire
one full branch/tag ref (depth one, no tags or submodule recursion) into a
private local ref. Check its raw object kind and peeled commit against the
expected full ID before checking it out detached. Recheck origin, selector,
raw object, and detached HEAD on snapshot admission. Transport is limited to
plain HTTPS repository origins or explicit local-file Git policy; this does
not claim credential-helper/interactive private server support or a total
transfer byte/time quota.

Use the existing exact member owner graph on staged sources, including
tracked package entries and lock files. Windows publishes the whole keyed
generation in a single same-volume no-replace rename, never into a visible
empty generation. If a competing complete generation is already present,
revalidate its actual member graph. Compare the original ordinary app
manifest bytes as well as the previous lock immediately before lock
publication. A late failure can leave a verified unreferenced snapshot; it
cannot make the lock refer to an unpublished generation. Cleanup uses held
ordinary directory handles and recorded file identities; if custody cannot
be verified the process reports retained scratch. Concurrent hostile
replacement of user-owned paths and cross-file crash durability are outside
scope. Legacy Git update cannot advance this independent cache namespace.
Acquisition is Windows-only until other platforms have equivalent tested
no-replace publication and directory custody; existing installed reads are
not changed.

No default unpinned acquisition, versions, mixed path graphs, automatic
multi-repository install, cache garbage collection, or archive/watch
provenance extension.
