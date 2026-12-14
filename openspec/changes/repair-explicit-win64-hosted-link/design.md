## Design

The non-cross Windows hosted linker already compiles the runtime/type objects with the selected MSVC installation. Compile the unchanged synchronization source with that same helper, key its object by source and target, and pass the object plus the SDK-selected Winsock import library to MSVC. A missing compiler or SDK is a build error, not an invitation to switch backend. POSIX, cross-target and default PE paths remain unchanged.
