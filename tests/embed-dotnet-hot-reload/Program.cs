using System;
using System.IO;
using System.Runtime.InteropServices;
using WangEmbed;

internal static class Program
{
    private static void Main(string[] args)
    {
        if (args.Length != 4)
            throw new ArgumentException("Expected an absolute DLL path followed by v1, v2 and incompatible archive paths.");

        // Use the exact DLL from the checked build, never one found via PATH.
        IntPtr library = NativeLibrary.Load(Path.GetFullPath(args[0]));
        NativeLibrary.SetDllImportResolver(typeof(WangEngineInstance).Assembly,
            (name, _, _) => name == "wang_embed" ? library : IntPtr.Zero);
        byte[] v1 = File.ReadAllBytes(args[1]);
        byte[] v2 = File.ReadAllBytes(args[2]);
        byte[] incompatible = File.ReadAllBytes(args[3]);

        using var engine = WangEngineInstance.Create();
        Status(engine.LoadBytecode(v1), WangStatus.Ok, "load v1");
        Number(engine, "version", 1);
        Number(engine, "bump", 11);
        const string text = "Wang 王";
        var input = WangValue.FromStr(text);
        try
        {
            Status(engine.Call(null, "echo", new[] { input }, out var echo), WangStatus.Ok, "echo UTF-8");
            if (echo.AsString() != text)
                throw new InvalidOperationException("UTF-8 input was not preserved.");
        }
        finally
        {
            WangValue.FreeStrInput(ref input);
        }

        Status(engine.HotReload(v2), WangStatus.Ok, "hot reload v2");
        Number(engine, "version", 2);
        Number(engine, "bump", 12);

        Status(engine.HotReload(incompatible), WangStatus.Runtime, "reject incompatible hot reload");
        Number(engine, "version", 2);
        Number(engine, "bump", 13);

        Status(engine.LoadBytecode(v2), WangStatus.Ok, "cold load v2 in the same engine");
        Number(engine, "version", 2);
        Number(engine, "bump", 101);

        Console.WriteLine("Wang .NET host: hot 11 -> 12, rejected candidate kept v2 -> 13, cold load reset -> 101");
    }

    private static void Status(WangStatus actual, WangStatus expected, string step)
    {
        if (actual != expected)
            throw new InvalidOperationException($"{step}: expected {expected}, got {actual}.");
    }

    private static void Number(WangEngineInstance engine, string func, long expected)
    {
        Status(engine.Call(null, func, Array.Empty<WangValue>(), out var result), WangStatus.Ok, func);
        if (result.Kind != (int)WangValueKind.Int || result.AsInt != expected)
            throw new InvalidOperationException($"{func}: expected int {expected}, got kind {result.Kind}, value {result.AsInt}.");
    }
}
