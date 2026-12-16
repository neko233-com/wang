// Narrow local MSI database reader. It never creates an install session.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

public static class WangMsiEvidenceTablesV1
{
    private const uint NoMoreItems = 259;
    private const int MaxFieldChars = 512;
    private const string TestFault = "WangAcceptanceRollbackFault";

    [DllImport("msi.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern uint MsiOpenDatabaseW(string path, IntPtr mode, out uint database);
    [DllImport("msi.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern uint MsiDatabaseOpenViewW(uint database, string sql, out uint view);
    [DllImport("msi.dll", ExactSpelling = true)]
    private static extern uint MsiViewExecute(uint view, uint parameters);
    [DllImport("msi.dll", ExactSpelling = true)]
    private static extern uint MsiViewFetch(uint view, out uint record);
    [DllImport("msi.dll", ExactSpelling = true)]
    private static extern uint MsiCloseHandle(uint handle);
    [DllImport("msi.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool MsiRecordIsNull(uint record, uint field);
    [DllImport("msi.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern uint MsiRecordGetStringW(uint record, uint field, StringBuilder text, ref uint size);
    [DllImport("msi.dll", ExactSpelling = true)]
    private static extern int MsiRecordGetInteger(uint record, uint field);

    public sealed class FaultRow
    {
        public string Action { get; set; }
        public int Type { get; set; }
        public string Source { get; set; }
        public string Target { get; set; }
    }

    public sealed class PackageRows
    {
        public string Product { get; set; }
        public string Version { get; set; }
        public string Upgrade { get; set; }
        public Dictionary<string, int> Execution { get; } = new Dictionary<string, int>(StringComparer.Ordinal);
        public FaultRow Fault { get; set; }
    }

    private static void RequireSuccess(uint status, string operation)
    {
        if (status != 0)
            throw new InvalidOperationException(operation + " failed (MSI status " + status + ")");
    }

    private static string TextField(uint record, uint field)
    {
        if (MsiRecordIsNull(record, field)) return null;
        var text = new StringBuilder(MaxFieldChars + 1);
        uint size = MaxFieldChars + 1;
        RequireSuccess(MsiRecordGetStringW(record, field, text, ref size), "Read bounded MSI text column");
        if (size > MaxFieldChars || size != text.Length)
            throw new InvalidOperationException("Invalid MSI text column length");
        return text.ToString();
    }

    private static int IntegerField(uint record, uint field)
    {
        int value = MsiRecordGetInteger(record, field);
        if (MsiRecordIsNull(record, field) || value == int.MinValue)
            throw new InvalidOperationException("Missing MSI numeric column");
        return value;
    }

    private static T ReadOne<T>(uint database, string query, Func<uint, T> convert) where T : class
    {
        RequireSuccess(MsiDatabaseOpenViewW(database, query, out var view), "Open MSI SELECT");
        try
        {
            RequireSuccess(MsiViewExecute(view, 0), "Execute read-only MSI SELECT");
            uint result = MsiViewFetch(view, out var record);
            if (result == NoMoreItems) return null;
            RequireSuccess(result, "Read MSI SELECT result");
            T row;
            try { row = convert(record); }
            finally { MsiCloseHandle(record); }
            result = MsiViewFetch(view, out var extra);
            if (result == 0)
            {
                MsiCloseHandle(extra);
                throw new InvalidOperationException("Duplicate selected MSI table row");
            }
            if (result != NoMoreItems) RequireSuccess(result, "Check end of MSI SELECT");
            return row;
        }
        finally { MsiCloseHandle(view); }
    }

    private static void ExactName(uint record, string expected)
    {
        if (!String.Equals(TextField(record, 1), expected, StringComparison.Ordinal))
            throw new InvalidOperationException("Unexpected name in selected MSI row");
    }

    private static string Property(uint db, string name)
    {
        // name is chosen only by Read from three literals below, never by caller input.
        string query = "SELECT `Property`, `Value` FROM `Property` WHERE `Property` = '" + name + "'";
        return ReadOne(db, query, r => { ExactName(r, name); return TextField(r, 2); });
    }

    private static void Sequence(uint db, PackageRows rows, string name)
    {
        // name is chosen only by Read from four fixed action names below.
        string query = "SELECT `Action`, `Sequence` FROM `InstallExecuteSequence` WHERE `Action` = '" + name + "'";
        int[] row = ReadOne(db, query, r => { ExactName(r, name); return new[] { IntegerField(r, 2) }; });
        if (row != null) rows.Execution.Add(name, row[0]);
    }

    public static PackageRows Read(string path)
    {
        // IntPtr.Zero is MSIDBOPEN_READONLY. No install, mutation, commit or transform API is bound.
        RequireSuccess(MsiOpenDatabaseW(path, IntPtr.Zero, out var db), "Open pinned MSI database read-only");
        try
        {
            var rows = new PackageRows
            {
                Product = Property(db, "ProductCode"),
                Version = Property(db, "ProductVersion"),
                Upgrade = Property(db, "UpgradeCode")
            };
            Sequence(db, rows, "InstallInitialize");
            Sequence(db, rows, "RemoveExistingProducts");
            Sequence(db, rows, TestFault);
            Sequence(db, rows, "InstallFinalize");
            // Some ordinary packages omit CustomAction altogether; prove that with the catalog.
            string table = ReadOne(db, "SELECT `Name` FROM `_Tables` WHERE `Name` = 'CustomAction'",
                r => { ExactName(r, "CustomAction"); return "CustomAction"; });
            if (table != null)
            {
                rows.Fault = ReadOne(db, "SELECT `Action`, `Type`, `Source`, `Target` FROM `CustomAction` WHERE `Action` = '"
                    + TestFault + "'", r =>
                    {
                        ExactName(r, TestFault);
                        return new FaultRow
                        {
                            Action = TextField(r, 1), Type = IntegerField(r, 2),
                            Source = TextField(r, 3), Target = TextField(r, 4)
                        };
                    });
            }
            return rows;
        }
        finally { MsiCloseHandle(db); }
    }
}
