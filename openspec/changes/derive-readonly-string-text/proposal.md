## Why

Cold native backend classes often hold immutable names or labels together with scalar fields. Text derives currently require a handwritten method for those classes.

## What Changes

- Admit direct readonly string fields in generated `@ToString(type = text)` on already eligible Win64 native Server classes.
- Preserve exact handwritten precedence, readonly scope and the existing exclusions for JSON string fields and unsupported routes.

## Capabilities

- Modified: `annotations-reflection`.
