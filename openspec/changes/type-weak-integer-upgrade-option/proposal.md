## Why

The stable checker allowed an expired `Weak<int64>.Upgrade()` to initialize a non-optional `rc<int64>`. Both the VM and actual Windows native execution still observed an empty value there and through a typed Rc parameter. The caller must distinguish successful retention from absence at the type boundary rather than reading a nullable strong signature.

## What changes

- `Weak<int64>.Upgrade()` produces the genuine owned `Option<rc<int64>>` without an additional heap object. Upgrade on other Weak payloads reports an unsupported checked error.
- Match checks typed Some and None. A Some binding retains the same original cell as a local Rc for exactly its needed lifetime. It never grants Arc transport authority.
- Migrate every tracked supported caller to match or pass the checked Option. There is no raw-void fallback.

## Impact

This intentionally changes source that expected a bare Rc, including old source archives when rechecked. No public ABI, C runtime layout or numeric Option/Result encoding changes. No general reference Optional, pointer/FFI conversion, dynamic transport, or mutable storage is introduced.
