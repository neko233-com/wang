//! Script mode is local to the entry file. Spans refer to original bytes,
//! including a skipped BOM / shebang. No text wrappers or statement splitting.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptEntry {
    ExplicitMain,
    Statements,
    Echo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptInput {
    None,
    Lines,
    Whole,
}

pub(crate) fn parse_script(
    file: Arc<SourceFile>,
    input: ScriptInput,
) -> (ModuleAst, ScriptEntry, Vec<Diagnostic>) {
    let mut start = if file.text.starts_with('\u{feff}') {
        3
    } else {
        0
    };
    if file.text[start..].starts_with("#!") {
        start = file.text.find('\n').unwrap_or(file.text.len());
    }
    let (tokens, diagnostics) = lexer::lex_range(file.clone(), start, file.text.len());
    let mut parser = Parser::new(file, tokens);
    parser.diagnostics = diagnostics;
    let (ast, mode) = parser.script_module(input);
    (ast, mode, parser.diagnostics)
}

impl Parser {
    pub(super) fn script_boundary(&self) -> bool {
        self.script_body
            && (self.at_eof()
                || self.at(&TokenKind::RBrace)
                || self.file.text[self.prev_span().end as usize..self.peek_span().start as usize]
                    .contains('\n'))
    }

    pub(super) fn zero(&mut self, span: Span) -> Expr {
        Expr {
            id: self.alloc_id(),
            kind: ExprKind::Int(0),
            span,
        }
    }

    fn script_module(&mut self, input: ScriptInput) -> (ModuleAst, ScriptEntry) {
        let mut items = Vec::new();
        let mut stmts = Vec::new();
        let start = self.peek_span();
        let lex_errors = self.diagnostics.len();
        let mut echo = false;
        while !self.at_eof() {
            let before = self.pos;
            let declaration = matches!(
                self.peek(),
                TokenKind::Import
                    | TokenKind::Fn
                    | TokenKind::Async
                    | TokenKind::Extern
                    | TokenKind::Pub
                    | TokenKind::At
                    | TokenKind::Class
                    | TokenKind::Struct
                    | TokenKind::Enum
                    | TokenKind::Interface
                    | TokenKind::Hot
            );
            self.script_body = !declaration || self.at(&TokenKind::Import);
            if declaration {
                if let Some(item) = self.parse_item() {
                    if matches!(&item, Item::Fn(f) if f.name == "main") {
                        // Reparse as a regular module so globals stay globals, even
                        // when declared before main. Reject mixed free statements.
                        self.pos = 0;
                        self.next_id = 0;
                        self.deferred.clear();
                        self.script_body = false;
                        self.diagnostics.truncate(lex_errors);
                        match input {
                            ScriptInput::Lines => self
                                .error(start, "--each requires a script without an explicit main"),
                            ScriptInput::Whole => self
                                .error(start, "--input requires a script without an explicit main"),
                            ScriptInput::None => {}
                        }
                        return (self.parse_module(), ScriptEntry::ExplicitMain);
                    }
                    items.push(item);
                }
                items.extend(self.deferred.drain(..).map(Item::Fn));
            } else if let Some(stmt) = self.parse_statement() {
                echo = self.at_eof()
                    && matches!(stmt, Stmt::Expr(_))
                    && !matches!(
                        self.tokens[self.pos.saturating_sub(1)].kind,
                        TokenKind::Semi
                    );
                stmts.push(stmt);
            }
            if self.pos == before {
                self.advance();
            }
        }
        let end = self.peek_span();
        let span = start.join(end);
        let mode = if echo && !self.script_return {
            if let Some(Stmt::Expr(expr)) = stmts.pop() {
                stmts.push(Stmt::Return {
                    span: expr.span,
                    value: Some(expr),
                });
            }
            ScriptEntry::Echo
        } else {
            stmts.push(Stmt::Return {
                span: end,
                value: Some(self.zero(end)),
            });
            ScriptEntry::Statements
        };
        let named = |name| TypeRef::named(name, start);
        let mut params = vec![Param {
            name: "args".into(),
            mode: ParamMode::Borrow,
            ty: TypeRef {
                kind: TypeRefKind::Array(Box::new(named("string"))),
                span: start,
            },
            span: start,
        }];
        if input == ScriptInput::Whole {
            params.push(Param {
                name: "input".into(),
                mode: ParamMode::Borrow,
                ty: named("string"),
                span: start,
            });
        }
        if input == ScriptInput::Lines {
            params.push(Param {
                name: "line".into(),
                mode: ParamMode::Borrow,
                ty: named("string"),
                span: start,
            });
            params.push(Param {
                name: "lineNo".into(),
                mode: ParamMode::Borrow,
                ty: named("int"),
                span: start,
            });
        }
        items.push(Item::Fn(FnDecl {
            name: "main".into(),
            is_pub: false,
            is_async: false,
            type_params: Vec::new(),
            annotations: Vec::new(),
            params,
            ret: Some(named(if mode == ScriptEntry::Echo {
                "any"
            } else {
                "int"
            })),
            body: Some(Block { span, stmts }),
            dll: None,
            span,
        }));
        (ModuleAst { items }, mode)
    }
}
