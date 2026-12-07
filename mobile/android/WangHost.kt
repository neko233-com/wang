package com.neko233.wang

/**
 * Thin JNI bridge over `libwang_host.so`. The host app owns the `.wanglib`
 * files, signature/hash checks, and the dedicated VM thread. The bridge never
 * touches the Android UI thread.
 */
object WangHost {
    init {
        System.loadLibrary("wang_host")
    }

    @JvmStatic external fun wangHostRun(archivePath: String): Int
    @JvmStatic external fun wangHostRunWatch(archivePath: String): Int
    @JvmStatic external fun wangHostAbiVersion(): Int

    fun run(archivePath: String): Int {
        check(wangHostAbiVersion() == 1) { "wang host ABI mismatch" }
        return wangHostRun(archivePath)
    }

    fun runWatch(archivePath: String): Int {
        check(wangHostAbiVersion() == 1) { "wang host ABI mismatch" }
        return wangHostRunWatch(archivePath)
    }
}
