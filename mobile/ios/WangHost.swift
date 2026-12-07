import Foundation

/// Swift wrapper over the static `libwang_host.a` C ABI. Link the archive for
/// arm64 device and arm64-simulator; archives are loaded only from the app
/// bundle or an app-managed container.
public final class WangHost {
    public static let abiVersion: UInt32 = wang_host_abi_version()

    public static func run(_ archivePath: String) -> Int32 {
        guard abiVersion == 1 else { return 127 }
        return archivePath.withCString { wang_host_run($0) }
    }

    public static func runWatch(_ archivePath: String) -> Int32 {
        guard abiVersion == 1 else { return 127 }
        return archivePath.withCString { wang_host_run_watch($0) }
    }
}
