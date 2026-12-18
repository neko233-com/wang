# Dot-sourced by compile.ps1. Feed the same runtime arguments to the interpreter
# and native execution instead of relying on a compile-time JSON constant.
function Test-JsonInput {
    $source = 'selfhost/gates/fixtures/json_input/Main.wang'
    Capture "$log-json-link" @($wang,'build',$source,'-o',"$prefix/json-input")
    $exe = "$prefix/json-input/Main$ext"
    foreach ($params in @(
        @{args=@('{"x":["\u4e2d\ud83d\ude42",null],"z":1}','x[1]')}
        @{args=@('{"inner":{"b":3,"z":null}}','inner.b')}
        @{args=@('{"k":"a\u0000\b\f\u001f"}','missing.child')}
        @{args=@('{"a":[1,2]}','a.0')}
    )) {
        Capture "$log-json-ref" (@($wang,'run',$source,'--') + $params.args)
        Capture "$log-json-native" (@($exe) + $params.args)
        EqualBytes "$log-json-ref" "$log-json-native"
    }
    $invalid = @('1e-', 'true false', '[1,]', '"\ud800"', '"\udfff"', '"\uZZZZ"', '"\c"', '01', ('['*128+'0'+']'*128))
    foreach ($inputText in $invalid) {
        Capture "$log-json-invalid" @($exe,$inputText) 'runtime error:'
        Capture "$log-json-invalid-vm" @($wang,'run',$source,'--',$inputText) 'invalid json'
    }
    Capture "$log-json-range" @($exe,'[1]','[1]') 'json array index out of bounds'
    Capture "$log-json-parent" @($exe,'true','key') 'json path parent is not an object'
    "PASS JSON escapes, control bytes, nested removal and $($invalid.Count) malformed inputs (VM/Cranelift)"
}
