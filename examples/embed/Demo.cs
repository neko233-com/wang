// Demo.cs — minimal host-mirror example for the wang-embed C ABI.
//
// This does not require Unity. Compile against WangEmbed.cs with any C# 9+
// compiler (dotnet run, `csc`, or an editor). The native library must be
// reachable on the platform library path:
//
//     cargo build -p wang-embed --release
//
// then copy target/release/wang_embed.dll (Windows) / libwang_embed.so
// (Linux) / libwang_embed.dylib (macOS) next to the executable.

using System;
using System.Runtime.InteropServices;
using WangEmbed;

internal static class Demo
{
    private static void Main()
    {
        Console.WriteLine($"wang-embed ABI version: {WangEngineInstance.AbiVersion}");

        using var engine = WangEngineInstance.Create(singleThread: false);

        // 1. Load a script with a plain function.
        var status = engine.Eval(
            "fn add(a: int64, b: int64) -> int64 { return a + b; }",
            out _);
        Check(status, "eval add");

        status = engine.Call(
            null, "add",
            new[] { WangValue.FromInt(20), WangValue.FromInt(22) },
            out var sum);
        Check(status, "call add");
        Console.WriteLine($"add(20, 22) = {sum.AsInt}");

        // 2. Bind a native callback to a Wang `extern fn` declaration.
        engine.RegisterHostFn("host_mul", HostMul);

        status = engine.Eval(
            "extern fn host_mul(a: int64, b: int64) -> int64;\n" +
            "fn square(x: int64) -> int64 { return host_mul(x, x); }",
            out _);
        Check(status, "eval extern");

        status = engine.Call(
            null, "square",
            new[] { WangValue.FromInt(6) },
            out var squared);
        Check(status, "call square");
        Console.WriteLine($"square(6) = {squared.AsInt}");
    }

    // Native trampoline: receives ABI values, decodes them, writes the result.
    private static int HostMul(IntPtr user, IntPtr args, nuint argc, IntPtr outValue)
    {
        var size = Marshal.SizeOf<WangValue>();
        var a = Marshal.PtrToStructure<WangValue>(args);
        var b = Marshal.PtrToStructure<WangValue>(args + size);
        var result = WangValue.FromInt(a.AsInt * b.AsInt);
        Marshal.StructureToPtr(result, outValue, false);
        return (int)WangStatus.Ok;
    }

    private static void Check(WangStatus status, string step)
    {
        if (status != WangStatus.Ok)
            throw new InvalidOperationException($"{step} failed: {status}");
    }
}
