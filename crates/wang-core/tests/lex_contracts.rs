//! The scanner reports UTF-8 byte ranges; editor diagnostics use character columns.
use wang_core::{
    lexer::{lex, TokenKind::*},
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

cases! {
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
    fraction => ("10.25", Float(10.25)),
    bytes_unicode => ("b\"猫🦀\"",BytesLit("猫🦀".into())),
    bytes_escape => ("b\"\\n\\t\"",BytesLit("\n\t".into())),
}
