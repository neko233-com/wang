using System;
using System.IO;
using System.Runtime.InteropServices;
using WangEmbed;

internal static class Program
{
    private static void Main(string[] args)
    {
        if (args.Length != 5)
            throw new ArgumentException("Expected an absolute DLL path followed by v1, v2, incompatible and provisional archive paths.");

        // Use the exact DLL from the checked build, never one found via PATH.
        IntPtr library = NativeLibrary.Load(Path.GetFullPath(args[0]));
        NativeLibrary.SetDllImportResolver(typeof(WangEngineInstance).Assembly,
            (name, _, _) => name == "wang_embed" ? library : IntPtr.Zero);
        byte[] v1 = File.ReadAllBytes(args[1]);
        byte[] v2 = File.ReadAllBytes(args[2]);
        byte[] incompatible = File.ReadAllBytes(args[3]);
        byte[] provisional = File.ReadAllBytes(args[4]);

        using var engine = WangEngineInstance.Create();
        int calls = 0;
        long published = 0;
        Status(engine.RegisterHostFn("publish_host", (_, arguments, count, result) =>
        {
            if (count != 1)
                return (int)WangStatus.Runtime;
            var value = Marshal.PtrToStructure<WangValue>(arguments);
            if (value.Kind != (int)WangValueKind.Int)
                return (int)WangStatus.Runtime;
            calls++;
            published = value.AsInt;
            Marshal.StructureToPtr(value, result, false);
            return (int)WangStatus.Ok;
        }), WangStatus.Ok, "register host callback");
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

        // Each call is serialized on this owner thread. An owned token is
        // held across calls, never a borrowed pointer or a suspended SDK call.
        var oldChild = RetainPayload(engine);
        WangValueHandle newChild = default;
        try
        {
            ExpectPayload(engine, oldChild, 117);
            Status(engine.HotReload(provisional), WangStatus.Runtime, "reject provisional host callback");
            Number(engine, "version", 1);
            Number(engine, "current", 11);
            ExpectPayload(engine, oldChild, 117);
            if (calls != 0 || published != 0)
                throw new InvalidOperationException($"Rejected candidate published to the .NET host: {calls} call(s), value {published}.");

            Status(engine.HotReload(v2), WangStatus.Ok, "hot reload v2");
            Number(engine, "version", 2);
            Number(engine, "bump", 12);
            newChild = RetainPayload(engine);
            ExpectPayload(engine, newChild, 229);
            ExpectPayload(engine, oldChild, 117);

            var retired = oldChild;
            Status(engine.Release(oldChild), WangStatus.Ok, "release retained v1 token");
            oldChild = default;
            Status(engine.GetIndex(retired, 0, out _), WangStatus.StaleHandle, "read released v1 token");
            ExpectPayload(engine, newChild, 229);
            Number(engine, "version", 2);
            Status(engine.Release(newChild), WangStatus.Ok, "release retained v2 token");
            newChild = default;
        }
        finally
        {
            if (newChild.Id != 0) _ = engine.Release(newChild);
            if (oldChild.Id != 0) _ = engine.Release(oldChild);
        }

        Status(engine.HotReload(incompatible), WangStatus.Runtime, "reject incompatible hot reload");
        Number(engine, "version", 2);
        Number(engine, "bump", 13);
        Number(engine, "bump", 14);
        Number(engine, "publish", 14);
        if (calls != 1 || published != 14)
            throw new InvalidOperationException($"Committed entry did not publish exactly once: {calls} call(s), value {published}.");

        Status(engine.LoadBytecode(v2), WangStatus.Ok, "cold load v2 in the same engine");
        Number(engine, "version", 2);
        Number(engine, "bump", 101);

        Console.WriteLine("Wang .NET host: rollback kept v1 at 11; hot v2 12 -> 14; callback 0 -> 1 (14) only after commit; cold reset -> 101");
        Console.WriteLine("WANG_DOTNET_HOT_RELOAD_RETAINED_TOKEN_OK");
    }

    private static WangValueHandle RetainPayload(WangEngineInstance engine)
    {
        Status(engine.Call(null, "payload", Array.Empty<WangValue>(), out var result), WangStatus.Ok, "create payload");
        var outer = new WangValueHandle(engine.ResultHandle);
        if (outer.Id == 0 || result.Kind != (int)WangValueKind.Array)
            throw new InvalidOperationException("The payload did not publish an owned list handle.");

        try
        {
            Status(engine.RetainIndex(outer, 0, out var child), WangStatus.Ok, "retain child payload");
            if (child.Id == 0 || child.Id == outer.Id)
                throw new InvalidOperationException("The retained child did not have an independent token.");
            return child;
        }
        finally
        {
            Status(engine.Release(outer), WangStatus.Ok, "release parent payload");
        }
    }

    private static void ExpectPayload(WangEngineInstance engine, WangValueHandle child, long expected)
    {
        Status(engine.GetIndex(child, 0, out var result), WangStatus.Ok, "read retained payload");
        if (result.Kind != (int)WangValueKind.Int || result.AsInt != expected)
            throw new InvalidOperationException($"Expected retained payload {expected}.");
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
