## Context

A normal class migration constructs a new object against the candidate
declaration. An Rc instead shares a cell containing the old object. An
interface dispatch, runtime type check or reflected operation can still use
that object's physical key. A new definition with the same display name
or matching field count is insufficient.

## Decisions

1. Check direct Rc/Weak class declarations in their respective projects.
   Require the same raw key as well as the paired module and declaration
   name. Compare every field in order, with unchanged checked type and
   readonly status. For a marked hot schema, each destination must correspond
   to the same source field by ID. Do not migrate, rekey or evaluate defaults.
2. Admit only nongeneric concrete classes with readonly bool, integer or
   string fields. Reject mutable or nested payloads rather than assuming
   a candidate initializer cannot write through a shared object. Check the
   real object under a nonpanicking borrow: key, name, slot count, names,
   tags and integer widths. A separate strong reference to the inner
   object could be copied by ordinary migration, splitting the alias.
   Reject it even if it is held outside the hot roots. Outer Rc clones
   are not additional references to the inner object.
3. In the existing preparation transaction, index only direct hot Rc
   globals selected for retention by the same module-and-name pairing,
   with equal old and new class handle types. Store a borrowed key and
   control-block address only, while the old globals remain alive.
   A live weak observer requires a match; an expired one needs none.
   Indexing does not grant admission or issue diagnostics: the strong
   slot must still pass in normal checked migration order or preparation
   fails as a whole. Never upgrade a weak observer for comparison.

## Limits

A class key change requires a cold load even when the two modules pair.
An opaque interface, an unproved layout, a live observer held only by a
nested or discarded owner, or an independently shared inner object also
requires a cold load. This is not a search for class keys inside arbitrary
handle payload graphs. Arc is not a class carrier. Existing scalar, direct
ordinary enum and bare class migration paths keep their own rules.
