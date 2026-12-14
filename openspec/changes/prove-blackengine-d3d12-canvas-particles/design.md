## Design

The existing sprite test already chooses the stock D3D12 renderer and supports the real production Canvas emitter through the existing Embed API. In the combined mode, use the original shader emitter with both stock switches, retaining the current scene and particle DXBC slots 305–308. Keep the original D3D12 Canvas PSO, instance submission, hazards, fence/readback and recovery shell unchanged. The host uses the existing validated 7-scalar Canvas rows and the renderer's existing 8-scalar input packet.

Readback remains hidden, uses the same pinned game background and requires the independently documented production hashes, color/anchor checks and unchanged background after an empty overlay. World, injected device loss, visible presentation and non-default burst-count performance are outside scope.
