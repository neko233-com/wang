use std::sync::Arc;

use crate::source::{Diagnostic, SourceFile, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(Vec<StrPart>),
    /// `b"..."` byte literal; payload is the decoded UTF-8 text whose bytes
    /// form the buffer (no interpolation).
    BytesLit(String),
    Fn,
    Struct,
    Class,
    Enum,
    Interface,
    Implements,
    Wang,
    Async,
    Await,
    Import,
    As,
    Pub,
    Readonly,
    Extern,
    Let,
    Var,
    Hot,
    If,
    Else,
    While,
    For,
    In,
    Break,
    Continue,
    Return,
    True,
    False,
    New,
    At,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Dot,
    DotDot,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    Bang,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AmpAmp,
    PipePipe,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    Eof,
}

impl TokenKind {
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Ident(s) => format!("identifier `{}`", s),
            TokenKind::Int(v) => format!("integer `{}`", v),
            TokenKind::Float(v) => format!("float `{}`", v),
            TokenKind::Str(_) => "string literal".to_string(),
            TokenKind::BytesLit(_) => "byte literal".to_string(),
            TokenKind::Eof => "end of file".to_string(),
            other => format!("`{}`", other.symbol()),
        }
    }

    fn symbol(&self) -> &'static str {
        match self {
            TokenKind::Fn => "fn",
            TokenKind::Struct => "struct",
            TokenKind::Class => "class",
            TokenKind::Enum => "enum",
            TokenKind::Interface => "interface",
            TokenKind::Implements => "implements",
            TokenKind::Wang => "wang",
            TokenKind::Async => "async",
            TokenKind::Await => "await",
            TokenKind::Import => "import",
            TokenKind::As => "as",
            TokenKind::Pub => "pub",
            TokenKind::Readonly => "readonly",
            TokenKind::Extern => "extern",
            TokenKind::Let => "let",
            TokenKind::Var => "var",
            TokenKind::Hot => "hot",
            TokenKind::If => "if",
            TokenKind::Else => "else",
            TokenKind::While => "while",
            TokenKind::For => "for",
            TokenKind::In => "in",
            TokenKind::Break => "break",
            TokenKind::Continue => "continue",
            TokenKind::Return => "return",
            TokenKind::True => "true",
            TokenKind::False => "false",
            TokenKind::New => "new",
            TokenKind::At => "@",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::Comma => ",",
            TokenKind::Colon => ":",
            TokenKind::Semi => ";",
            TokenKind::Dot => ".",
            TokenKind::DotDot => "..",
            TokenKind::Arrow => "->",
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::Percent => "%",
            TokenKind::Eq => "=",
            TokenKind::EqEq => "==",
            TokenKind::Bang => "!",
            TokenKind::BangEq => "!=",
            TokenKind::Lt => "<",
            TokenKind::LtEq => "<=",
            TokenKind::Gt => ">",
            TokenKind::GtEq => ">=",
            TokenKind::AmpAmp => "&&",
            TokenKind::PipePipe => "||",
            TokenKind::PlusEq => "+=",
            TokenKind::MinusEq => "-=",
            TokenKind::StarEq => "*=",
            TokenKind::SlashEq => "/=",
            TokenKind::PercentEq => "%=",
            TokenKind::Ident(_) | TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_) | TokenKind::BytesLit(_) => "",
            TokenKind::Eof => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Text(String),
    Expr(String, Span),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex(file: Arc<SourceFile>) -> (Vec<Token>, Vec<Diagnostic>) {
    let len = file.text.len();
    let mut lexer = Lexer::new(file, 0, len);
    lexer.run();
    (lexer.tokens, lexer.diagnostics)
}

/// Lex a slice of a source file, keeping absolute spans. Used for string
/// interpolation expressions.
pub fn lex_range(file: Arc<SourceFile>, start: usize, end: usize) -> (Vec<Token>, Vec<Diagnostic>) {
    if file.text.get(start..end).is_none() {
        // A diagnostic span is itself consumed by UTF-8 line/column lookup.
        let offset = file.text.floor_char_boundary(start.min(file.text.len()));
        let span = Span::new(offset, offset);
        return (
            vec![Token { kind: TokenKind::Eof, span }],
            vec![Diagnostic::error_code(
                Some(file), span, "E_LEX_RANGE",
                format!("invalid UTF-8 source range {start}..{end}"),
            )],
        );
    }
    let mut lexer = Lexer::new(file, start, end);
    lexer.run();
    (lexer.tokens, lexer.diagnostics)
}

struct Lexer {
    file: Arc<SourceFile>,
    /// Byte offset of the lexed range inside the file.
    base: usize,
    pos: usize,
    end: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl Lexer {
    fn new(file: Arc<SourceFile>, start: usize, end: usize) -> Self {
        let start = start.min(file.text.len());
        let end = end.min(file.text.len());
        Self {
            file,
            base: start,
            pos: 0,
            end: end.saturating_sub(start),
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn slice(&self, start: usize, end: usize) -> &str {
        &self.file.text[self.base + start..self.base + end]
    }

    fn tail(&self, start: usize) -> &str {
        &self.file.text[self.base + start..self.base + self.end]
    }

    fn abs(&self, pos: usize) -> usize {
        self.base + pos
    }

    fn span(&self, start: usize) -> Span {
        Span::new(self.abs(start), self.abs(self.pos))
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::error(Some(self.file.clone()), span, message));
    }

    fn peek(&self) -> Option<char> {
        self.tail(self.pos).chars().next()
    }

    fn peek_byte(&self) -> Option<u8> {
        self.tail(self.pos).as_bytes().first().copied()
    }

    fn peek_next_byte(&self) -> Option<u8> {
        self.tail(self.pos).as_bytes().get(1).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: self.span(start),
        });
    }

    fn run(&mut self) {
        while self.pos < self.end {
            let start = self.pos;
            let ch = match self.peek() {
                Some(c) => c,
                None => break,
            };
            if ch.is_whitespace() {
                self.bump();
                continue;
            }
            if ch == '/' {
                if self.peek_next_byte() == Some(b'/') {
                    while self.pos < self.end && self.peek() != Some('\n') {
                        self.bump();
                    }
                    continue;
                }
                if self.peek_next_byte() == Some(b'*') {
                    self.bump();
                    self.bump();
                    let mut depth = 1;
                    while self.pos < self.end {
                        if self.peek() == Some('/') && self.peek_next_byte() == Some(b'*') {
                            self.bump();
                            self.bump();
                            depth += 1;
                        } else if self.peek() == Some('*') && self.peek_next_byte() == Some(b'/') {
                            self.bump();
                            self.bump();
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        } else {
                            self.bump();
                        }
                    }
                    if depth != 0 {
                        self.error(self.span(start), "unterminated block comment");
                    }
                    continue;
                }
            }
            if ch.is_ascii_digit() {
                self.lex_number(start);
                continue;
            }
            if ch == '"' {
                self.lex_string(start);
                continue;
            }
            if ch == '_' || ch.is_alphabetic() {
                self.lex_ident(start);
                continue;
            }
            self.lex_symbol(start);
        }
        let span = Span::new(self.abs(self.pos), self.abs(self.pos));
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span,
        });
    }

    fn lex_ident(&mut self, start: usize) {
        // Raw strings: r"..." / r#"..."# never interpolate and never process
        // escapes, which keeps JSON, YAML and shader snippets readable.
        let rest = self.tail(self.pos);
        if rest.starts_with("b\"") {
            self.bump();
            self.lex_bytes_string(start);
            return;
        }
        if rest.starts_with("r\"") {
            self.bump();
            self.lex_raw_string(start, 0);
            return;
        }
        if rest.starts_with("r#") {
            let hashes = rest[1..].bytes().take_while(|b| *b == b'#').count();
            if rest.as_bytes().get(1 + hashes) == Some(&b'"') {
                for _ in 0..=hashes {
                    self.bump();
                }
                self.lex_raw_string(start, hashes);
                return;
            }
        }
        while let Some(c) = self.peek() {
            if c == '_' || c.is_alphanumeric() {
                self.bump();
            } else {
                break;
            }
        }
        let text = self.slice(start, self.pos);
        let kind = match text {
            "fn" => TokenKind::Fn,
            "struct" => TokenKind::Struct,
            "class" => TokenKind::Class,
            "enum" => TokenKind::Enum,
            "interface" => TokenKind::Interface,
            "implements" => TokenKind::Implements,
            "wang" => TokenKind::Wang,
            "async" => TokenKind::Async,
            "await" => TokenKind::Await,
            "import" => TokenKind::Import,
            "as" => TokenKind::As,
            "pub" => TokenKind::Pub,
            "readonly" => TokenKind::Readonly,
            "extern" => TokenKind::Extern,
            "let" => TokenKind::Let,
            // Kotlin-style alias: `val` is an immutable binding, identical to `let`.
            "val" => TokenKind::Let,
            "var" => TokenKind::Var,
            "hot" => TokenKind::Hot,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "return" => TokenKind::Return,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "new" => TokenKind::New,
            _ => TokenKind::Ident(text.to_string()),
        };
        self.push(kind, start);
    }

    fn lex_number(&mut self, start: usize) {
        let mut is_float = false;
        if self.peek() == Some('0') {
            match self.peek_next_byte() {
                Some(b'x') | Some(b'X') => {
                    self.bump();
                    self.bump();
                    let digits_start = self.pos;
                    while let Some(c) = self.peek() {
                        if c.is_ascii_hexdigit() || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let raw: String = self
                        .slice(digits_start, self.pos)
                        .chars()
                        .filter(|c| *c != '_')
                        .collect();
                    if raw.is_empty() {
                        self.error(self.span(start), "hex literal needs at least one digit");
                        self.push(TokenKind::Int(0), start);
                        return;
                    }
                    match i64::from_str_radix(&raw, 16) {
                        Ok(v) => self.push(TokenKind::Int(v), start),
                        Err(_) => {
                            self.error(self.span(start), "integer literal is too large");
                            self.push(TokenKind::Int(0), start);
                        }
                    }
                    return;
                }
                Some(b'b') | Some(b'B') => {
                    self.bump();
                    self.bump();
                    let digits_start = self.pos;
                    while let Some(c) = self.peek() {
                        if c == '0' || c == '1' || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    let raw: String = self
                        .slice(digits_start, self.pos)
                        .chars()
                        .filter(|c| *c != '_')
                        .collect();
                    if raw.is_empty() {
                        self.error(self.span(start), "binary literal needs at least one digit");
                        self.push(TokenKind::Int(0), start);
                        return;
                    }
                    match i64::from_str_radix(&raw, 2) {
                        Ok(v) => self.push(TokenKind::Int(v), start),
                        Err(_) => {
                            self.error(self.span(start), "integer literal is too large");
                            self.push(TokenKind::Int(0), start);
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        // A single `.` followed by a digit starts a fractional part. `..` is
        // the range operator and must not be consumed here.
        if self.peek() == Some('.') && self.peek_next_byte() != Some(b'.') {
            if let Some(next) = self.tail(self.pos + 1).chars().next() {
                if next.is_ascii_digit() {
                    is_float = true;
                    self.bump();
                    while let Some(c) = self.peek() {
                        if c.is_ascii_digit() || c == '_' {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        // Exponent.
        if matches!(self.peek(), Some('e') | Some('E')) {
            let exponent = self.tail(self.pos + 1).as_bytes();
            let offset = usize::from(matches!(exponent.first(), Some(b'+') | Some(b'-')));
            if exponent.get(offset).is_some_and(u8::is_ascii_digit) {
                is_float = true;
                self.bump();
                if matches!(self.peek(), Some('+') | Some('-')) {
                    self.bump();
                }
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() || c == '_' {
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
        }
        let raw: String = self
            .slice(start, self.pos)
            .chars()
            .filter(|c| *c != '_')
            .collect();
        if is_float {
            match raw.parse::<f64>() {
                Ok(v) if v.is_finite() => self.push(TokenKind::Float(v), start),
                Ok(_) => {
                    self.diagnostics.push(Diagnostic::error_code(
                        Some(self.file.clone()), self.span(start), "E_FLOAT_RANGE",
                        "float literal exceeds the finite float64 range",
                    ));
                    self.push(TokenKind::Float(0.0), start);
                }
                Err(_) => {
                    self.error(self.span(start), "invalid float literal");
                    self.push(TokenKind::Float(0.0), start);
                }
            }
        } else {
            match raw.parse::<i64>() {
                Ok(v) => self.push(TokenKind::Int(v), start),
                Err(_) => {
                    self.error(self.span(start), "integer literal is too large");
                    self.push(TokenKind::Int(0), start);
                }
            }
        }
    }

    fn lex_raw_string(&mut self, start: usize, hashes: usize) {
        self.bump(); // opening quote
        let text_start = self.pos;
        let terminator = format!("\"{}", "#".repeat(hashes));
        loop {
            if self.tail(self.pos).starts_with(&terminator) {
                let text = self.slice(text_start, self.pos).to_string();
                for _ in 0..terminator.len() {
                    self.bump();
                }
                self.push(TokenKind::Str(vec![StrPart::Text(text)]), start);
                return;
            }
            match self.peek() {
                Some(_) => {
                    self.bump();
                }
                None => {
                    self.error(
                        Span::new(self.abs(start), self.abs(self.pos)),
                        "unterminated raw string literal",
                    );
                    let text = self.slice(text_start, self.pos).to_string();
                    self.push(TokenKind::Str(vec![StrPart::Text(text)]), start);
                    return;
                }
            }
        }
    }

    fn lex_string(&mut self, start: usize) {
        self.bump(); // opening quote
        let mut parts: Vec<StrPart> = Vec::new();
        let mut text = String::new();
        loop {
            let Some(ch) = self.peek() else {
                self.error(
                    Span::new(self.abs(start), self.abs(self.pos)),
                    "unterminated string literal",
                );
                break;
            };
            match ch {
                '"' => {
                    self.bump();
                    break;
                }
                '\\' => {
                    self.bump();
                    let Some(esc) = self.bump() else {
                        self.error(
                            Span::new(self.abs(start), self.abs(self.pos)),
                            "unterminated escape sequence",
                        );
                        break;
                    };
                    match esc {
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        'r' => text.push('\r'),
                        '0' => text.push('\0'),
                        '\\' => text.push('\\'),
                        '"' => text.push('"'),
                        '{' => text.push('{'),
                        '}' => text.push('}'),
                        'u' => {
                            if self.peek() != Some('{') {
                                self.error(self.span(start), "expected `{` after \\u");
                            } else {
                                self.bump();
                                let hex_start = self.pos;
                                while let Some(c) = self.peek() {
                                    if c.is_ascii_hexdigit() {
                                        self.bump();
                                    } else {
                                        break;
                                    }
                                }
                                let hex = self.slice(hex_start, self.pos).to_string();
                                if self.peek() != Some('}') {
                                    self.error(self.span(start), "expected `}` after unicode escape");
                                    continue;
                                }
                                self.bump();
                                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                                    Some(c) => text.push(c),
                                    None => self.error(self.span(start), "invalid unicode escape"),
                                }
                            }
                        }
                        other => {
                            self.error(
                                self.span(start),
                                format!("unknown escape sequence `\\{}`", other),
                            );
                            text.push(other);
                        }
                    }
                }
                '{' => {
                    if !text.is_empty() {
                        parts.push(StrPart::Text(std::mem::take(&mut text)));
                    }
                    self.bump();
                    let expr_start = self.pos;
                    let mut depth = 1usize;
                    let mut in_string = false;
                    let mut escaped = false;
                    while let Some(c) = self.peek() {
                        if in_string {
                            if escaped {
                                escaped = false;
                            } else if c == '\\' {
                                escaped = true;
                            } else if c == '"' {
                                in_string = false;
                            }
                            self.bump();
                            continue;
                        }
                        match c {
                            '"' => {
                                in_string = true;
                                self.bump();
                            }
                            '{' => {
                                depth += 1;
                                self.bump();
                            }
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    let expr_end = self.pos;
                                    let raw = self.slice(expr_start, expr_end).trim().to_string();
                                    if raw.is_empty() {
                                        self.error(
                                            Span::new(self.abs(expr_start), self.abs(expr_end)),
                                            "empty interpolation expression",
                                        );
                                    } else {
                                        parts.push(StrPart::Expr(
                                            raw,
                                            Span::new(self.abs(expr_start), self.abs(expr_end)),
                                        ));
                                    }
                                    self.bump();
                                    break;
                                }
                                self.bump();
                            }
                            _ => {
                                self.bump();
                            }
                        }
                    }
                    if depth != 0 {
                        self.error(
                            Span::new(self.abs(start), self.abs(self.pos)),
                            "unterminated interpolation expression",
                        );
                    }
                }
                _ => {
                    text.push(ch);
                    self.bump();
                }
            }
        }
        if !text.is_empty() || parts.is_empty() {
            parts.push(StrPart::Text(text));
        }
        self.push(TokenKind::Str(parts), start);
    }

    fn lex_bytes_string(&mut self, start: usize) {
        self.bump(); // opening quote
        let mut text = String::new();
        loop {
            let Some(ch) = self.peek() else {
                self.error(
                    Span::new(self.abs(start), self.abs(self.pos)),
                    "unterminated byte literal",
                );
                break;
            };
            match ch {
                '"' => {
                    self.bump();
                    break;
                }
                '\\' => {
                    self.bump();
                    let Some(esc) = self.bump() else {
                        self.error(
                            Span::new(self.abs(start), self.abs(self.pos)),
                            "unterminated escape sequence",
                        );
                        break;
                    };
                    match esc {
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        'r' => text.push('\r'),
                        '0' => text.push('\0'),
                        '\\' => text.push('\\'),
                        '"' => text.push('"'),
                        '{' => text.push('{'),
                        '}' => text.push('}'),
                        'u' => {
                            if self.peek() != Some('{') {
                                self.error(self.span(start), "expected `{` after \\u");
                            } else {
                                self.bump();
                                let hex_start = self.pos;
                                while let Some(c) = self.peek() {
                                    if c.is_ascii_hexdigit() {
                                        self.bump();
                                    } else {
                                        break;
                                    }
                                }
                                let hex = self.slice(hex_start, self.pos).to_string();
                                if self.peek() != Some('}') {
                                    self.error(self.span(start), "expected `}` after unicode escape");
                                    continue;
                                }
                                self.bump();
                                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                                    Some(c) => text.push(c),
                                    None => self.error(self.span(start), "invalid unicode escape"),
                                }
                            }
                        }
                        other => {
                            self.error(
                                self.span(start),
                                format!("unknown escape sequence `\\{}`", other),
                            );
                            text.push(other);
                        }
                    }
                }
                _ => {
                    text.push(ch);
                    self.bump();
                }
            }
        }
        self.push(TokenKind::BytesLit(text), start);
    }

    fn lex_symbol(&mut self, start: usize) {
        let ch = self.bump().unwrap();
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            '@' => TokenKind::At,
            ';' => TokenKind::Semi,
            '.' => {
                if self.peek_byte() == Some(b'.') {
                    self.bump();
                    TokenKind::DotDot
                } else {
                    TokenKind::Dot
                }
            }
            '+' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::PlusEq
                } else {
                    TokenKind::Plus
                }
            }
            '-' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::MinusEq
                } else if self.peek_byte() == Some(b'>') {
                    self.bump();
                    TokenKind::Arrow
                } else {
                    TokenKind::Minus
                }
            }
            '*' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::StarEq
                } else {
                    TokenKind::Star
                }
            }
            '/' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::SlashEq
                } else {
                    TokenKind::Slash
                }
            }
            '%' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::PercentEq
                } else {
                    TokenKind::Percent
                }
            }
            '=' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::EqEq
                } else {
                    TokenKind::Eq
                }
            }
            '!' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::BangEq
                } else {
                    TokenKind::Bang
                }
            }
            '<' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::LtEq
                } else {
                    TokenKind::Lt
                }
            }
            '>' => {
                if self.peek_byte() == Some(b'=') {
                    self.bump();
                    TokenKind::GtEq
                } else {
                    TokenKind::Gt
                }
            }
            '&' => {
                if self.peek_byte() == Some(b'&') {
                    self.bump();
                    TokenKind::AmpAmp
                } else {
                    self.error(self.span(start), "unexpected `&`; use `&&` for logical and");
                    TokenKind::AmpAmp
                }
            }
            '|' => {
                if self.peek_byte() == Some(b'|') {
                    self.bump();
                    TokenKind::PipePipe
                } else {
                    self.error(self.span(start), "unexpected `|`; use `||` for logical or");
                    TokenKind::PipePipe
                }
            }
            other => {
                self.error(
                    self.span(start),
                    format!("unexpected character `{}`", other),
                );
                TokenKind::Eof
            }
        };
        self.push(kind, start);
    }
}
