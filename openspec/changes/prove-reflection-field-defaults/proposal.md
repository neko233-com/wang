## Why

Reflect.New can create a class with a void value in a nominally non-null member. The checker currently accepts subsequent field traversal. VM reports a void field read while the default Win64 native program can silently produce a zero.

## What Changes

Use one checked default-construction plan so Reflect.New provides a real value for every field. Reject a known class requiring explicit initialization at its name argument. When a VM class name is dynamic, check the selected class before constructing. Ordinary explicit construction and existing metadata identity are unchanged.

## Capabilities

### Modified Capabilities

- `annotations-reflection`: reflected constructor initialization proof.

## Impact

Checker builtin arm, typed reflection construction helper, VM builtin and native default object construction. No native runtime C, dependency, external repository, archive-format or declaration-identity changes.
