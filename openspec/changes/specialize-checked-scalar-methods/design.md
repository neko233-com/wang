## Decisions

The method body is checked with the existing implicit receiver and fresh
expression IDs. Its concrete signature keeps the existing class-handle ABI
followed by scalar args and result; the existing checked UserMethod path
evaluates the receiver precisely once. The identity reuses the complete
qualified nominal class/method declaration and the scalar type vector.
Private native names encode that full checked identity. Reuse the existing
64-instance, template depth and statement bounds.

Reject marked methods on generic classes and classes with interfaces,
retained self, unproven fields or calls, and task or indirect entry.
A known bool self field may be read for branching; no other receiver use is
introduced. Reflection and stable source symbols still omit every clone.
