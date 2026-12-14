# Order report

A Wang CLI example using the built-in flags, os, fs, yamlconfig, csvstream, decimal and bigint packages. No database, network or external package is required.

From the repository root in PowerShell 7:

```powershell
wang run examples/order_report -- --help
wang run examples/order_report -- -p examples/order_report/orders.yaml
wang run examples/order_report -- --csv -p examples/order_report/orders.csv
wang run examples/order_report -- --status=paid -o paid.json examples/order_report/orders.yaml
```

The first `--` belongs to `wang run`. In the remaining arguments, use another `--` before a filename beginning with a dash. Paths are relative to the filesystem sandbox root (normally the current directory).

### Input and output

By default, use one [yamlconfig](../../docs/yamlconfig.md) document like [orders.yaml](orders.yaml). The currency is three uppercase letters. Each order has a unique nonempty string ID without surrounding whitespace, a status of `paid` or `refunded`, a quoted nonnegative decimal price with at most two fractional digits, and a positive integer quantity. Quote quantities outside the signed 64-bit range. The example assumes two decimal places, not a currency conversion or rounding policy.

For CSV, pass `--csv` or `-c` explicitly. See [orders.csv](orders.csv). The first logical record must contain exactly `currency,id,status,price,quantity` in that order. Include at least one data row. All rows must have five fields and the same currency. The [csvstream](../../docs/csvstream.md) decoder keeps all fields as strings, including unquoted prices and leading zeroes. A quoted field can contain commas or line breaks. Errors count logical records starting at 1, including the header.

This example reads the whole file before parsing. CSV input is limited to 1,048,576 Unicode scalars, 4,096 per record and 10,000 data records. Use the incremental reader directly for chunked sources. CSV changes only the input: status filtering, duplicate checks, exact totals and JSON output are shared with YAML.

With no filters, the expected totals are **CNY 60.17 paid, 4.20 refunded, 55.97 net**. Repeat `-s STATUS` to include either status without counting an order twice. Filtering never hides invalid rows. The JSON preserves input row order and represents amounts and quantities as strings. Use `-p` for indentation.

By default the report goes to stdout. With `-o PATH`, the app checks for an existing path before an atomic write. This is not an exclusive create: do not use concurrent writers. The parent directory must exist.

Exit codes: 0 for success or help, 2 for invalid arguments, 1 for application-reported input errors or an existing output. Parser and filesystem exceptions use the host runtime's error path. See [the regression cases](tests/report.test.wang). The [CLI regression](../../crates/wang-cli/tests/cli_tools.rs) compares compact JSON, pretty JSON, output files and error exits for the VM, `.wanglib` and native builds. See the [Windows x64 run](../../docs/validation/foundation-69a39d0.md).
