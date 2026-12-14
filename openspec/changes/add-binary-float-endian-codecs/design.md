## Module and policy

Imports are checked as complete modules; adding even a never-called Math reference to `binary` would reject existing raw clients restricted from Math. A separate optional `binary_float` package imports `binary` and deliberately references checked Math bitcasts. A raw client continues to import only `binary`.

## Numeric bits and bounds

Each wrapper delegates one fixed eight-byte operation to the appropriate raw uint64 reader or writer and applies the existing Math bitcast. Bounds checks happen before any raw window mutation. Writes do not resize a buffer, allocate a frame or touch outside the window. Numeric NaNs become the standard positive quiet value; preserve arbitrary raw payloads using the integer API instead. No host format decoder, string parsing or endian assumption is introduced.
