use wang_core::driver::build_sources;
use wang_core::lexer::{lex, lex_range, StrPart, TokenKind};
use wang_core::{Diagnostic, SourceFile, Span};

fn assert_location(diag: &Diagnostic, source: &str, prefix: &str, escape: &str) {
    let start = prefix.len();
    assert_eq!(diag.span, Some(Span::new(start, start + escape.len())));
    assert_eq!(&source[start..start + escape.len()], escape);
    let json: serde_json::Value = serde_json::from_str(&diag.json_line()).unwrap();
    let line = 1 + prefix.matches('\n').count();
    let column = 1 + prefix
        .rsplit('\n')
        .next()
        .unwrap()
        .trim_start_matches('\u{feff}')
        .chars()
        .count();
    assert_eq!(json["line"], line);
    assert_eq!(json["column"], column);
    assert_eq!(json["end_line"], line);
    assert_eq!(json["end_column"], column + escape.chars().count());
    assert!(diag
        .render()
        .contains(&format!("probe.wang:{line}:{column}")));
}

#[test]
fn each_invalid_escape_points_at_its_consumed_bytes_not_the_literal() {
    for opener in ["\"", "b\""] {
        for (escape, tail, message) in [
            (r"\猫", "!", "unknown escape sequence `\\猫`"),
            (r"\u", "Z", "expected `{` after \\u"),
            (r"\u{41", "", "expected `}` after unicode escape"),
            (r"\u{4", "Z", "expected `}` after unicode escape"),
            (r"\u{}", "", "invalid unicode escape"),
            (r"\u{D800}", "", "invalid unicode escape"),
            (r"\u{110000}", "", "invalid unicode escape"),
            (r"\u{fffffffff}", "", "invalid unicode escape"),
        ] {
            let prefix = format!("\u{feff}{opener}🦀abc\\n");
            let source = format!("{prefix}{escape}{tail}\"");
            let (tokens, errors) = lex(SourceFile::new("probe.wang", &source));
            assert_eq!(errors.len(), 1, "{source}: {errors:?}");
            assert_eq!(errors[0].message, message);
            assert_location(&errors[0], &source, &prefix, escape);
            assert_eq!(
                tokens[0].span,
                Span::new('\u{feff}'.len_utf8(), source.len())
            );
            assert_eq!(tokens[1].kind, TokenKind::Eof);
        }
    }
}

#[test]
fn bounded_eof_does_not_consume_a_character_after_the_escape() {
    for opener in ["\"", "b\""] {
        let lead = "/*前*/\r\n   ";
        let prefix = format!("{lead}{opener}🦀");
        let source = format!("{prefix}\\n\"");
        let end = prefix.len() + 1;
        let (tokens, errors) = lex_range(SourceFile::new("probe.wang", &source), lead.len(), end);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "unterminated escape sequence");
        assert_location(&errors[0], &source, &prefix, "\\");
        assert_eq!(tokens[0].span, Span::new(lead.len(), end));
        assert_eq!(tokens[1].span, Span::new(end, end));
    }
}

#[test]
fn nested_interpolation_reports_multiple_independent_locations_on_the_original_line() {
    for opener in ["\"", "b\""] {
        let prefix = format!("fn main() {{\r\n  Io.Println(\"外{{ {opener}内🦀");
        let next = format!(r"{prefix}\q中");
        let source = format!("{next}\\u{{dfff}}\" }}尾\");\r\n}}");
        let errors = build_sources("probe.wang", &[("probe.wang".into(), source.clone())])
            .expect_err("an erroneous interpolation must not reach code generation");
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert_location(&errors[0], &source, &prefix, r"\q");
        assert_location(&errors[1], &source, &next, r"\u{dfff}");
    }
}

#[test]
fn ordinary_and_byte_escapes_decode_the_same_text_and_raw_strings_are_untouched() {
    let source = r##""\n\t\r\0\\\"\{\}\u{1F980}" b"\n\t\r\0\\\"\{\}\u{1F980}" r"\q\b\u{dfff}""##;
    let (tokens, errors) = lex(SourceFile::new("probe.wang", source));
    assert!(errors.is_empty(), "{errors:?}");
    let decoded = "\n\t\r\0\\\"{}🦀";
    assert_eq!(
        tokens[0].kind,
        TokenKind::Str(vec![StrPart::Text(decoded.into())])
    );
    assert_eq!(tokens[1].kind, TokenKind::BytesLit(decoded.into()));
    assert_eq!(
        tokens[2].kind,
        TokenKind::Str(vec![StrPart::Text(r"\q\b\u{dfff}".into())])
    );
    assert_eq!(tokens[3].kind, TokenKind::Eof);
}

#[test]
fn interpolation_ranges_ignore_inner_comments_raw_strings_and_nested_string_text() {
    for expr in [
        "1 /* } /* { \" */ } */ + 2",
        "1 // } \" { ignored\r\n + 2",
        r##"r#"literal " } { 🦀"#"##,
        r#""inner{ "}" }end""#,
    ] {
        let prefix = "\u{feff}\"前{";
        let source = format!("{prefix}{expr}}}後\"");
        let (tokens, errors) = lex(SourceFile::new("probe.wang", &source));
        assert!(errors.is_empty(), "{source}: {errors:?}");
        assert_eq!(tokens[0].kind, TokenKind::Str(vec![
            StrPart::Text("前".into()),
            StrPart::Expr(expr.into(), Span::new(prefix.len(), prefix.len() + expr.len())),
            StrPart::Text("後".into()),
        ]));
        let program = format!("fn main() {{ let value = {source}; }}");
        // The BOM belongs at the file boundary, not in front of an inner token.
        let program = format!("\u{feff}{}", program.replace('\u{feff}', ""));
        build_sources("probe.wang", &[("probe.wang".into(), program)]).unwrap();
    }
}

#[test]
fn interpolation_range_cannot_close_a_comment_beyond_its_input_window() {
    let lead = "/* 前 */ ";
    let before_end = "\"前{ 1 /* }";
    let source = format!("{lead}{before_end} */ }}尾\"");
    let end = lead.len() + before_end.len();
    let (tokens, errors) =
        lex_range(SourceFile::new("probe.wang", &source), lead.len(), end);
    assert_eq!(tokens[1].span, Span::new(end, end));
    assert_eq!(errors[0].span, Some(Span::new(lead.len(), end)));
    assert_eq!(errors[0].message, "unterminated interpolation expression");
}

#[test]
fn malformed_inner_unicode_escape_does_not_hide_the_interpolation_boundary() {
    let prefix = "fn main() { let value = \"前{ \"内";
    let source = format!(r#"{prefix}\u{{41Z" }}尾"; }}"#);
    let errors = build_sources("probe.wang", &[("probe.wang".into(), source.clone())])
        .expect_err("a malformed Unicode escape must be rejected");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "expected `}` after unicode escape");
    assert_location(&errors[0], &source, prefix, r"\u{41");
}

#[test]
fn malformed_numeric_prefixes_preserve_the_actual_adjacent_literal_token_boundary() {
    for (number, literal) in [
        ("1_", r#"b"{"#),
        ("0x1", r#"r"{"#),
        ("0b1_", r#"r"{"#),
        ("0.1e+2_", r#"b"{"#),
    ] {
        let prefix = "fn main() { let value = \"前{";
        let expr = format!("{number}{literal}\"");
        let source = format!("{prefix}{expr}}}尾\"; }}");
        let errors = build_sources("probe.wang", &[("probe.wang".into(), source.clone())])
            .expect_err("the expression contains adjacent tokens, not valid syntax");
        assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        assert_eq!(errors[0].message, "unexpected tokens after interpolation expression");
        assert_location(&errors[0], &source, &format!("{prefix}{number}"), &expr[number.len()..]);
    }
}
