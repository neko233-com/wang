//! Order-preserving JSON value model.
//!
//! This is the standalone container for the planned ordered-json surface. The
//! legacy `json.*` builtins remain backed by `serde_json::Value` and are not
//! touched here; this module stands alone so the ordered model can land and be
//! unit-tested without disturbing the existing baseline.
//!
//! Order guarantee: object members are stored as an insertion-ordered
//! `Vec<(String, WangJson)>`. [`WangJson::stringify`] walks members in that
//! order; [`WangJson::keys`] returns keys in insertion order. Parsing preserves
//! the textual order of object members.

use std::rc::Rc;

/// An order-preserving JSON value. Object members keep insertion order.
#[derive(Clone, Debug, PartialEq)]
pub enum WangJson {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Array(Vec<WangJson>),
    Object(Vec<(String, WangJson)>),
}

impl WangJson {
    pub fn object() -> WangJson {
        WangJson::Object(Vec::new())
    }

    pub fn array() -> WangJson {
        WangJson::Array(Vec::new())
    }

    pub fn str<S: Into<String>>(value: S) -> WangJson {
        WangJson::Str(Rc::from(value.into()))
    }

    /// Object keys in insertion order. Non-object yields an empty list.
    pub fn keys(&self) -> Vec<&str> {
        match self {
            WangJson::Object(items) => items.iter().map(|(k, _)| k.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    /// Look up an object member by key.
    pub fn get(&self, key: &str) -> Option<&WangJson> {
        match self {
            WangJson::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Insert or replace a member. Replacing an existing key keeps its original
    /// position; a new key is appended at the end.
    pub fn set(&mut self, key: String, value: WangJson) {
        match self {
            WangJson::Object(items) => {
                if let Some(slot) = items.iter_mut().find(|(k, _)| k == &key) {
                    slot.1 = value;
                } else {
                    items.push((key, value));
                }
            }
            _ => {}
        }
    }

    /// Remove a member by key, returning the removed value.
    pub fn remove(&mut self, key: &str) -> Option<WangJson> {
        match self {
            WangJson::Object(items) => {
                let pos = items.iter().position(|(k, _)| k == key)?;
                Some(items.remove(pos).1)
            }
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            WangJson::Int(v) => Some(*v),
            WangJson::Float(v) => Some(*v as i64),
            WangJson::Bool(v) => Some(i64::from(*v)),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            WangJson::Int(v) => Some(*v as f64),
            WangJson::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            WangJson::Bool(v) => Some(*v),
            WangJson::Int(v) => Some(*v != 0),
            _ => None,
        }
    }

    /// Serialize to a compact JSON string, walking object members in insertion
    /// order. Strings are escaped per the shared rule: `"` `\` `\n` `\t` `\r`,
    /// other control characters `< 0x20` as `\u00XX`, non-ASCII UTF-8 passes
    /// through unchanged.
    pub fn stringify(&self) -> String {
        let mut out = String::new();
        self.write_into(&mut out);
        out
    }

    fn write_into(&self, out: &mut String) {
        match self {
            WangJson::Null => out.push_str("null"),
            WangJson::Bool(true) => out.push_str("true"),
            WangJson::Bool(false) => out.push_str("false"),
            WangJson::Int(v) => out.push_str(&v.to_string()),
            WangJson::Float(v) => out.push_str(&format!("{}", v)),
            WangJson::Str(s) => write_json_string(s, out),
            WangJson::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_into(out);
                }
                out.push(']');
            }
            WangJson::Object(items) => {
                out.push('{');
                for (i, (key, value)) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(key, out);
                    out.push(':');
                    value.write_into(out);
                }
                out.push('}');
            }
        }
    }
}

pub(crate) fn write_json_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// Parser (recursive descent; preserves textual member order)
// ---------------------------------------------------------------------------

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

/// Parse a JSON text into a [`WangJson`], preserving object member order.
pub fn parse(text: &str) -> Result<WangJson, String> {
    let mut p = Parser {
        chars: text.chars().collect(),
        pos: 0,
    };
    p.skip_ws();
    let value = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.chars.len() {
        return Err(format!("trailing characters at {}", p.pos));
    }
    Ok(value)
}

impl Parser {
    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, c: char) -> Result<(), String> {
        match self.peek() {
            Some(got) if got == c => {
                self.pos += 1;
                Ok(())
            }
            other => Err(format!("expected `{}` at {}, got {:?}", c, self.pos, other)),
        }
    }

    fn parse_value(&mut self) -> Result<WangJson, String> {
        self.skip_ws();
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('[') => self.parse_array(),
            Some('"') => Ok(WangJson::Str(Rc::from(self.parse_string()?))),
            Some('t') => self.parse_literal("true", WangJson::Bool(true)),
            Some('f') => self.parse_literal("false", WangJson::Bool(false)),
            Some('n') => self.parse_literal("null", WangJson::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
            other => Err(format!("unexpected {:?} at {}", other, self.pos)),
        }
    }

    fn parse_literal(&mut self, lit: &str, value: WangJson) -> Result<WangJson, String> {
        for expected in lit.chars() {
            self.eat(expected)?;
        }
        Ok(value)
    }

    fn parse_object(&mut self) -> Result<WangJson, String> {
        self.eat('{')?;
        let mut items: Vec<(String, WangJson)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(WangJson::Object(items));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.eat(':')?;
            let value = self.parse_value()?;
            items.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    break;
                }
                other => return Err(format!("expected `,` or `}}` at {}, got {:?}", self.pos, other)),
            }
        }
        Ok(WangJson::Object(items))
    }

    fn parse_array(&mut self) -> Result<WangJson, String> {
        self.eat('[')?;
        let mut items: Vec<WangJson> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(WangJson::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    break;
                }
                other => return Err(format!("expected `,` or `]` at {}, got {:?}", self.pos, other)),
            }
        }
        Ok(WangJson::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.eat('"')?;
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".to_string()),
                Some('"') => {
                    self.pos += 1;
                    break;
                }
                Some('\\') => {
                    self.pos += 1;
                    match self.peek() {
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some('/') => out.push('/'),
                        Some('n') => out.push('\n'),
                        Some('t') => out.push('\t'),
                        Some('r') => out.push('\r'),
                        Some('u') => {
                            self.pos += 1;
                            let code = self.parse_hex4()?;
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                            continue;
                        }
                        other => return Err(format!("invalid escape `\\{:?}`", other)),
                    }
                    self.pos += 1;
                }
                Some(c) => {
                    out.push(c);
                    self.pos += 1;
                }
            }
        }
        Ok(out)
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let mut code: u32 = 0;
        for _ in 0..4 {
            let c = self.peek().ok_or("truncated \\u escape")?;
            code = code * 16
                + c.to_digit(16).ok_or_else(|| format!("invalid hex digit `{}`", c))?;
            self.pos += 1;
        }
        Ok(code)
    }

    fn parse_number(&mut self) -> Result<WangJson, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        let raw: String = self.chars[start..self.pos].iter().collect();
        if is_float {
            raw.parse::<f64>()
                .map(WangJson::Float)
                .map_err(|e| format!("invalid number `{}`: {}", raw, e))
        } else {
            raw.parse::<i64>()
                .map(WangJson::Int)
                .map_err(|e| format!("invalid number `{}`: {}", raw, e))
        }
    }
}
