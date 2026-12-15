# Independent Windows C smoke (pending)

`tests/embed-checked-package-ceiling.c` uses the public v1 header and dynamically
links the candidate's actual Windows x64 `wang_embed.dll` through its matching
`wang_embed.dll.lib` (not the static `wang_embed.lib` or `wang_host.dll`).
Use one exact candidate and bind its library, import library, header, and
compiler artifact/dependency record to the same source before running. Verify
the C executable imports `wang_embed.dll` and stage only that verified DLL next
to the executable in private scratch. Build and run only after explicit
approval; use a short, pre-enrolled owned Windows Job for each process.

The closed ordinary source imports `minstd` under an alias with exactly one
checked host grant. Its registered scalar callback echoes the `step(1)` result
48271. The caller changes `saved` from 11 to 12 on that same engine. The attempted
replacement uses a valid `flags` import with no grant. It must return
`WANG_ERR_COMPILE`, emit exactly one copied ceiling diagnostic naming `flags`,
leave all result fields untouched, and keep the callback count unchanged. The
original program still returns `saved == 12` and can call its original C callback
again without reloading. The refused candidate has no I/O or host callback, and
its functions must not run. The engine is shut down once.

Expected exit is 0, stderr empty, and stdout exactly the following single line
with the Windows C text-stream CRLF:

```text
embed package ceiling: minstd=48271; flags refused; state=12; callbacks=2
```

This is a source-eval C/DLL smoke, not the cold archive or hot archive lifecycle
test. It does not prove arbitrary pointer validity, host callback permission
policy, native plugin admission, general sandboxing, or compatibility on other
platforms. No build or runtime result is recorded here yet.
