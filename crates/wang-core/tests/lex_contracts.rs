//! The scanner reports UTF-8 byte ranges; editor diagnostics use character columns.
use std::collections::BTreeSet;

use wang_core::{
    driver::build_sources,
    lexer::{lex, TokenKind, TokenKind::*},
    parser::parse_file,
    Diagnostic, SourceFile, Span,
};

macro_rules! cases {
    ($($case:ident => ($literal:literal, $expected:expr)),+ $(,)?) => {$(
        #[test]
        fn $case() {
            let prefix = "// 前一行\r\n/*猫🦀*/ ";
            let source = SourceFile::new("probe.wang", format!("{prefix}{} // end", $literal));
            let (tokens, errors) = lex(source.clone());
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(tokens.len(), 2);
            let span = Span::new(prefix.len(), prefix.len() + $literal.len());
            assert_eq!(tokens[0].kind, $expected);
            assert_eq!(tokens[0].span, span);
            assert_eq!(tokens[1].kind, Eof);
            assert_eq!(tokens[1].span, Span::new(source.text.len(),source.text.len()));

            let diagnostic = Diagnostic::error_code(Some(source),span,"E_TEST",$literal).with_note("提示");
            let data: serde_json::Value = serde_json::from_str(&diagnostic.json_line()).unwrap();
            assert_eq!(data["line"],2);
            assert_eq!(data["column"],8);
            assert_eq!(data["end_line"],2);
            assert_eq!(data["end_column"],8+$literal.chars().count());
            assert_eq!(data["code"],"E_TEST");
            assert_eq!(data["message"],$literal);
            assert_eq!(data["notes"][0],"提示");
        }
    )+};
}

macro_rules! keyword_cases {
    ($($case:ident => ($word:literal, $kind:ident)),+ $(,)?) => {
        const KEYWORDS: &[(&str, TokenKind)] = &[$(($word, $kind)),+];
        cases! { $($case => ($word, $kind)),+ }
    };
}

keyword_cases! {
    token_fn => ("fn", Fn),
    token_struct => ("struct", Struct),
    token_class => ("class", Class),
    token_enum => ("enum", Enum),
    token_interface => ("interface", Interface),
    token_implements => ("implements", Implements),
    token_wang => ("wang", Wang),
    token_async => ("async", Async),
    token_await => ("await", Await),
    token_import => ("import", Import),
    token_as => ("as", As),
    token_pub => ("pub", Pub),
    token_readonly => ("readonly", Readonly),
    token_extern => ("extern", Extern),
    token_let => ("let", Let),
    token_val => ("val", Let),
    token_var => ("var", Var),
    token_hot => ("hot", Hot),
    token_if => ("if", If),
    token_else => ("else", Else),
    token_while => ("while", While),
    token_for => ("for", For),
    token_in => ("in", In),
    token_break => ("break", Break),
    token_continue => ("continue", Continue),
    token_return => ("return", Return),
    token_true => ("true", True),
    token_false => ("false", False),
    token_new => ("new", New),
}

cases! {
    token_at => ("@", At),
    token_lparen => ("(", LParen),
    token_rparen => (")", RParen),
    token_lbrace => ("{", LBrace),
    token_rbrace => ("}", RBrace),
    token_lbracket => ("[", LBracket),
    token_rbracket => ("]", RBracket),
    token_comma => (",", Comma),
    token_colon => (":", Colon),
    token_semi => (";", Semi),
    token_dot => (".", Dot),
    token_dotdot => ("..", DotDot),
    token_arrow => ("->", Arrow),
    token_plus => ("+", Plus),
    token_minus => ("-", Minus),
    token_star => ("*", Star),
    token_slash => ("/", Slash),
    token_percent => ("%", Percent),
    token_eq => ("=", Eq),
    token_eqeq => ("==", EqEq),
    token_bang => ("!", Bang),
    token_bangeq => ("!=", BangEq),
    token_lt => ("<", Lt),
    token_lteq => ("<=", LtEq),
    token_gt => (">", Gt),
    token_gteq => (">=", GtEq),
    token_ampamp => ("&&", AmpAmp),
    token_pipepipe => ("||", PipePipe),
    token_pluseq => ("+=", PlusEq),
    token_minuseq => ("-=", MinusEq),
    token_stareq => ("*=", StarEq),
    token_slasheq => ("/=", SlashEq),
    token_percenteq => ("%=", PercentEq),
    keyword_prefix => ("async_2", Ident("async_2".into())),
    keyword_suffix => ("_false", Ident("_false".into())),
    keyword_case => ("Class", Ident("Class".into())),
    large_int => ("9223372036854775807", Int(i64::MAX)),
    zero => ("0", Int(0)),
    fraction => ("10.25", Float(wang_core::ast::FloatLiteral::new(10.25, 10.25))),
    bytes_unicode => ("b\"猫🦀\"",BytesLit("猫🦀".into())),
    bytes_escape => ("b\"\\n\\t\"",BytesLit("\n\t".into())),
}

const SHORT_NUMBERS: &[(&str, &str)] = &[
    ("i8", "int8"),
    ("i16", "int16"),
    ("i32", "int32"),
    ("i64", "int64"),
    ("u8", "uint8"),
    ("u16", "uint16"),
    ("u32", "uint32"),
    ("u64", "uint64"),
    ("f32", "float32"),
    ("f64", "float64"),
];

#[test]
fn every_reserved_spelling_rejects_a_binding_but_not_identifier_neighbors() {
    for (word, kind) in KEYWORDS {
        let text = format!("fn main() {{ let {word} = 1; }}");
        let start = text.find("let ").unwrap() + "let ".len();
        let span = Span::new(start, start + word.len());
        let (_, errors) = parse_file(SourceFile::new("probe.wang", text));
        let first = errors.first().expect("reserved binding must fail");
        let name = if *word == "val" { "let" } else { word };
        assert_eq!(first.span, Some(span), "{word}: {errors:?}");
        assert_eq!(first.message, format!("expected variable name, found `{name}`"));
        assert_eq!(kind.describe(), format!("`{name}`"));

        for neighbor in [
            word.to_ascii_uppercase(), format!("{word}_next"), format!("_{word}"),
            format!("{word}猫2"),
        ] {
            let (tokens, errors) = lex(SourceFile::new("probe.wang", neighbor.clone()));
            assert!(errors.is_empty(), "{neighbor}: {errors:?}");
            assert_eq!(tokens[0].kind, Ident(neighbor));
            assert_eq!(tokens[1].kind, Eof);
        }
    }
}

#[test]
fn contextual_words_and_numeric_short_spellings_are_not_keywords() {
    let names = ["go", "func", "match", "self", "nil", "null", "impl", "trait", "switch",
                 "take", "inout"];
    for name in names.into_iter().chain(SHORT_NUMBERS.iter().map(|&(short, _)| short)) {
        let (tokens, errors) = lex(SourceFile::new("probe.wang", name));
        assert!(errors.is_empty(), "{name}: {errors:?}");
        assert_eq!(tokens[0].kind, Ident(name.into()));
        assert_eq!(tokens[0].span, Span::new(0, name.len()));
        assert_eq!(tokens[1].kind, Eof);
    }
}

#[test]
fn all_ten_unbound_short_numeric_types_report_their_full_spelling() {
    for (short, full) in SHORT_NUMBERS {
        let text = format!("fn main() {{ let value: {short} = 1; }}");
        let start = text.find(short).unwrap();
        let diagnostics = build_sources("probe.wang", &[("probe.wang".into(), text)])
            .expect_err("short spelling is not a builtin type");
        let expected = format!("unknown type `{short}`; use the full name `{full}`");
        let diagnostic = diagnostics.iter().find(|d| d.message == expected)
            .unwrap_or_else(|| panic!("{short}: {diagnostics:?}"));
        assert_eq!(diagnostic.span, Some(Span::new(start, start + short.len())));
    }
}

#[test]
fn both_active_documents_match_the_full_reserved_spelling_table() {
    let expected: BTreeSet<_> = KEYWORDS.iter().map(|(word, _)| *word).collect();
    assert_eq!(expected.len(), KEYWORDS.len());
    let spec = include_str!("../../../openspec/specs/language-core/spec.md");
    let r3 = spec.split_once("### Requirement: R3-lex-keywords").unwrap().1;
    let fenced = r3.split_once("\n```\n").unwrap().1
        .split_once("\n```").unwrap().0;
    let spec_words: Vec<_> = fenced.split_whitespace().collect();
    assert_eq!(spec_words.len(), expected.len());
    assert_eq!(spec_words.into_iter().collect::<BTreeSet<_>>(), expected);

    let reference = include_str!("../../../docs/language-reference.md");
    let section = reference.split_once("## 3. 关键字表").unwrap().1
        .split_once("## 4. ").unwrap().0;
    assert!(section.contains(&format!("**{}**", expected.len())));
    let table: Vec<_> = section.lines()
        .filter_map(|row| row.strip_prefix("| `")?.split_once("` |").map(|(word, _)| word))
        .collect();
    assert_eq!(table.len(), expected.len());
    assert_eq!(table.into_iter().collect::<BTreeSet<_>>(), expected);
}

#[test]
fn unexpected_scalar_recovers_later_declarations_and_diagnostics() {
    let text = "\u{feff}fn 先() {}\r\n/*前*/ 🦀\r\nfn 后() {}\r\nfn tail() { let if = 1; }\r\n";
    let file = SourceFile::new("probe.wang", text);
    let (tokens, lex_errors) = lex(file.clone());
    let crab = text.find('🦀').unwrap();
    let span = Span::new(crab, crab + '🦀'.len_utf8());
    assert_eq!(lex_errors.len(), 1);
    assert_eq!(lex_errors[0].code.as_deref(), Some("E_LEX_CHARACTER"));
    assert_eq!(lex_errors[0].span, Some(span));
    let json: serde_json::Value = serde_json::from_str(&lex_errors[0].json_line()).unwrap();
    assert_eq!(json["code"], "E_LEX_CHARACTER");
    assert_eq!(json["line"], 2);
    assert_eq!(json["column"], 7);
    assert_eq!(json["end_line"], 2);
    assert_eq!(json["end_column"], 8);
    assert_eq!(tokens.iter().filter(|token| token.kind == Eof).count(), 1);
    assert_eq!(tokens.last().unwrap().span, Span::new(text.len(), text.len()));

    let (module, diagnostics) = parse_file(file);
    for name in ["先", "后"] {
        assert!(module.items.iter().any(|item|
            matches!(item, wang_core::ast::Item::Fn(function) if function.name == name)));
    }
    let keyword = text.find("if =").unwrap();
    assert!(diagnostics.iter().any(|error|
        error.span == Some(Span::new(keyword, keyword + 2))
        && error.message == "expected variable name, found `if`"));
}

#[test]
fn invalid_interpolation_scalar_is_not_a_trailing_expression_boundary() {
    let text = "fn main() { let word = \"前{1🦀 2}\"; }\nfn 后() {}";
    let (module, diagnostics) = parse_file(SourceFile::new("probe.wang", text));
    let crab = text.find('🦀').unwrap();
    let trailing = text.find("2}").unwrap();
    assert!(diagnostics.iter().any(|error|
        error.code.as_deref() == Some("E_LEX_CHARACTER")
        && error.span == Some(Span::new(crab, crab + '🦀'.len_utf8()))));
    assert!(diagnostics.iter().any(|error|
        error.message == "unexpected tokens after interpolation expression"
        && error.span == Some(Span::new(trailing, trailing + 1))));
    assert!(module.items.iter().any(|item|
        matches!(item, wang_core::ast::Item::Fn(function) if function.name == "后")));
}

#[test]
fn lexical_recovery_does_not_fuse_tokens_or_admit_bad_sources() {
    let (tokens, errors) = lex(SourceFile::new("probe.wang", "林🦀木2"));
    assert_eq!(tokens.len(), 3);
    assert_eq!(tokens[0].kind, Ident("林".into()));
    assert_eq!(tokens[1].kind, Ident("木2".into()));
    assert_eq!(tokens[2].kind, Eof);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code.as_deref(), Some("E_LEX_CHARACTER"));

    let healthy = "fn main() -> int32 { let 猫2: int32 = 42; let 字 = \"🦀\"; return 猫2; }";
    assert!(build_sources("probe.wang", &[("probe.wang".into(), healthy.into())]).is_ok());
    let invalid = healthy.replace("let 猫2", "🦀 let 猫2");
    let errors = build_sources("probe.wang", &[("probe.wang".into(), invalid)])
        .expect_err("lexical recovery must not permit compilation of invalid source");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code.as_deref(), Some("E_LEX_CHARACTER"));
}

#[test]
fn on_disk_recovered_imports_do_not_open_file_or_path_package() {
    use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
    use wang_core::{driver::build_project, loader, manifest::Project};

    const ENTRY: &str = "import \"leaf.wang\" as local;\n\
        import sentinel_dep as pkg;\n\
        fn main() -> int32 { return local.value() + pkg.value(); }\n";

    struct OwnedFixture(PathBuf);
    impl Drop for OwnedFixture {
        fn drop(&mut self) {
            for leaf in ["wang.toml", "main.wang", "leaf.wang", "dep/wang.toml", "dep/value.wang"] {
                let _ = fs::remove_file(self.0.join(leaf));
            }
            let _ = fs::remove_dir(self.0.join("dep"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("wang-lex-imports-{}-{time}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let fixture = OwnedFixture(root);
    let root = &fixture.0;
    let entry = root.join("main.wang");
    fs::create_dir(root.join("dep")).unwrap();
    fs::write(root.join("wang.toml"), "[package]\nname = 'lex-import'\nentry = 'main.wang'\n\
        [dependencies]\nsentinel_dep = { path = './dep' }\n").unwrap();
    fs::write(root.join("dep/wang.toml"), "[package]\nname = 'sentinel_dep'\nentry = 'value.wang'\n").unwrap();
    fs::write(root.join("leaf.wang"), "☃").unwrap();
    fs::write(root.join("dep/value.wang"), "⚑").unwrap();
    fs::write(&entry, format!("🦀\n{ENTRY}")).unwrap();
    let project = Project::discover(root).unwrap();

    // Ordinary (not a local-only mock) and cached disk loaders share this fence.
    let mut cache = loader::ParseCache::default();
    for result in [loader::load(&project, None), loader::load_cached(&project, None, &mut cache)] {
        let errors = result.err().expect("recovered but invalid root source must fail");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_deref(), Some("E_LEX_CHARACTER"));
        assert_eq!(errors[0].span, Some(Span::new(0, '🦀'.len_utf8())));
    }

    // The exact same imports must touch both on-disk sentinels when the
    // declaring module is valid. This also checks a valid parent can still
    // visit another healthy edge after encountering a bad child.
    fs::write(&entry, ENTRY).unwrap();
    let sentinels = loader::load(&project, None).err().expect("both sentinels must be read");
    assert_eq!(sentinels.len(), 2, "{sentinels:?}");
    for (error, (leaf, scalar)) in sentinels.iter().zip([("leaf.wang", '☃'), ("value.wang", '⚑')]) {
        assert_eq!(error.code.as_deref(), Some("E_LEX_CHARACTER"));
        assert_eq!(error.span, Some(Span::new(0, scalar.len_utf8())));
        assert!(error.file.as_ref().unwrap().path.ends_with(leaf));
        assert!(error.message.contains(scalar));
    }

    fs::write(root.join("leaf.wang"), "pub fn value() -> int32 { return 20; }\n").unwrap();
    fs::write(root.join("dep/value.wang"), "pub fn value() -> int32 { return 22; }\n").unwrap();
    assert!(build_project(&project, None).is_ok(), "repaired file and package imports must both check");
}
