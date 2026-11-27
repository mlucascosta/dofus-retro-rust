//! Reader for the table literals of the game's data scripts (spec 46 §7).
//!
//! It reads values only: tables, strings, numbers, booleans and nil, names that refer to earlier assignments, and
//! assignments to plain or dotted targets. Calls are recorded as data and never run. Function bodies, loops and
//! conditionals are skipped. Commands the reader does not understand are reported as skipped, with their line, and
//! reading goes on with the next command that starts a line.

use std::collections::BTreeMap;

/// A value read from a script.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Str(String),
    Table(Table),
    Call(Call),
    /// A name no earlier command defined, a function value, or a field of something that is not a table.
    Unknown,
}

/// A table constructor: its entries in source order. Positional entries get the keys `1`, `2`, ... in turn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub entries: Vec<(Key, Value)>,
}

/// A table key: an integer or a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Int(i64),
    Str(String),
}

/// A call, with its arguments already read. `name` is the dotted or colon path, such as `World:delayForMs`.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<Value>,
    pub line: usize,
}

/// A command the reader could not read. Reading went on after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub line: usize,
    pub message: String,
}

/// A text the reader cannot read at all (an unclosed string, for example). The whole file is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl Value {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Number(n) if n.fract() == 0.0 && n.is_finite() && n.abs() < 9.0e15 => Some(*n as i64),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&Table> {
        match self {
            Value::Table(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_call(&self) -> Option<&Call> {
        match self {
            Value::Call(c) => Some(c),
            _ => None,
        }
    }
}

impl Table {
    /// The value under a name key (`id=6` has the key `id`).
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| matches!(k, Key::Str(s) if s == name)).map(|(_, v)| v)
    }

    /// The value under a positional or integer key (1-based, as in the source).
    pub fn index(&self, i: i64) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| *k == Key::Int(i)).map(|(_, v)| v)
    }

    /// The positional values, in source order.
    pub fn positional(&self) -> Vec<&Value> {
        let mut out = Vec::new();
        let mut n = 1;
        while let Some(v) = self.index(n) {
            out.push(v);
            n += 1;
        }
        out
    }

    fn set(&mut self, key: Key, value: Value) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.entries.push((key, value)),
        }
    }
}

/// A table that a call built and that a file kept in a local, such as `local map = MapDef(...)`, with the fields the
/// file sets on that local afterwards (`map.mobGroupsCount = 3`). The call is kept as it was read; the fields are the
/// table's own, and a field the file never sets is absent from them.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub call: Call,
    pub fields: Table,
}

/// The state of a run of scripts: global values and every call read so far, in order.
#[derive(Debug, Default)]
pub struct Script {
    globals: BTreeMap<String, Value>,
    calls: Vec<Call>,
    built: Vec<Built>,
    /// The top-level locals of every file read so far, by name (a later file with the same name replaces it). Other
    /// files never see these: this is for the caller that asks for them, such as a table kept in a local.
    locals: BTreeMap<String, Value>,
}

impl Script {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one file. Locals stay in this file; globals stay for the files read after it.
    pub fn run(&mut self, source: &str) -> Result<Vec<Skipped>, ScriptError> {
        let tokens = lex(source)?;
        let mut parser = Parser {
            toks: tokens,
            pos: 0,
            locals: BTreeMap::new(),
            built_locals: BTreeMap::new(),
            globals: &mut self.globals,
            calls: &mut self.calls,
            built: &mut self.built,
            skipped: Vec::new(),
        };
        parser.run();
        let Parser { locals, skipped, .. } = parser;
        self.locals.extend(locals);
        Ok(skipped)
    }

    /// A global value by name.
    pub fn global(&self, name: &str) -> Option<&Value> {
        self.globals.get(name)
    }

    /// The globals whose value is a call with this name, as `(global name, call)`, in name order.
    pub fn globals_of_call<'a>(&'a self, call_name: &'a str) -> impl Iterator<Item = (&'a str, &'a Call)> + 'a {
        self.globals.iter().filter_map(move |(name, v)| match v {
            Value::Call(c) if c.name == call_name => Some((name.as_str(), c)),
            _ => None,
        })
    }

    /// A top-level local of a file read earlier, by name (see the field of the same name).
    pub fn local(&self, name: &str) -> Option<&Value> {
        self.locals.get(name)
    }

    /// A value by dotted path, such as `Objects.Ash`.
    pub fn path(&self, dotted: &str) -> Option<&Value> {
        let mut parts = dotted.split('.');
        let mut cur = self.globals.get(parts.next()?)?;
        for part in parts {
            cur = cur.as_table()?.get(part)?;
        }
        Some(cur)
    }

    /// Every call with this name, in the order they were read.
    pub fn calls<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Call> + 'a {
        self.calls.iter().filter(move |c| c.name == name)
    }

    /// Sets a field of the table that the call `call_name(map, ...)` built (the one whose first argument is `map`), as a
    /// script would after building it. Returns false when no such table was read.
    pub fn set_built_field(&mut self, call_name: &str, map: i64, field: &str, value: Value) -> bool {
        let found = self
            .built
            .iter_mut()
            .find(|b| b.call.name == call_name && b.call.args.first().and_then(Value::as_int) == Some(map));
        match found {
            Some(built) => {
                built.fields.set(Key::Str(field.to_owned()), value);
                true
            }
            None => false,
        }
    }

    /// Every table built by a call with this name and kept in a local (see [`Built`]), in the order they were read.
    pub fn built<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Built> + 'a {
        self.built.iter().filter(move |b| b.call.name == name)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Lexer

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Num(f64),
    Sym(String),
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
struct Token {
    tok: Tok,
    line: usize,
    first_on_line: bool,
}

fn lex(src: &str) -> Result<Vec<Token>, ScriptError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let mut line_has_token = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            line_has_token = false;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            i += 2;
            if chars.get(i) == Some(&'[') && chars.get(i + 1) == Some(&'[') {
                i += 2;
                loop {
                    match chars.get(i).copied() {
                        None => return Err(ScriptError { line, message: "comentário de bloco sem fim".into() }),
                        Some(']') if chars.get(i + 1) == Some(&']') => {
                            i += 2;
                            break;
                        }
                        Some('\n') => {
                            line += 1;
                            line_has_token = false;
                            i += 1;
                        }
                        Some(_) => i += 1,
                    }
                }
            } else {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            continue;
        }
        let start_line = line;
        let first = !line_has_token;
        line_has_token = true;
        let tok = if c.is_ascii_alphabetic() || c == '_' {
            let s = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            Tok::Name(chars[s..i].iter().collect())
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let s = i;
            if c == '0' && matches!(chars.get(i + 1).copied(), Some('x') | Some('X')) {
                i += 2;
                let hs = i;
                while i < chars.len() && chars[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let text: String = chars[hs..i].iter().collect();
                let v = u64::from_str_radix(&text, 16)
                    .map_err(|_| ScriptError { line, message: "número hexadecimal inválido".into() })?;
                Tok::Num(v as f64)
            } else {
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                if matches!(chars.get(i).copied(), Some('e') | Some('E')) {
                    i += 1;
                    if matches!(chars.get(i).copied(), Some('+') | Some('-')) {
                        i += 1;
                    }
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text: String = chars[s..i].iter().collect();
                let v: f64 =
                    text.parse().map_err(|_| ScriptError { line, message: format!("número inválido: {text}") })?;
                Tok::Num(v)
            }
        } else if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut text = String::new();
            loop {
                match chars.get(i).copied() {
                    None | Some('\n') => {
                        return Err(ScriptError { line, message: "texto sem aspas de fechamento".into() });
                    }
                    Some(q) if q == quote => {
                        i += 1;
                        break;
                    }
                    Some('\\') => {
                        let e = chars.get(i + 1).copied();
                        i += 2;
                        match e {
                            Some('n') => text.push('\n'),
                            Some('t') => text.push('\t'),
                            Some('r') => text.push('\r'),
                            Some(other) => text.push(other),
                            None => return Err(ScriptError { line, message: "escape sem fim".into() }),
                        }
                    }
                    Some(other) => {
                        text.push(other);
                        i += 1;
                    }
                }
            }
            Tok::Str(text)
        } else if ".:=,;{}[]()+-*/^%#<>~".contains(c) {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            if ["..", "==", "~=", "<=", ">="].contains(&two.as_str()) {
                i += 2;
                Tok::Sym(two)
            } else {
                i += 1;
                Tok::Sym(c.to_string())
            }
        } else {
            return Err(ScriptError { line, message: format!("caractere não reconhecido: {c:?}") });
        };
        out.push(Token { tok, line: start_line, first_on_line: first });
    }
    out.push(Token { tok: Tok::Eof, line, first_on_line: true });
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------
// Parser

const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil",
    "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// One step of a target path: `.name` or `[key]`.
enum Seg {
    Field(String),
    Index(Key),
}

struct Parser<'a> {
    toks: Vec<Token>,
    pos: usize,
    locals: BTreeMap<String, Value>,
    /// The locals that hold a table built by a call, by their index in `built`.
    built_locals: BTreeMap<String, usize>,
    globals: &'a mut BTreeMap<String, Value>,
    calls: &'a mut Vec<Call>,
    built: &'a mut Vec<Built>,
    skipped: Vec<Skipped>,
}

type PResult<T> = Result<T, String>;

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        let i = (self.pos + offset).min(self.toks.len() - 1);
        &self.toks[i].tok
    }

    fn line(&self) -> usize {
        self.toks[self.pos].line
    }

    fn advance(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn at_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sym(x) if x == s)
    }

    fn at_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Name(x) if x == kw)
    }

    fn expect_sym(&mut self, s: &str) -> PResult<()> {
        if self.at_sym(s) {
            self.advance();
            Ok(())
        } else {
            Err(format!("esperado '{s}'"))
        }
    }

    fn name(&mut self) -> PResult<String> {
        match self.peek().clone() {
            Tok::Name(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.advance();
                Ok(n)
            }
            _ => Err("esperado um nome".into()),
        }
    }

    fn run(&mut self) {
        while *self.peek() != Tok::Eof {
            let start = self.pos;
            let result = self.statement().and_then(|()| self.check_command_end());
            if let Err(message) = result {
                let line = self.toks[start].line;
                self.skipped.push(Skipped { line, message });
                self.resync(start);
            }
        }
    }

    fn check_command_end(&self) -> PResult<()> {
        if self.ends_command() {
            Ok(())
        } else {
            Err("texto sobrando depois do comando na mesma linha".to_string())
        }
    }

    /// Whether the current token starts a new line (or is the end), so the command before it is complete.
    fn ends_command(&self) -> bool {
        matches!(self.peek(), Tok::Eof) || self.toks[self.pos].first_on_line || self.at_sym(";")
    }

    /// Moves past a command that could not be read: to the next token that starts a line, outside brackets and
    /// blocks that opened in the command.
    fn resync(&mut self, start: usize) {
        let mut depth: i32 = 0;
        let mut i = start;
        loop {
            i += 1;
            if i >= self.toks.len() - 1 {
                self.pos = self.toks.len() - 1;
                return;
            }
            let t = &self.toks[i];
            if t.first_on_line && depth <= 0 {
                self.pos = i;
                return;
            }
            match &t.tok {
                Tok::Sym(s) if s == "{" || s == "(" || s == "[" => depth += 1,
                Tok::Sym(s) if s == "}" || s == ")" || s == "]" => depth -= 1,
                Tok::Name(n) if n == "function" || n == "if" || n == "do" => depth += 1,
                Tok::Name(n) if n == "end" => depth -= 1,
                _ => {}
            }
        }
    }

    /// Skips the rest of a block whose opening keyword was already read: `depth` counts the open blocks.
    fn skip_block(&mut self, mut depth: i32) -> PResult<()> {
        while depth > 0 {
            match self.advance() {
                Tok::Name(n) if n == "function" || n == "if" || n == "do" => depth += 1,
                Tok::Name(n) if n == "end" => depth -= 1,
                Tok::Eof => return Err("bloco sem fim".into()),
                _ => {}
            }
        }
        Ok(())
    }

    fn statement(&mut self) -> PResult<()> {
        if self.at_sym(";") {
            self.advance();
            return Ok(());
        }
        if self.at_kw("local") {
            self.advance();
            if self.at_kw("function") {
                self.advance();
                return self.skip_block(1);
            }
            let name = self.name()?;
            let value = if self.at_sym("=") {
                self.advance();
                self.expr()?
            } else {
                Value::Nil
            };
            self.check_command_end()?;
            self.built_locals.remove(&name);
            if let Value::Call(call) = &value {
                self.built_locals.insert(name.clone(), self.built.len());
                self.built.push(Built { call: call.clone(), fields: Table::default() });
            }
            self.locals.insert(name, value);
            return Ok(());
        }
        if self.at_kw("function") {
            self.advance();
            return self.skip_block(1);
        }
        if self.at_kw("for") || self.at_kw("while") {
            // The `do` of the header opens the block.
            while !self.at_kw("do") {
                if *self.peek() == Tok::Eof {
                    return Err("bloco sem fim".into());
                }
                self.advance();
            }
            self.advance();
            return self.skip_block(1);
        }
        if self.at_kw("if") || self.at_kw("do") {
            self.advance();
            return self.skip_block(1);
        }
        let base = self.name()?;
        let mut segs = Vec::new();
        let mut call_name = base.clone();
        loop {
            if self.at_sym(".") {
                self.advance();
                let f = self.name()?;
                call_name.push('.');
                call_name.push_str(&f);
                segs.push(Seg::Field(f));
            } else if self.at_sym("[") {
                self.advance();
                let key = self.key_expr()?;
                self.expect_sym("]")?;
                segs.push(Seg::Index(key));
                call_name.push_str("[]");
            } else {
                break;
            }
        }
        if self.at_sym(":") {
            self.advance();
            let m = self.name()?;
            call_name = format!("{call_name}:{m}");
            let call = self.call_args(call_name)?;
            self.check_command_end()?;
            self.calls.push(call);
            return Ok(());
        }
        if self.at_sym("(") || self.at_sym("{") || matches!(self.peek(), Tok::Str(_)) {
            let call = self.call_args(call_name)?;
            self.check_command_end()?;
            self.calls.push(call);
            return Ok(());
        }
        self.expect_sym("=")?;
        let value = self.expr()?;
        self.check_command_end()?;
        self.assign(&base, &segs, value)
    }

    fn key_expr(&mut self) -> PResult<Key> {
        let v = self.expr()?;
        match v {
            Value::Str(s) => Ok(Key::Str(s)),
            other => other.as_int().map(Key::Int).ok_or_else(|| "chave de tabela deve ser nome ou inteiro".to_string()),
        }
    }

    fn assign(&mut self, base: &str, segs: &[Seg], value: Value) -> PResult<()> {
        if let Some(index) = self.built_locals.get(base).copied() {
            if !segs.is_empty() {
                let mut root = Value::Table(std::mem::take(&mut self.built[index].fields));
                let result = set_path(&mut root, segs, value);
                if let Value::Table(fields) = root {
                    self.built[index].fields = fields;
                }
                return result;
            }
            self.built_locals.remove(base);
        }
        let root: &mut Value = if let Some(v) = self.locals.get_mut(base) {
            v
        } else if let Some(v) = self.globals.get_mut(base) {
            v
        } else if segs.is_empty() {
            self.globals.entry(base.to_string()).or_insert(Value::Nil)
        } else {
            return Err(format!("'{base}' não é uma tabela conhecida"));
        };
        if segs.is_empty() {
            *root = value;
            return Ok(());
        }
        set_path(root, segs, value)
    }

    /// Reads the arguments of a call that starts at the current token: `(...)`, a table, or a string.
    fn call_args(&mut self, name: String) -> PResult<Call> {
        let line = self.line();
        let mut args = Vec::new();
        if self.at_sym("(") {
            self.advance();
            while !self.at_sym(")") {
                args.push(self.expr()?);
                if self.at_sym(",") {
                    self.advance();
                } else if !self.at_sym(")") {
                    return Err("esperado ',' ou ')' na chamada".into());
                }
            }
            self.advance();
        } else {
            args.push(self.expr()?);
        }
        Ok(Call { name, args, line })
    }

    fn expr(&mut self) -> PResult<Value> {
        match self.peek().clone() {
            Tok::Name(n) => match n.as_str() {
                "nil" => {
                    self.advance();
                    Ok(Value::Nil)
                }
                "true" | "false" => {
                    self.advance();
                    Ok(Value::Bool(n == "true"))
                }
                "function" => {
                    self.advance();
                    self.skip_block(1)?;
                    Ok(Value::Unknown)
                }
                _ if KEYWORDS.contains(&n.as_str()) => Err(format!("palavra '{n}' não é valor aqui")),
                _ => self.name_expr(),
            },
            Tok::Num(v) => {
                self.advance();
                Ok(Value::Number(v))
            }
            Tok::Str(s) => {
                self.advance();
                Ok(Value::Str(s))
            }
            Tok::Sym(s) if s == "-" => {
                self.advance();
                match self.expr()? {
                    Value::Number(v) => Ok(Value::Number(-v)),
                    _ => Err("sinal de menos só vale para número".into()),
                }
            }
            Tok::Sym(s) if s == "{" => self.table(),
            Tok::Sym(s) if s == "(" => {
                self.advance();
                let v = self.expr()?;
                self.expect_sym(")")?;
                Ok(v)
            }
            _ => Err("valor esperado".into()),
        }
    }

    /// A name, possibly followed by fields and indexes, and possibly a call.
    fn name_expr(&mut self) -> PResult<Value> {
        let base = self.name()?;
        let mut path = base.clone();
        let mut value = self.lookup(&base);
        loop {
            if self.at_sym(".") {
                self.advance();
                let f = self.name()?;
                path = format!("{path}.{f}");
                value = field_of(&value, &Key::Str(f));
            } else if self.at_sym("[") {
                self.advance();
                let key = self.key_expr()?;
                self.expect_sym("]")?;
                path.push_str("[]");
                value = field_of(&value, &key);
            } else {
                break;
            }
        }
        if self.at_sym(":") {
            self.advance();
            let m = self.name()?;
            let call = self.call_args(format!("{path}:{m}"))?;
            self.calls.push(call.clone());
            return Ok(Value::Call(call));
        }
        if self.at_sym("(") || self.at_sym("{") || matches!(self.peek(), Tok::Str(_)) {
            let call = self.call_args(path)?;
            self.calls.push(call.clone());
            return Ok(Value::Call(call));
        }
        Ok(value)
    }

    fn lookup(&self, name: &str) -> Value {
        self.locals.get(name).or_else(|| self.globals.get(name)).cloned().unwrap_or(Value::Unknown)
    }

    fn table(&mut self) -> PResult<Value> {
        self.expect_sym("{")?;
        let mut t = Table::default();
        let mut next_index: i64 = 1;
        while !self.at_sym("}") {
            if self.at_sym("[") {
                self.advance();
                let key = self.key_expr()?;
                self.expect_sym("]")?;
                self.expect_sym("=")?;
                let v = self.expr()?;
                t.set(key, v);
            } else if matches!(self.peek(), Tok::Name(_)) && matches!(self.peek_at(1), Tok::Sym(s) if s == "=") {
                let k = self.name()?;
                self.advance();
                let v = self.expr()?;
                t.set(Key::Str(k), v);
            } else {
                let v = self.expr()?;
                t.set(Key::Int(next_index), v);
                next_index += 1;
            }
            if self.at_sym(",") || self.at_sym(";") {
                self.advance();
            } else if !self.at_sym("}") {
                return Err("esperado ',' ou '}' na tabela".into());
            }
        }
        self.advance();
        Ok(Value::Table(t))
    }
}

fn field_of(base: &Value, key: &Key) -> Value {
    match base {
        Value::Table(t) => t.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or(Value::Nil),
        _ => Value::Unknown,
    }
}

fn set_path(slot: &mut Value, segs: &[Seg], value: Value) -> PResult<()> {
    let Value::Table(table) = slot else {
        return Err("alvo de atribuição não é tabela".into());
    };
    let (first, rest) = segs.split_first().expect("caller passes at least one segment");
    let key = match first {
        Seg::Field(f) => Key::Str(f.clone()),
        Seg::Index(k) => k.clone(),
    };
    if rest.is_empty() {
        table.set(key, value);
        return Ok(());
    }
    match table.entries.iter_mut().find(|(k, _)| *k == key) {
        Some((_, inner)) => set_path(inner, rest, value),
        None => Err("tabela intermediária não existe".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_one(src: &str) -> (Script, Vec<Skipped>) {
        let mut s = Script::new();
        let skipped = s.run(src).expect("should lex");
        (s, skipped)
    }

    fn num(v: &Value) -> f64 {
        v.as_number().expect("number")
    }

    #[test]
    fn reads_named_positional_and_bracket_keys() {
        let (s, skipped) = run_one(
            "local t = { id = 6, [7] = 'seven', 'a', \"b\\n\", -3.5, true, nil }\n\
             local e = {}\n\
             X = t\n",
        );
        assert!(skipped.is_empty(), "{skipped:?}");
        let t = s.path("X").and_then(Value::as_table).expect("table");
        assert_eq!(t.get("id").and_then(Value::as_int), Some(6));
        assert_eq!(t.index(7).and_then(Value::as_str), Some("seven"));
        assert_eq!(t.index(1).and_then(Value::as_str), Some("a"));
        assert_eq!(t.index(2).and_then(Value::as_str), Some("b\n"));
        assert_eq!(num(t.index(3).unwrap()), -3.5);
        assert_eq!(t.index(4).and_then(Value::as_bool), Some(true));
        assert_eq!(t.index(5), Some(&Value::Nil));
        assert_eq!(t.positional().len(), 5);
    }

    #[test]
    fn comments_of_both_kinds_and_annotations_are_ignored() {
        let src = "---@type number\n-- plain\nA = 1 --trailing\n--[[ block\n A = 99 ]]\nB = 2\n";
        let (s, skipped) = run_one(src);
        assert!(skipped.is_empty());
        assert_eq!(num(s.global("A").unwrap()), 1.0);
        assert_eq!(num(s.global("B").unwrap()), 2.0);
    }

    #[test]
    fn hex_and_exponent_numbers() {
        let (s, _) = run_one("A = 0x1F\nB = 2.5e2\nC = .5\n");
        assert_eq!(num(s.global("A").unwrap()), 31.0);
        assert_eq!(num(s.global("B").unwrap()), 250.0);
        assert_eq!(num(s.global("C").unwrap()), 0.5);
    }

    #[test]
    fn a_call_kept_in_a_local_collects_the_fields_the_file_sets_on_it() {
        let mut s = Script::new();
        let skipped = s
            .run("local map = MapDef(7, 'x')\nmap.mobGroupsCount = 0\nmap.allowedMobGrades = { {1, 2} }\nmap.a.b = 1\n")
            .unwrap();
        assert_eq!(skipped.len(), 1, "only the nested field is refused: {skipped:?}");
        let built: Vec<&Built> = s.built("MapDef").collect();
        assert_eq!(built.len(), 1);
        assert_eq!(built[0].call.args[0].as_int(), Some(7));
        assert_eq!(built[0].fields.get("mobGroupsCount").and_then(Value::as_int), Some(0));
        assert!(built[0].fields.get("allowedMobGrades").and_then(Value::as_table).is_some());
        assert!(built[0].fields.get("mobGroupsMaxSize").is_none(), "unset fields are absent");
    }

    #[test]
    fn globals_carry_to_the_next_file_and_locals_do_not() {
        let mut s = Script::new();
        s.run("MinerJob = 24\nlocal toolType = 21\n").unwrap();
        let skipped = s.run("local jobID = MinerJob\nR = {jobID, toolType}\n").unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        let r = s.global("R").and_then(Value::as_table).unwrap();
        assert_eq!(r.index(1).and_then(Value::as_int), Some(24));
        assert_eq!(r.index(2), Some(&Value::Unknown), "toolType is local to the first file");
    }

    #[test]
    fn dotted_targets_build_tables_and_calls_are_recorded() {
        let mut s = Script::new();
        s.run("Objects = {}\nResourceObjectType = 1\n").unwrap();
        s.run("Objects.Ash = RegisterIODef(1, ResourceObjectType, {6})\n").unwrap();
        let ash = s.path("Objects.Ash").and_then(Value::as_call).expect("call value");
        assert_eq!(ash.name, "RegisterIODef");
        assert_eq!(ash.args[0].as_int(), Some(1));
        assert_eq!(ash.args[1].as_int(), Some(1));
        assert_eq!(ash.args[2].as_table().unwrap().positional()[0].as_int(), Some(6));
        assert_eq!(s.calls("RegisterIODef").count(), 1);
    }

    #[test]
    fn statement_calls_record_method_syntax_and_arguments() {
        let (s, skipped) = run_one("registerThing(7, {toolType = 19})\nWorld:delayForMs(5, nothing)\n");
        assert!(skipped.is_empty(), "{skipped:?}");
        let c = s.calls("registerThing").next().unwrap();
        assert_eq!(c.args[0].as_int(), Some(7));
        assert_eq!(c.args[1].as_table().unwrap().get("toolType").and_then(Value::as_int), Some(19));
        let d = s.calls("World:delayForMs").next().unwrap();
        assert_eq!(d.args[1], Value::Unknown);
        assert_eq!(d.line, 2);
    }

    #[test]
    fn function_bodies_and_loops_are_skipped_not_read() {
        let src = "local function f(a)\n  if a then return 1 end\n  local x = 2\nend\n\
                   for _, v in pairs(T) do\n  print(v)\nend\n\
                   local g = function(p) return p end\n\
                   while W do\n  do X = 1 end\nend\n\
                   AFTER = 'yes'\n";
        let (s, skipped) = run_one(src);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(s.global("AFTER").and_then(Value::as_str), Some("yes"));
        assert!(s.global("X").is_none(), "statements inside skipped blocks are not run");
        assert!(s.calls("print").next().is_none());
    }

    #[test]
    fn unknown_operator_is_reported_and_reading_resumes() {
        let src = "A = 1 + 2\nB = 3\nC = {\n  x = 1 + 1,\n  y = 2,\n}\nD = 4\n";
        let (s, skipped) = run_one(src);
        assert_eq!(skipped.len(), 2, "{skipped:?}");
        assert_eq!(skipped[0].line, 1);
        assert_eq!(skipped[1].line, 3);
        assert_eq!(num(s.global("B").unwrap()), 3.0);
        assert_eq!(num(s.global("D").unwrap()), 4.0);
        assert!(s.global("A").is_none());
    }

    #[test]
    fn index_assignment_and_key_from_a_name() {
        let src = "States = { READY = 'ready', IN_USE = 'inuse' }\n\
                   Table = {}\n\
                   Table[States.READY] = 5\n\
                   Table[1] = 0\n\
                   Keyed = { [States.READY] = {frame = 1}, [2] = 'two' }\n";
        let (s, skipped) = run_one(src);
        assert!(skipped.is_empty(), "{skipped:?}");
        let t = s.global("Table").and_then(Value::as_table).unwrap();
        assert_eq!(t.get("ready").and_then(Value::as_int), Some(5));
        assert_eq!(t.index(1).and_then(Value::as_int), Some(0));
        let k = s.global("Keyed").and_then(Value::as_table).unwrap();
        assert_eq!(k.get("ready").and_then(Value::as_table).unwrap().get("frame").and_then(Value::as_int), Some(1));
        assert_eq!(k.index(2).and_then(Value::as_str), Some("two"));
    }

    #[test]
    fn unclosed_string_refuses_the_file() {
        let mut s = Script::new();
        let err = s.run("A = 'nunca fecha\nB = 2\n").unwrap_err();
        assert_eq!(err.line, 1);
    }

    #[test]
    fn unclosed_block_comment_refuses_the_file() {
        let mut s = Script::new();
        assert!(s.run("A = 1\n--[[ sem fim\n").is_err());
    }

    #[test]
    fn unknown_names_are_unknown_not_errors() {
        let (s, skipped) = run_one("A = Missing.Field\nB = Missing(1)\n");
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(s.global("A"), Some(&Value::Unknown));
        assert!(s.calls("Missing").next().is_some());
    }

    #[test]
    fn negative_numbers_and_as_int() {
        let (s, _) = run_one("A = -1\nB = 2.5\n");
        assert_eq!(s.global("A").and_then(Value::as_int), Some(-1));
        assert_eq!(s.global("B").and_then(Value::as_int), None);
    }

    #[test]
    fn a_dotted_path_on_a_missing_table_is_skipped_with_a_message() {
        let (s, skipped) = run_one("Nope.Field = 1\nOK = 2\n");
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].message.contains("Nope"));
        assert_eq!(num(s.global("OK").unwrap()), 2.0);
    }
}
