## Why

An ordinary generic returning the wrong type parameter can currently
type-check. In the reproduced example, a local declared bool prints 2718.

## What changes

Move the bare-generic-return free-function family to qualified, checked
instances. Migrate the introductory example and explicit container/field
uses in the older bootstrap fixture. No standard-library function uses
this family in the audited tree.

## Capabilities

Modified: type-system-generics. Generic classes, non-slot-returning
ordinary functions, constraints, and general recursion stay outside
this slice.
