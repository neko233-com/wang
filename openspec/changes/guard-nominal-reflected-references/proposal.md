## Why

The VM's reflected write resolves the receiver's exact declaration and
slot permissions, but a late-bound input can still substitute a nonobject
or unrelated object for a typed class or interface reference field.

## What Changes

Check the actual non-null reference and its nominal declaration or declared
interface relationship before the VM stores it. Keep the ordinary Win64
checked receiver and literal-field path; refuse a nominal slot on its
unproved fallback. Do not add nullable syntax, default references,
generic erasure, native dynamic reflection, or any ABI representation.
