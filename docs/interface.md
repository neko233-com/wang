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
- Every declared method must exist on the class with matching parameter and
  return types. Missing or mismatched methods are compile errors.
- A class value is assignable to an interface parameter only when the class
  declares `implements` for that interface.
- Calls through an interface use dynamic dispatch on the runtime class key.
  The interpreter and wang2cpp both dispatch to the concrete class method.
- Interfaces cannot be constructed with `new`; they have no fields.
- A type name cannot be both a class and an interface in the same module.

## Dispatch

The checker records an `InterfaceMethod` resolution carrying the interface key
and method name. At runtime the receiver is a class object whose key identifies
its concrete class; the interpreter forms `<class>::<method>` and invokes it.
wang2cpp emits one dispatch helper per interface method with an `if` chain over
every class in the program that implements the interface.

## Current boundaries

- Interface fields are not supported.
- Generic interfaces and default methods are not implemented.
- Cross-package interfaces work when the interface is `pub` and referenced as
  `alias.Name`; the class still has to declare `implements alias.Name`.
