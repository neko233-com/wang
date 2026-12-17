## Why

A declared workspace can contain nested packages. A plain test-directory walk can include tests from other owners, while a checked entry can also reflect annotations declared by its imports. Agents and CI need an explicit selector with a predictable scheduled case set, not another advisory label.

## What changes

Add one opt-in local VM member selector over the existing explicit workspace declaration. Share its checked entry cases between discovery and execution. Keep existing test routes and affected planning unchanged. Do not infer a test skip policy or isolate side effects of permitted code.
