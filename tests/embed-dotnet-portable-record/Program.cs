using System;
using System.IO;
using System.Runtime.InteropServices;
using WangEmbed;

internal static class Program
{
    private const string Schema = "save.profile";
    private const string Fields =
        "@WangRecord(id=\"save.profile\",version=1) class Profile {" +
        " @WangField(id=3) label:string; @WangField(id=1) hp:int32; @WangField(id=2) active:bool; }\n";

    private static void Main(string[] args)
    {
        if (!OperatingSystem.IsWindows() || RuntimeInformation.ProcessArchitecture != Architecture.X64 ||
            args.Length != 1 || !Path.IsPathFullyQualified(args[0]) ||
            !string.Equals(Path.GetFileName(args[0]), "wang_embed.dll", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Expected the absolute path to the matched Windows x64 wang_embed.dll.");

        var library = NativeLibrary.Load(Path.GetFullPath(args[0]));
        NativeLibrary.SetDllImportResolver(typeof(WangEngineInstance).Assembly,
            (name, _, _) => name == "wang_embed" ? library : IntPtr.Zero);

        byte[] checkpoint;
        using (var writer = WangEngineInstance.Create(singleThread: true))
        {
            Check(writer.Eval(Fields +
                "var saved:Profile = new Profile {label:\"writer initial\",hp:11,active:false};\n" +
                "fn checkpoint() { saved = new Profile {label:\"\u732b\\0!\",hp:41,active:true}; }\n", out _), "load writer");
            Check(writer.Call(null, "checkpoint", Array.Empty<WangValue>(), out _), "update writer state");
            Check(writer.ExportRecord(null, "saved", out checkpoint), "export caller-owned record");
        }
        if (checkpoint.Length < 5 || checkpoint[0] != (byte)'W' || checkpoint[1] != (byte)'N' ||
            checkpoint[2] != (byte)'G' || checkpoint[3] != (byte)'R' || checkpoint[4] != 1)
            throw new InvalidOperationException("Expected portable WNGR1 bytes after the writer was disposed.");

        using (var reader = WangEngineInstance.Create(singleThread: true))
        {
            Check(reader.Eval(Fields +
                "var saved:Profile = new Profile {label:\"reader initial\",hp:87,active:false};\n" +
                "fn currentHp() -> int32 { return saved.hp; }\n" +
                "fn currentActive() -> bool { return saved.active; }\n" +
                "fn currentLabel() -> string { return saved.label; }\n", out _), "load fresh reader");
            WangValueHandle detached = default;
            try
            {
                Check(reader.ImportRecord(Schema, checkpoint, out detached), "import detached record");
                if (detached.Id == 0)
                    throw new InvalidOperationException("Successful record import did not return an owned handle.");
                Check(reader.GetKey(detached, "hp", out var hp), "detached health");
                ExpectInt(hp, 41);
                Check(reader.GetKey(detached, "active", out var active), "detached active");
                ExpectBool(active, true);
                Check(reader.GetKey(detached, "label", out var label), "detached label");
                ExpectText(label, "\u732b\0!");

                // Successful import creates a detached value, not a replacement global.
                Check(reader.Call(null, "currentHp", Array.Empty<WangValue>(), out hp), "reader health");
                ExpectInt(hp, 87);
                Check(reader.Call(null, "currentActive", Array.Empty<WangValue>(), out active), "reader active");
                ExpectBool(active, false);
                Check(reader.Call(null, "currentLabel", Array.Empty<WangValue>(), out label), "reader label");
                ExpectText(label, "reader initial");

                Check(reader.Release(detached), "release detached record");
                detached = default;
            }
            finally
            {
                if (detached.Id != 0) _ = reader.Release(detached);
            }
        }
        Console.WriteLine("WANG_DOTNET_PORTABLE_RECORD_SAVE_RESUME_OK");
    }

    private static void Check(WangStatus status, string step)
    {
        if (status != WangStatus.Ok)
            throw new InvalidOperationException($"{step}: expected Ok, got {status}.");
    }

    private static void ExpectInt(WangValue value, long expected)
    {
        if (value.Kind != (int)WangValueKind.Int || value.AsInt != expected)
            throw new InvalidOperationException($"Expected int {expected}.");
    }

    private static void ExpectBool(WangValue value, bool expected)
    {
        if (value.Kind != (int)WangValueKind.Bool || value.I != (expected ? 1L : 0L))
            throw new InvalidOperationException($"Expected bool {expected}.");
    }

    private static void ExpectText(WangValue value, string expected)
    {
        if (value.Kind != (int)WangValueKind.Str || value.AsString() != expected)
            throw new InvalidOperationException("Record or reader UTF-8 text differs.");
    }
}
