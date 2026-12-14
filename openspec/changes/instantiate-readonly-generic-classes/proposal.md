## Why

An erased Holder<T> could pass a concrete int32 through a bool return
context in the VM. A direct float64 getter worked in VM but was refused
by native lowering as <generic>. Fix actual class and getter identity.

## What changes

- Admit a one-parameter readonly-field template in synchronous local
  direct constructors, with an optional one-return getter.
- Give each qualified class and concrete scalar/string type one private
  checked class and getter. Do not construct the source as an erased object.
- Reject uncertified shapes or escapes, and migrate the intro and bootstrap
  fixtures to the proved shape. No parser or runtime storage ABI change.

## Capabilities

Modified: type-system-generics. General class generics still partial.
