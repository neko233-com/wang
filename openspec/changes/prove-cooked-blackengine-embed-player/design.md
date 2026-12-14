## Design

The Wang-owned scratch runner uses BlackEngine's canonical default gameplay graph, official scene and texture cooking and paired validation, using the exact current Wang CLI and pinned Demo3D. Resources are linked in the independent Win64 GUI EXE. It loads only its PE RCDATA, not project source, loose assets or a cache. Use the actual generated keyboard table and existing hardware WGL adapter. Win32 messages go only to the test window (not global simulation or desktop), and fixed-input frames use the real project archive and shader. The bounded loop exits on failed input, resource validation or GPU readback.

The production Windows build, host, legacy code-reload DLL and snapshot loader still require consumer migration. This test owns only Wang-side scratch preparation and the opt-in test/guide.
