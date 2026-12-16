# Interfaces

Wang interfaces describe a contract that classes satisfy with `implements`.
They are nominal: declaration is explicit, not Go-style structural typing.

```wang
interface Shape {
    fn area() -> float64;
    fn name() -> string;
}

class Circle implements Shape {
    radius: float64;

    fn area() -> float64 {
        return 3.14159 * self.radius * self.radius;
    }

    fn name() -> string {
        return "circle";
    }
}

fn describe(shape: Shape) -> string {
    return "{shape.name()}:{shape.area()}";
}
```

## Rules

- Interface methods are declarations only; a body is rejected.
- `implements` accepts one or more comma-separated interface names, including
  `module.Interface` for cross-module contracts.
  Cross-module targets must be public, and an exact interface can appear
  only once even when two import aliases refer to its declaring module.
- Every declared method must have a concrete synchronous Wang implementation
  on the class. Resolved parameters (in order, including modes) and result
  types must match exactly; parameter names need not match. `any` matches
  only `any`, and normal call or FFI coercions do not adapt implementations.
- Missing, extern, bodyless and unmaterialized generic implementations are
  compile errors. Interface signatures do not admit `async`, method type
  parameters or nondefault parameter modes.
- A class value is assignable to an interface parameter only when the class
  declares `implements` for that interface.
- Calls through an interface use dynamic dispatch on the runtime class key.
  The interpreter dispatches to the concrete class method.
- Interfaces cannot be constructed with `new`; they have no fields.
- A type name cannot be both a class and an interface in the same module.

## Dispatch

The checker records an `InterfaceMethod` resolution carrying the interface key
and method name. At runtime the receiver is a class object whose key identifies
its concrete class; the interpreter forms `<class>::<method>` and invokes it.

## Current boundaries

- Interface fields are not supported.
- Generic interfaces and default methods are not implemented.
- Cross-package interfaces work when the interface is `pub` and referenced as
  `alias.Name`; the class still has to declare `implements alias.Name`.
