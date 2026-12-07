// WangEmbed.cs — C# P/Invoke wrapper for the wang-embed C ABI.
//
// Target: .NET 6+ / Unity 2021+ (both C# 9-compatible). No third-party
// dependencies. The native library is produced by:
//
//     cargo build -p wang-embed --release
//
// Outputs per platform:
//   Windows  x86_64 / ARM64 : wang_embed.dll
//   Linux    x86_64 / ARM64  : libwang_embed.so
//   macOS    arm64 / x86_64 : libwang_embed.dylib (staticlib libwang_embed.a also built)
//
// Keep this file in sync with examples/embed/wang_embed.h and
// crates/wang-embed/src/abi.rs.

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace WangEmbed
{
    public enum WangStatus : int
    {
        Ok = 0,
        Null = 1,
        Invalid = 2,
        Compile = 3,
        Runtime = 4,
        NoFunction = 5,
        UnsupportedValue = 6,
        Blocking = 7,
        Unknown = 8,
    }

    public enum WangValueKind : int
    {
        Void = 0,
        Bool = 1,
        Int = 2,
        UInt = 3,
        Float = 4,
        Str = 5,
        Array = 6,
        Obj = 7,
        Unsupported = 8,
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct WangValue
    {
        public int Kind;
        public long I;
        public ulong U;
        public double F;
        public IntPtr S;
        public nuint SLen;

        public static WangValue Void => new WangValue { Kind = (int)WangValueKind.Void };
        public static WangValue FromInt(long v) =>
            new WangValue { Kind = (int)WangValueKind.Int, I = v };
        public static WangValue FromUInt(ulong v) =>
            new WangValue { Kind = (int)WangValueKind.UInt, U = v };
        public static WangValue FromFloat(double v) =>
            new WangValue { Kind = (int)WangValueKind.Float, F = v };
        public static WangValue FromBool(bool v) =>
            new WangValue { Kind = (int)WangValueKind.Bool, I = v ? 1 : 0 };

        // Input strings: the native side copies the bytes during the call, but
        // the unmanaged pointer must stay valid until the call returns. Free
        // the slot with FreeStrInput after the call.
        public static WangValue FromStr(string? v)
        {
            if (v == null) return Void;
            var bytes = System.Text.Encoding.UTF8.GetBytes(v);
            var ptr = Marshal.StringToHGlobalUTF8(v);
            return new WangValue
            {
                Kind = (int)WangValueKind.Str,
                S = ptr,
                SLen = (nuint)bytes.Length,
            };
        }

        public static void FreeStrInput(ref WangValue value)
        {
            if (value.S == IntPtr.Zero) return;
            Marshal.FreeHGlobal(value.S);
            value.S = IntPtr.Zero;
            value.SLen = 0;
        }

        public long AsInt => I;

        public string? AsString()
        {
            if (Kind != (int)WangValueKind.Str || S == IntPtr.Zero) return null;
            var len = (int)SLen;
            var bytes = new byte[len];
            Marshal.Copy(S, bytes, 0, len);
            return System.Text.Encoding.UTF8.GetString(bytes);
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct WangError
    {
        public int Code;
        public IntPtr Module;
        public nuint ModuleLen;
        public IntPtr Path;
        public nuint PathLen;
        public IntPtr Message;
        public nuint MessageLen;
    }

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int WangHostFnDelegate(
        IntPtr user, IntPtr args, nuint argc, IntPtr outValue);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate void WangErrorCbDelegate(IntPtr user, IntPtr error);

    [StructLayout(LayoutKind.Sequential)]
    public struct WangConfig
    {
        public IntPtr SandboxRoot;
        public nuint SandboxRootLen;
        public IntPtr AllowedModules;
        public nuint AllowedCount;
        public int SingleThread;
        public WangErrorCbDelegate ErrorCb;
        public IntPtr ErrorUser;
    }

    internal static class Native
    {
        // Unity resolves the platform-specific library by plugin settings;
        // on desktop Mono/IL2CPP the base name without prefix/suffix works.
        private const string Lib = "wang_embed";

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern uint wang_embed_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr wang_embed_init(ref WangConfig cfg);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void wang_embed_shutdown(IntPtr engine);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int wang_embed_eval(
            IntPtr engine, IntPtr src, nuint srcLen, ref WangValue outValue);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int wang_embed_load_bytecode(IntPtr engine, IntPtr buf, nuint len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int wang_embed_call(
            IntPtr engine,
            IntPtr module, nuint moduleLen,
            IntPtr func, nuint funcLen,
            IntPtr args, nuint argc,
            ref WangValue outValue);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int wang_embed_register_host_fn(
            IntPtr engine, IntPtr name, nuint nameLen,
            WangHostFnDelegate fn, IntPtr user);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern int wang_embed_hot_reload(IntPtr engine, IntPtr buf, nuint len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        public static extern void wang_embed_set_error_cb(
            IntPtr engine, WangErrorCbDelegate cb, IntPtr user);
    }

    /// <summary>
    /// One isolated interpreter instance. Wrap in a C# class and dispose on
    /// engine teardown. Instances are not thread-safe; call from one thread.
    /// </summary>
    public sealed class WangEngineInstance : IDisposable
    {
        private IntPtr _handle;
        private bool _disposed;

        // Keep managed delegates alive so the native side never calls a freed
        // trampoline.
        private readonly List<Delegate> _keptDelegates = new();

        public IntPtr Handle => _handle;
        public bool IsValid => _handle != IntPtr.Zero;

        public static uint AbiVersion => Native.wang_embed_abi_version();

        public static WangEngineInstance Create(bool singleThread = false)
        {
            var cfg = new WangConfig { SingleThread = singleThread ? 1 : 0 };
            var handle = Native.wang_embed_init(ref cfg);
            if (handle == IntPtr.Zero)
                throw new InvalidOperationException("wang_embed_init returned null");
            return new WangEngineInstance(handle);
        }

        private WangEngineInstance(IntPtr handle) => _handle = handle;

        public WangStatus Eval(string source, out WangValue result)
        {
            result = WangValue.Void;
            if (!IsValid) return WangStatus.Null;
            var bytes = System.Text.Encoding.UTF8.GetBytes(source);
            var ptr = Marshal.AllocHGlobal(bytes.Length);
            try
            {
                Marshal.Copy(bytes, 0, ptr, bytes.Length);
                return (WangStatus)Native.wang_embed_eval(_handle, ptr, (nuint)bytes.Length, ref result);
            }
            finally
            {
                Marshal.FreeHGlobal(ptr);
            }
        }

        public WangStatus LoadBytecode(byte[] archive)
        {
            if (!IsValid) return WangStatus.Null;
            var ptr = Marshal.AllocHGlobal(archive.Length);
            try
            {
                Marshal.Copy(archive, 0, ptr, archive.Length);
                return (WangStatus)Native.wang_embed_load_bytecode(_handle, ptr, (nuint)archive.Length);
            }
            finally
            {
                Marshal.FreeHGlobal(ptr);
            }
        }

        public WangStatus Call(string? module, string func, WangValue[] args, out WangValue result)
        {
            result = WangValue.Void;
            if (!IsValid) return WangStatus.Null;

            IntPtr argsPtr = IntPtr.Zero;
            if (args.Length > 0)
            {
                var size = Marshal.SizeOf<WangValue>();
                argsPtr = Marshal.AllocHGlobal(size * args.Length);
                for (var i = 0; i < args.Length; i++)
                    Marshal.StructureToPtr(args[i], argsPtr + size * i, false);
            }

            var funcBytes = System.Text.Encoding.UTF8.GetBytes(func);
            var funcPtr = Marshal.AllocHGlobal(funcBytes.Length);
            Marshal.Copy(funcBytes, 0, funcPtr, funcBytes.Length);

            IntPtr modulePtr = IntPtr.Zero;
            nuint moduleLen = 0;
            if (!string.IsNullOrEmpty(module))
            {
                var moduleBytes = System.Text.Encoding.UTF8.GetBytes(module);
                modulePtr = Marshal.AllocHGlobal(moduleBytes.Length);
                Marshal.Copy(moduleBytes, 0, modulePtr, moduleBytes.Length);
                moduleLen = (nuint)moduleBytes.Length;
            }

            try
            {
                return (WangStatus)Native.wang_embed_call(
                    _handle, modulePtr, moduleLen,
                    funcPtr, (nuint)funcBytes.Length,
                    argsPtr, (nuint)args.Length, ref result);
            }
            finally
            {
                if (argsPtr != IntPtr.Zero) Marshal.FreeHGlobal(argsPtr);
                Marshal.FreeHGlobal(funcPtr);
                if (modulePtr != IntPtr.Zero) Marshal.FreeHGlobal(modulePtr);
            }
        }

        public WangStatus RegisterHostFn(string name, WangHostFnDelegate fn)
        {
            if (!IsValid) return WangStatus.Null;
            _keptDelegates.Add(fn);
            var nameBytes = System.Text.Encoding.UTF8.GetBytes(name);
            var namePtr = Marshal.AllocHGlobal(nameBytes.Length);
            try
            {
                Marshal.Copy(nameBytes, 0, namePtr, nameBytes.Length);
                return (WangStatus)Native.wang_embed_register_host_fn(
                    _handle, namePtr, (nuint)nameBytes.Length, fn, IntPtr.Zero);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
            }
        }

        public WangStatus HotReload(byte[] archive) => LoadBytecode(archive);

        public void SetErrorCallback(WangErrorCbDelegate cb)
        {
            if (!IsValid) return;
            if (cb != null) _keptDelegates.Add(cb);
            Native.wang_embed_set_error_cb(_handle, cb, IntPtr.Zero);
        }

        public void Dispose()
        {
            if (_disposed) return;
            if (_handle != IntPtr.Zero)
            {
                Native.wang_embed_shutdown(_handle);
                _handle = IntPtr.Zero;
            }
            _keptDelegates.Clear();
            _disposed = true;
        }
    }
}
