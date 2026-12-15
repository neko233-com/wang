using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using WangEmbed;

internal static class Program
{
    private static void Main(string[] args)
    {
        if (!OperatingSystem.IsWindows() || RuntimeInformation.ProcessArchitecture != Architecture.X64 ||
            args.Length != 1 || !Path.IsPathFullyQualified(args[0]) ||
            !string.Equals(Path.GetFileName(args[0]), "wang_embed.dll", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Expected the absolute path to the matched Windows x64 wang_embed.dll.");

        // No ambient DLL resolution; this fresh test process keeps the matched DLL loaded.
        var library = NativeLibrary.Load(Path.GetFullPath(args[0]));
        NativeLibrary.SetDllImportResolver(typeof(WangEngineInstance).Assembly,
            (name, _, _) => name == "wang_embed" ? library : IntPtr.Zero);

        const string expected = "Wang \u6C49\U0001F98A\u00E9";
        var source = "fn main() -> string { return \"" + expected + "\"; }\n";
        var engine = WangEngineInstance.Create(singleThread: true);
        try
        {
            if (!engine.IsValid)
                throw new InvalidOperationException("Checked create did not publish an engine.");
            var status = engine.Eval(source, out var value);
            if (status != WangStatus.Ok || value.Kind != (int)WangValueKind.Str ||
                value.SLen != (nuint)Encoding.UTF8.GetByteCount(expected) || value.AsString() != expected)
                throw new InvalidOperationException("Checked engine did not return the exact UTF-8 string.");
        }
        finally
        {
            engine.Dispose();
        }
        if (engine.IsValid)
            throw new InvalidOperationException("Disposed engine is still exposed.");
        Console.WriteLine("WANG_DOTNET_CHECKED_INIT_UTF8_DISPOSE_OK");
    }
}
