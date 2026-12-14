## Design

The standalone cooked Windows GUI EXE uses the same native shell, resources, keyboard mapping and checked Wang VM regardless of renderer. For `-CookedPlayer -D3D12`, run the original HLSL emitter with the installed x64 FXC and embed DXBC under the original resource numbers. Compile and use the original `BeD3D12` and `BePresentation` wrappers unchanged. The renderer selects local feature-level 12_0 hardware and rejects software/remote adapters.

An occluded hidden surface need not yield a successful swap; verify the original GPU readback independently through changed pixels and full reset. No WGL fallback, device-loss injection, visible input, MSI or D3D12/WGL equivalence claim. BES1 remains separate because it depends on the legacy value graph, reflection, aliases, schema and profile, not just scalar fields.
