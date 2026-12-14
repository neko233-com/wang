#requires -Version 7.4
param([Parameter(Mandatory)][string]$Wang)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$Wang=(Resolve-Path $Wang).Path
function Expect($Actual,$Expected) {
    if (($Actual -join '|') -cne $Expected) { throw "Expected '$Expected', got '$Actual'" }
}
Expect (& $Wang script -e '6 * 7') '42'
Expect ('  你好 🐾 ' | & $Wang script --input -e 'input.Trim()') '你好 🐾'
Expect (@('one','二') | & $Wang script --each -e '"{lineNo}:{line}"') '1:one|2:二'
Expect ('{"x.y":42}' | & $Wang script --each "$PSScriptRoot/json-field.script.wang" -- x.y) '42'
Expect ('let n = 6','n * 7' | & $Wang script -) '42'
Expect (& $Wang script --check --input -e 'Io.Println(input)') ''
Expect (& $Wang script -e 'args[0]' -- 'path with spaces/脚本') 'path with spaces/脚本'
'7 script checks passed'
