## Compatibility boundary

Keep the `WANGLIB\x01` magic and `wanglib/1` JSON envelope. The ABI, not the
producer string, package release, target, or module permission list, selects
compatibility. A compiler has **one** archive ABI, even for code that does not
mention async. There is no source scan and no runtime override. The default
writer emits precisely the old header shape. An old reader already requires
ABI 2; a new JSON property alone could not enforce this.

The ordinary writer, provenance writer and provenance verifier already use
the shared ABI constant. File, memory, bundled VM, embed, native plugin and
watch consumers converge on the decoder. Decode the JSON header first;
check the ABI before the target, links, Wang parser, checker and installation.
Do not retry under other semantics. Same-ABI input must still pass the existing
target, source, type and permission checks. ABI is a compatibility tag, not
authentication. A deliberately relabelled source package is untrusted input.

## Limits and rollback

The typed build is isolated. There is no dual-read policy, published ABI 3
promise, hot migration of running tasks, or change to the host C ABI. To
return to the baseline, use the default toolchain and rebuild packages from
compatible source; do not edit their tags.
