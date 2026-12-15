using System;
using System.IO;
using System.Runtime.InteropServices;
using WangEmbed;

internal static class Program
{
    private static void Main(string[] args)
    {
        if (!OperatingSystem.IsWindows() || RuntimeInformation.ProcessArchitecture != Architecture.X64 ||
            args.Length != 1 || !Path.IsPathFullyQualified(args[0]) ||
            !string.Equals(Path.GetFileName(args[0]), "wang_embed.dll", StringComparison.OrdinalIgnoreCase))
            throw new ArgumentException("Expected the absolute path to the matched Windows x64 wang_embed.dll.");

        var library = NativeLibrary.Load(Path.GetFullPath(args[0]));
        NativeLibrary.SetDllImportResolver(typeof(WangEngineInstance).Assembly,
            (name, _, _) => name == "wang_embed" ? library : IntPtr.Zero);

        var engine = WangEngineInstance.Create(singleThread: true);
        WangValueHandle party = default, hero = default, bag = default, alias = default;
        try
        {
            const string source = @"
class Hero { bag: List<int>; }
fn party() -> List<Hero> {
    let items: List<int> = List.New();
    items.Push(21);
    let heroes: List<Hero> = List.New();
    heroes.Push(new Hero { bag: items });
    return heroes;
}";
            Check(engine.Eval(source, out _), "load");
            Check(engine.Call(null, "party", Array.Empty<WangValue>(), out var result), "party");
            party = new WangValueHandle(engine.ResultHandle);
            if (party.Id == 0 || result.Kind != (int)WangValueKind.Array)
                throw new InvalidOperationException("The party call did not publish a list handle.");

            Check(engine.GetIndex(party, 0, out var view), "inspect hero");
            if (view.Kind != (int)WangValueKind.Obj || engine.ResultHandle != party.Id)
                throw new InvalidOperationException("The ordinary getter did not preserve the result handle.");

            Check(engine.RetainIndex(party, 0, out hero), "retain hero");
            Check(engine.RetainKey(hero, "bag", out bag), "retain bag");
            Check(engine.RetainKey(hero, "bag", out alias), "retain bag alias");
            if (hero.Id == 0 || bag.Id == 0 || alias.Id == 0 || bag.Id == alias.Id ||
                engine.ResultHandle != party.Id)
                throw new InvalidOperationException("Retaining did not produce distinct independently owned handles.");

            Release(engine, ref party);
            Release(engine, ref hero);
            Expect(engine, bag, 21);
            Check(engine.SetIndex(bag, 0, WangValue.FromInt(37)), "mutate retained bag");
            Expect(engine, alias, 37);
            Release(engine, ref bag);
            Expect(engine, alias, 37);
            Release(engine, ref alias);
        }
        finally
        {
            try
            {
                if (alias.Id != 0) _ = engine.Release(alias);
                if (bag.Id != 0) _ = engine.Release(bag);
                if (hero.Id != 0) _ = engine.Release(hero);
                if (party.Id != 0) _ = engine.Release(party);
            }
            finally
            {
                engine.Dispose();
            }
        }
        Console.WriteLine("WANG_DOTNET_NESTED_RETAIN_PARENT_RELEASE_OK");
    }

    private static void Check(WangStatus status, string step)
    {
        if (status != WangStatus.Ok)
            throw new InvalidOperationException($"{step}: expected Ok, got {status}.");
    }

    private static void Release(WangEngineInstance engine, ref WangValueHandle handle)
    {
        Check(engine.Release(handle), "release owned handle");
        handle = default;
    }

    private static void Expect(WangEngineInstance engine, WangValueHandle handle, long expected)
    {
        Check(engine.GetIndex(handle, 0, out var value), "read retained child");
        if (value.Kind != (int)WangValueKind.Int || value.AsInt != expected)
            throw new InvalidOperationException($"Expected retained child value {expected}.");
    }
}
