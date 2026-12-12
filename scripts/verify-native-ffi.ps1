#requires -Version 7.5
param([string]$Wang = "$PSScriptRoot/../target/debug/wang.exe")
$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Windows x64 only' }
$w = (Get-Item -LiteralPath $Wang).FullName
$root = [IO.Directory]::CreateDirectory("$PSScriptRoot/../target/ffi-check/$([guid]::NewGuid().ToString('N'))").FullName
function Check-Fixture([string]$Name, [string]$Source, [string]$Reject, [switch]$CompileError, [switch]$Compare) {
    $dir = [IO.Directory]::CreateDirectory("$root/$Name").FullName
    $file = "$dir/$Name.wang"
    [IO.File]::WriteAllText($file,$Source)
    & $w build-bin $file --backend native --no-plugins -o $dir >"$dir/build.txt" 2>&1
    $exe = "$dir/$Name.exe"
    if ($CompileError) {
        if (!$LASTEXITCODE -or (Test-Path -LiteralPath $exe) -or (Get-Content "$dir/build.txt" -Raw) -notmatch $Reject) {
            throw "Missing compile rejection: $dir"
        }
        return
    }
    if ($LASTEXITCODE) { Get-Content "$dir/build.txt"; throw "Cannot build $Name" }
    & $exe >"$dir/native.txt" 2>"$dir/error.txt"
    $exitCode = $LASTEXITCODE
    if ($Reject) {
        if ($exitCode -ne 1 -or !(Select-String -Path "$dir/error.txt","$dir/native.txt" -Pattern $Reject -Quiet)) {
            throw "Unexpected failure mode $exitCode for $Name in $dir"
        }
    } elseif ($exitCode) { Get-Content "$dir/error.txt"; throw "$Name failed: $exitCode" }
    if ($Compare) {
        & $w run $file >"$dir/interpreter.txt" 2>"$dir/interpreter-error.txt"
        if ($LASTEXITCODE -ne $exitCode -or
            (Get-FileHash "$dir/interpreter.txt").Hash -cne (Get-FileHash "$dir/native.txt").Hash -or
            (Get-FileHash "$dir/interpreter-error.txt").Hash -cne (Get-FileHash "$dir/error.txt").Hash) {
            throw "Mismatch in $dir"
        }
    }
}
Check-Fixture widths 'extern "kernel32.dll" {
    fn lstrlenA(text: ptr) -> int32;
    fn GetCurrentProcessId() -> uint32;
}
fn main() {
    let kernel = "kernel32" + ".dll";
    let s = Ptr.ToCstr("engine probe");
    let f = Ptr.Resolve(kernel, "lstrlenA");
    let len = Ptr.CallI32(f, s);
    AssertEq(len, 12);
    AssertEq(lstrlenA(s), 12);
    Assert(GetCurrentProcessId() > 0);
    let dst = Ptr.Alloc(16);
    Ptr.CallVoid(Ptr.Resolve(kernel, "RtlMoveMemory"), dst, s, 13);
    AssertEq(Ptr.ReadCstr(dst), "engine probe");
    let mod = Ptr.CallPtr(Ptr.Resolve(kernel, "GetModuleHandleA"), Ptr.Null());
    Assert(!Ptr.IsNull(mod));
    Assert(Ptr.CallI64(Ptr.Resolve(kernel, "GetTickCount64")) > 0);
    Io.Println(Ptr.ReadCstr(dst));
    Ptr.Free(dst);
    Ptr.Free(s);
}' -Compare
Check-Fixture floats 'extern "msvcrt.dll" {
    fn sqrt(x: float64) -> float64;
    fn ldexp(x: float64, e: int32) -> float64;
}
fn main() {
    AssertEq(sqrt(9.0), 3.0);
    AssertEq(ldexp(1.5, 3), 12.0);
    AssertEq(Ptr.CallF64(Ptr.Resolve("msvcrt.dll", "sqrt"), 16.0), 4.0);
}'
Check-Fixture nullcall 'fn main() { Ptr.CallVoid(Ptr.Null()); }' 'null function pointer'
Check-Fixture nullread 'fn main() { Ptr.LoadI32(Ptr.Null()); }' 'null pointer dereference'
Check-Fixture shortbuf 'fn main() { Ptr.StoreI64(Ptr.Alloc(4), 10); }' 'access out of bounds'
Check-Fixture doublefree 'fn main() { let p = Ptr.Alloc(4); Ptr.Free(p); Ptr.Free(p); }' 'not owned'
Check-Fixture zerobuf 'fn main() { Ptr.Alloc(0); }' 'positive integer'
Check-Fixture symbol 'fn main() { Ptr.Resolve("kernel32.dll","WangMissingSymbol"); }' 'WangMissingSymbol'
Check-Fixture unbound 'extern fn native_add(a: int) -> int; fn main() { Io.Println(native_add(1)); }' 'native_add.*not bound' -CompileError
Check-Fixture wrongslot 'fn main() { Ptr.StorePtr(Ptr.Alloc(8), "wrong"); }' 'cannot store' -CompileError
"PASS native Windows ABI, integer/pointer output parity, float ABI, eight negative cases: $root"
