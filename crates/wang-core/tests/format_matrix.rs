//! Independent golden layouts. Each case checks syntax twice and a fixed point.
use std::path::Path;
use wang_core::formatter::{format_source, validate_syntax};

fn golden(path: &str, input: &str, expected: &str) {
    let check = |text| validate_syntax(Path::new(path), text).unwrap();
    check(input);
    let once = format_source(input);
    assert_eq!(once.text, expected, "input: {input:?}");
    assert_eq!(once.changed, input != expected);
    check(&once.text);
    let twice = format_source(&once.text);
    assert_eq!(twice.text, once.text);
    assert!(!twice.changed);
}

// A trailing statement makes leaked brace/string/comment state observable.
macro_rules! layouts {
    ($module:ident, $stmt:expr) => {
        layouts!($module, $stmt, false);
    };
    ($module:ident, $stmt:expr, $line_comment:expr) => {
        mod $module {
            use super::*;
            const LINE: &str = $stmt;
            #[test]
            fn tabs_lf() {
                // A line beginning within a literal/comment stays byte-exact.
                let suffix = if $line_comment || LINE.contains('\n') { "\t " } else { "" };
                golden("case.wang",
                    &format!("fn main() {{\n\t{LINE}\t \nIo.Println(1);\n}}\n"),
                    &format!("fn main() {{\n    {LINE}{suffix}\n    Io.Println(1);\n}}\n"));
            }
            #[test]
            fn crlf() {
                let line = LINE.replace('\n', "\r\n");
                golden("case.wang",
                    &format!("fn main() {{\r\n{line}\r\n\tIo.Println(1);\r\n}}\r\n"),
                    &format!("fn main() {{\r\n    {line}\r\n    Io.Println(1);\r\n}}\r\n"));
            }
            #[test]
            fn no_final_newline() {
                golden("case.wang",
                    &format!("fn main() {{\n{LINE}\n  }}\t "),
                    &format!("fn main() {{\n    {LINE}\n}}"));
            }
            #[test]
            fn nested_else() {
                golden("case.wang",
                    &format!("fn main() {{\nif (true) {{\n{LINE}\n}} else {{\nIo.Println(1);\n}}\n}}"),
                    &format!("fn main() {{\n    if (true) {{\n        {LINE}\n    }} else {{\n        Io.Println(1);\n    }}\n}}"));
            }
            #[test]
            fn mixed_blank_runs() {
                golden("case.wang",
                    &format!("\n \r\nfn main() {{\n{LINE}\n\t\r\n\n  \nIo.Println(1);\n}}\n\r\n"),
                    &format!("fn main() {{\n    {LINE}\n\r\n    Io.Println(1);\n}}\n"));
            }
            #[test]
            fn test_entry() {
                golden("case.test.wang",
                    &format!("@Test\nfn test_case() {{\n  {LINE}\nAssert(true);\n}}\n"),
                    &format!("@Test\nfn test_case() {{\n    {LINE}\n    Assert(true);\n}}\n"));
            }
            #[test]
            fn script_top_level() {
                golden("case.script.wang",
                    &format!("#!/usr/bin/env -S wang script\n  {LINE}\n  42\n"),
                    &format!("#!/usr/bin/env -S wang script\n{LINE}\n42\n"));
            }
            #[test]
            fn script_inner_block() {
                golden("case.script.wang",
                    &format!("if (true) {{\n{LINE}\n Io.Println(1)\n}}\n"),
                    &format!("if (true) {{\n    {LINE}\n    Io.Println(1)\n}}\n"));
            }
        }
    };
}

layouts!(assignment, "var count: int = 5;");
layouts!(negation, "let x = -7;");
layouts!(scientific, "let x = 1.25e-3;");
layouts!(boolean_chain, "let ok = (3 < 4) && !false;");
layouts!(array, "let xs = [1, 2, 3];");
layouts!(generic_list, "let xs: List<int> = List.New();");
layouts!(nested_call, "Io.Println(Math.Imax(3, Math.Imin(4, 5)));");
layouts!(range_loop, "for i in 0..3 { Io.Println(i); }");
layouts!(inline_loop, "while (false) { break; }");
layouts!(unicode_text, "let x = \"你好 🦀 한글\";");
layouts!(interpolation, "let x = \"score={1 + 2}\";");
layouts!(comment_like_url, "let x = \"https://host/path/*\";");
layouts!(escaped_quote, "let x = \"\\\"/*\";");
layouts!(escaped_backslash, "let x = \"trailing\\\\\";");
layouts!(byte_literal, "let x: bytes = b\"} // { {\";");
layouts!(raw_zero, "let x = r\"{ /* //\";");
layouts!(raw_json, "let x = r#\"{\"a\":\"}\"}\"#;");
layouts!(raw_hash, "let x = r###\"a\"##{ // b\"###;");
layouts!(line_comment, "// } { { /* \"", true);
layouts!(trailing_comment, "Io.Println(4); // } }", true);
layouts!(block_comment, "/* } /* { */ } */ Io.Println(1);");
layouts!(adjacent_comments, "/* { *//* } } */ Io.Println(1);");
layouts!(
    multiline_block,
    "/* { \n   preserved \t\n  } */ Io.Println(2);"
);
layouts!(
    nested_block,
    "/* /* inner */ {\n \t untouched  \n*/ Io.Println(2);"
);
layouts!(multiline_raw, "let x = r#\"a\n  \n\n\n\t {b}  \n end\"#;");
layouts!(multiline_string, "let x = \"one\n   two  \nthree\";");
layouts!(opening_raw_padding, "let x = r#\"before  \t\nend\"#;");
layouts!(opening_string_padding, "let x = \"before\t \nend\";");

#[test]
fn code_after_multiline_close_updates_indent() {
    golden(
        "case.wang",
        "fn main() {\n/* note\n */ if (true) {\nIo.Println(1);\n}\n}\n",
        "fn main() {\n    /* note\n */ if (true) {\n        Io.Println(1);\n    }\n}\n",
    );
}

#[test]
fn closing_brace_after_raw_literal_does_not_indent_next_function() {
    golden(
        "case.wang",
        "fn a() {\nlet x = r#\"a\nb\"#; }\nfn b() {}\n",
        "fn a() {\n    let x = r#\"a\nb\"#; }\nfn b() {}\n",
    );
}

#[test]
fn shebang_is_not_wang_code() {
    golden(
        "sample.script.wang",
        "\u{feff}#!/usr/bin/env -S wang script -- {\r\n  42\r\n",
        "\u{feff}#!/usr/bin/env -S wang script -- {\r\n42\r\n",
    );
}

#[test]
fn multiple_closing_braces() {
    golden(
        "case.wang",
        "fn main() {\nif (true) {\nIo.Println(1);\n  } }\n",
        "fn main() {\n    if (true) {\n        Io.Println(1);\n} }\n",
    );
}

macro_rules! reject {
    ($id:ident, $src:expr) => {
        #[test]
        fn $id() {
            for name in ["bad.wang", "bad.script.wang"] {
                let msg = validate_syntax(Path::new(name), $src).expect_err($src);
                assert!(msg.contains(name), "{msg}");
            }
        }
    };
}
reject!(missing_name, "fn () {}");
reject!(missing_value, "fn f() { let x = ; }");
reject!(bad_argument, "fn f() { Io.Println(,); }");
reject!(bad_return, "fn f() { return 1 + ; }");
reject!(open_string, "fn f() { let x = \"oops; }");
reject!(open_raw, "fn f() { let x = r##\"bad\"#; }");
reject!(open_comment, "/* /* */");
reject!(open_array, "fn f() { let x = [1, 2; }");
reject!(open_block, "fn f() {");
reject!(bad_annotation, "@() fn f() {}");
reject!(unnamed_class, "class { }");
reject!(missing_import, "import ;");
reject!(missing_expr, "fn f() { if () {} }");
reject!(missing_type, "fn f(x: ) {}");
reject!(dangling_plus, "fn f() { 3 + }");
reject!(invalid_byte, "fn f() { let x = b\"\\q\"; }");

// These are single lexer tokens, even when the embedded expression has
// quotes of its own. Exercise every existing file, block and EOL layout.
layouts!(
    interpolated_multiline_raw,
    "let x = \"{r#\"甲  \n  乙\"#}\";"
);
layouts!(
    interpolated_multiline_normal,
    "let x = \"outer={\"inner={1 + 2}  \n  text\"}\";"
);
layouts!(
    raw_hash_and_comment_edges,
    "let x = \"{/* {} */ r###\"a\"##\" //  \n\n\n\t/* { } */  \"###}\"; // \""
);
layouts!(
    byte_literal_with_delimiters,
    "let x = b\"{ /*  \n  } // \\\"  \n   end\";"
);

#[test]
fn nested_interpolation_preserves_actual_output_across_two_formats() {
    use wang_core::{driver::build_sources, BufferHost, Vm};

    fn output(source: &str) -> String {
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        vm.host().take_out()
    }

    for eol in ["\n", "\r\n"] {
        let lines = [
            "Io.Println(\"{r#\"甲  \n  乙\"#}\");",
            "Io.Println(\"\\{ok\\}={\"n={1 + 2}  \n  end\"}\");",
            "Io.Println(\"{ /* {} */ \"q=\\\"  \n  s=\\\\\" }\");",
        ];
        let bad = lines.join("\n");
        let good = lines.join("\n    ");
        let input = format!("fn main() {{\n{bad}\n}}\n").replace('\n', eol);
        let expected = format!("fn main() {{\n    {good}\n}}\n").replace('\n', eol);
        let stdout = format!("甲  {eol}  乙\n{{ok}}=n=3  {eol}  end\nq=\"  {eol}  s=\\\n");
        let once = format_source(&input);
        assert!(once.changed);
        assert_eq!(once.text, expected);
        let twice = format_source(&once.text);
        assert!(!twice.changed);
        assert_eq!(twice.text, expected);
        for text in [&input, &once.text, &twice.text] {
            assert_eq!(output(text), stdout);
        }
    }
}

#[test]
fn close_then_code_and_a_second_literal_keep_real_brace_depth() {
    let head = "Io.Println(\"{r#\"甲  \r\n  乙\"#}\"); if (true) { /* { */";
    let tail = "Io.Println(\"{\"\u{feff}  \n  x\"}\"); } // {";
    golden(
        "case.wang",
        &format!("fn main() {{\n{head}\n{tail}\nIo.Println(4);  \n}}\n"),
        &format!("fn main() {{\n    {head}\n        {tail}\n    Io.Println(4);\n}}\n"),
    );
}

#[test]
fn script_prefix_and_multiline_comment_cannot_steal_literal_spans() {
    let prefix = "\u{feff}#!/usr/bin/env -S wang script -- r#\"{\r\n";
    let comment = "/* \"\r\n  /* { */ } \" */";
    let statement = "let x = \"{r##\"   \r\n  \u{feff}中\"##}\";";
    golden(
        "case.script.wang",
        &format!("{prefix}  {comment}\r\n\t{statement}\r\n 42\r\n"),
        &format!("{prefix}{comment}\r\n{statement}\r\n42\r\n"),
    );
}

#[test]
fn malformed_literal_recovery_does_not_rewrite_editor_buffer() {
    for broken in [
        "fn main() {\nIo.Println(\"{r#\"甲  \r\n  乙",
        "fn main() {\nlet b = b\"\\q  \n  x\";\n}\n",
        "fn main() {\nlet s = r###\"  \n  x\"##;\n}\n",
    ] {
        assert!(validate_syntax(Path::new("bad.wang"), broken).is_err());
        let result = format_source(broken);
        assert!(!result.changed);
        assert_eq!(result.text, broken);
    }
}

#[test]
fn exact_comment_tail_survives_lf_crlf_and_no_final_eol_without_freezing_code() {
    for eol in ["\n", "\r\n"] {
        let input = [
            "fn main() {",
            "\tif (true) { // UTF-8 🦀 \t",
            "while (false) { break; }  \t",
            "Io.Println(\"http://example\");  \t",
            "} // } ignored \t ",
            "} // EOF 終  \t",
        ].join(eol);
        let expected = [
            "fn main() {",
            "    if (true) { // UTF-8 🦀 \t",
            "        while (false) { break; }",
            "        Io.Println(\"http://example\");",
            "    } // } ignored \t ",
            "} // EOF 終  \t",
        ].join(eol);
        golden("case.wang", &input, &expected);
    }
}

#[test]
fn unclosed_quote_free_nested_comment_preserves_a_partial_buffer() {
    let text = "fn main() {\n\tIo.Println(1);  \n/* outer /* inner */  \n  }";
    assert!(validate_syntax(Path::new("bad.wang"), text).is_err());
    let result = format_source(text);
    assert!(!result.changed);
    assert_eq!(result.text, text);
}
