//! Streaming reader for the MySQL dump format.
//!
//! The reader knows only the statements the importer needs: `INSERT` with one or more value tuples, `UPDATE` with a
//! filter of equalities, `CREATE TABLE` (for the column order) and `DROP TABLE`. Every other statement is skipped.
//! It reads through any `BufRead` and keeps one statement in memory at a time. Inserts into tables the caller does
//! not want are skipped without building their rows.

use std::collections::HashMap;
use std::fmt;
use std::io::BufRead;

/// A value of a dump row.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl Value {
    /// The value as the text a data file shows it; `None` for `NULL`.
    pub fn to_text(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::Int(n) => Some(n.to_string()),
            Value::Real(r) => Some(r.to_string()),
            Value::Text(s) => Some(s.clone()),
        }
    }

    /// The value as an integer: integers as they are, text that is a whole number. `None` otherwise.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            Value::Text(s) => s.trim().parse().ok(),
            Value::Null | Value::Real(_) => None,
        }
    }
}

/// A statement the reader understood, or a skipped one.
#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    /// `INSERT INTO table (columns) VALUES (...), (...);`. The columns are always named, in the order of the values.
    Insert { table: String, columns: Vec<String>, rows: Vec<Vec<Value>> },
    /// `UPDATE table SET column = value, ... WHERE column = value AND ...;`.
    Update { table: String, set: Vec<(String, Value)>, filter: Vec<(String, Value)> },
    /// `CREATE TABLE table (...);`, with the names of its columns in order.
    Create { table: String, columns: Vec<String> },
    /// `DROP TABLE table;`.
    Drop { table: String },
    /// A statement the reader does not read: an insert into a table the caller did not ask for, or any other kind.
    Skipped { keyword: String, table: Option<String> },
}

/// A reading error, with the line of the input where it was found (counted from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlError {
    pub line: u64,
    pub message: String,
}

impl fmt::Display for SqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for SqlError {}

type Result<T> = std::result::Result<T, SqlError>;

/// The column names of the tables the reader has seen in `CREATE TABLE`.
pub type Columns = HashMap<String, Vec<String>>;

/// Words that start a table constraint, not a column, inside `CREATE TABLE`.
const CONSTRAINT_WORDS: &[&str] =
    &["PRIMARY", "UNIQUE", "KEY", "INDEX", "CONSTRAINT", "FULLTEXT", "SPATIAL", "FOREIGN", "CHECK"];

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// A bare word: a keyword or an unquoted name.
    Word(String),
    /// A back-quoted identifier.
    Ident(String),
    /// A quoted string, escapes already resolved.
    Text(String),
    Int(i64),
    Real(f64),
    LParen,
    RParen,
    Comma,
    Semi,
    Eq,
    Dot,
    /// Punctuation the reader does not use; the parser rejects it where it appears.
    Other(char),
    End,
}

/// Reads statements from a dump, one at a time.
pub struct Reader<R: BufRead> {
    input: R,
    line: u64,
    pending: Option<Token>,
    columns: Columns,
    wanted: Box<dyn Fn(&str) -> bool>,
}

impl<R: BufRead> Reader<R> {
    /// A reader that returns the rows of every table.
    pub fn new(input: R) -> Self {
        Reader::with_columns(input, Columns::new(), |_| true)
    }

    /// A reader that returns rows only of the tables `wanted` accepts. Rows of other tables are skipped as they are
    /// read. `columns` carries the table definitions of the earlier files of the same dump.
    pub fn with_columns(input: R, columns: Columns, wanted: impl Fn(&str) -> bool + 'static) -> Self {
        Reader { input, line: 1, pending: None, columns, wanted: Box::new(wanted) }
    }

    /// The table definitions seen so far, to hand to the reader of the next file.
    pub fn into_columns(self) -> Columns {
        self.columns
    }

    /// The next statement, or `None` at the end of the input.
    pub fn next_statement(&mut self) -> Result<Option<Statement>> {
        loop {
            let token = self.next_token()?;
            let keyword = match token {
                Token::End => return Ok(None),
                Token::Semi => continue,
                Token::Word(word) => word.to_ascii_uppercase(),
                other => return Err(self.error(format!("expected a statement, found {}", describe(&other)))),
            };
            let statement = match keyword.as_str() {
                "INSERT" => self.insert()?,
                "UPDATE" => self.update()?,
                "CREATE" => self.create()?,
                "DROP" => self.drop_table()?,
                _ => {
                    self.skip_to_semicolon()?;
                    Statement::Skipped { keyword, table: None }
                }
            };
            return Ok(Some(statement));
        }
    }

    fn error(&self, message: impl Into<String>) -> SqlError {
        SqlError { line: self.line, message: message.into() }
    }

    // ----- byte level ---------------------------------------------------------------------------------------------

    fn peek_byte(&mut self) -> Result<Option<u8>> {
        let line = self.line;
        let buffer = self.input.fill_buf().map_err(|e| SqlError { line, message: format!("read failed: {e}") })?;
        Ok(buffer.first().copied())
    }

    fn take_byte(&mut self) -> Result<Option<u8>> {
        let byte = self.peek_byte()?;
        if let Some(b) = byte {
            self.input.consume(1);
            if b == b'\n' {
                self.line += 1;
            }
        }
        Ok(byte)
    }

    // ----- tokens -------------------------------------------------------------------------------------------------

    fn next_token(&mut self) -> Result<Token> {
        if let Some(token) = self.pending.take() {
            return Ok(token);
        }
        self.lex()
    }

    fn peek_token(&mut self) -> Result<&Token> {
        if self.pending.is_none() {
            let token = self.lex()?;
            self.pending = Some(token);
        }
        Ok(self.pending.as_ref().expect("pending token was just set"))
    }

    fn lex(&mut self) -> Result<Token> {
        loop {
            let Some(b) = self.take_byte()? else {
                return Ok(Token::End);
            };
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => continue,
                b'#' => self.skip_line()?,
                b'-' => match self.peek_byte()? {
                    Some(b'-') => self.skip_line()?,
                    Some(d) if d.is_ascii_digit() => return self.lex_number(true),
                    _ => return Ok(Token::Other('-')),
                },
                b'/' => match self.peek_byte()? {
                    Some(b'*') => {
                        self.take_byte()?;
                        self.skip_block_comment()?;
                    }
                    _ => return Ok(Token::Other('/')),
                },
                b'\'' | b'"' => return Ok(Token::Text(self.lex_quoted(b)?)),
                b'`' => return Ok(Token::Ident(self.lex_backquoted()?)),
                b'(' => return Ok(Token::LParen),
                b')' => return Ok(Token::RParen),
                b',' => return Ok(Token::Comma),
                b';' => return Ok(Token::Semi),
                b'=' => return Ok(Token::Eq),
                b'.' => return Ok(Token::Dot),
                d if d.is_ascii_digit() => return self.lex_number_from(d, false),
                w if w.is_ascii_alphabetic() || w == b'_' || w == b'$' => {
                    return Ok(Token::Word(self.lex_word(w)?));
                }
                other => return Ok(Token::Other(other as char)),
            }
        }
    }

    fn skip_line(&mut self) -> Result<()> {
        while let Some(b) = self.take_byte()? {
            if b == b'\n' {
                break;
            }
        }
        Ok(())
    }

    fn skip_block_comment(&mut self) -> Result<()> {
        let mut previous = 0u8;
        loop {
            let Some(b) = self.take_byte()? else {
                return Err(self.error("unterminated comment"));
            };
            if previous == b'*' && b == b'/' {
                return Ok(());
            }
            previous = b;
        }
    }

    fn lex_word(&mut self, first: u8) -> Result<String> {
        let mut word = vec![first];
        while let Some(b) = self.peek_byte()? {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' {
                word.push(b);
                self.input.consume(1);
            } else {
                break;
            }
        }
        Ok(String::from_utf8(word).expect("ASCII word characters"))
    }

    fn lex_number(&mut self, negative: bool) -> Result<Token> {
        let Some(first) = self.take_byte()? else {
            return Err(self.error("number expected"));
        };
        self.lex_number_from(first, negative)
    }

    /// Reads the rest of a number whose first digit is `first`. Digits, one decimal point and an exponent make a
    /// real; anything else makes an integer.
    fn lex_number_from(&mut self, first: u8, negative: bool) -> Result<Token> {
        let mut text = String::new();
        if negative {
            text.push('-');
        }
        text.push(first as char);
        let mut real = false;
        let mut exponent = false;
        while let Some(b) = self.peek_byte()? {
            let accept = match b {
                b'0'..=b'9' => true,
                b'.' if !real && !exponent => {
                    real = true;
                    true
                }
                b'e' | b'E' if !exponent => {
                    exponent = true;
                    real = true;
                    true
                }
                b'+' | b'-' if text.ends_with(['e', 'E']) => true,
                _ => false,
            };
            if !accept {
                break;
            }
            text.push(b as char);
            self.input.consume(1);
        }
        if let Some(b) = self.peek_byte()? {
            if b.is_ascii_alphabetic() || b == b'_' {
                return Err(self.error(format!("bad number {text}{}", b as char)));
            }
        }
        if real {
            text.parse::<f64>().map(Token::Real).map_err(|_| self.error(format!("bad number {text}")))
        } else {
            text.parse::<i64>().map(Token::Int).map_err(|_| self.error(format!("number out of range {text}")))
        }
    }

    /// Reads a quoted string whose opening quote is `quote`. A doubled quote stands for one quote; a backslash
    /// escapes the next byte, with the MySQL control escapes resolved.
    fn lex_quoted(&mut self, quote: u8) -> Result<String> {
        let mut bytes = Vec::new();
        loop {
            let Some(b) = self.take_byte()? else {
                return Err(self.error("unterminated string"));
            };
            if b == quote {
                if self.peek_byte()? == Some(quote) {
                    self.input.consume(1);
                    bytes.push(quote);
                    continue;
                }
                break;
            }
            if b == b'\\' {
                let Some(e) = self.take_byte()? else {
                    return Err(self.error("unterminated string"));
                };
                bytes.push(match e {
                    b'0' => 0,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'b' => 8,
                    b'Z' => 26,
                    other => other,
                });
                continue;
            }
            bytes.push(b);
        }
        String::from_utf8(bytes).map_err(|_| self.error("string is not valid UTF-8"))
    }

    fn lex_backquoted(&mut self) -> Result<String> {
        let mut bytes = Vec::new();
        loop {
            let Some(b) = self.take_byte()? else {
                return Err(self.error("unterminated identifier"));
            };
            if b == b'`' {
                if self.peek_byte()? == Some(b'`') {
                    self.input.consume(1);
                    bytes.push(b'`');
                    continue;
                }
                break;
            }
            bytes.push(b);
        }
        String::from_utf8(bytes).map_err(|_| self.error("identifier is not valid UTF-8"))
    }

    // ----- skipping -----------------------------------------------------------------------------------------------

    /// Consumes the input up to the semicolon that ends the statement, without building tokens. Quoted strings and
    /// identifiers are respected, so a semicolon inside them does not end the statement.
    fn skip_to_semicolon(&mut self) -> Result<()> {
        if let Some(token) = self.pending.take() {
            if token == Token::Semi {
                return Ok(());
            }
        }
        let mut quote: Option<u8> = None;
        let mut escaped = false;
        loop {
            let Some(b) = self.take_byte()? else {
                return Err(self.error("statement ends without ';'"));
            };
            match quote {
                Some(q) => {
                    if escaped {
                        escaped = false;
                    } else if b == b'\\' && q != b'`' {
                        escaped = true;
                    } else if b == q {
                        quote = None;
                    }
                }
                None => match b {
                    b'\'' | b'"' | b'`' => quote = Some(b),
                    b';' => return Ok(()),
                    _ => {}
                },
            }
        }
    }

    // ----- statements ---------------------------------------------------------------------------------------------

    fn expect_semicolon(&mut self) -> Result<()> {
        match self.next_token()? {
            Token::Semi => Ok(()),
            other => Err(self.error(format!("expected ';', found {}", describe(&other)))),
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<()> {
        match self.next_token()? {
            Token::Word(w) if w.eq_ignore_ascii_case(expected) => Ok(()),
            other => Err(self.error(format!("expected {expected}, found {}", describe(&other)))),
        }
    }

    fn expect(&mut self, expected: Token) -> Result<()> {
        let found = self.next_token()?;
        if found == expected {
            Ok(())
        } else {
            Err(self.error(format!("expected {}, found {}", describe(&expected), describe(&found))))
        }
    }

    fn name(&mut self) -> Result<String> {
        match self.next_token()? {
            Token::Ident(n) | Token::Word(n) => Ok(n),
            other => Err(self.error(format!("expected a name, found {}", describe(&other)))),
        }
    }

    /// A table name, with an optional database prefix (`db`.`table`), which is dropped.
    fn table_name(&mut self) -> Result<String> {
        let first = self.name()?;
        if *self.peek_token()? == Token::Dot {
            self.next_token()?;
            return self.name();
        }
        Ok(first)
    }

    fn insert(&mut self) -> Result<Statement> {
        let mut token = self.next_token()?;
        if matches!(&token, Token::Word(w) if w.eq_ignore_ascii_case("IGNORE")) {
            return Err(self.error("INSERT IGNORE is not supported"));
        }
        if matches!(&token, Token::Word(w) if w.eq_ignore_ascii_case("INTO")) {
            token = self.next_token()?;
        }
        let table = match token {
            Token::Ident(n) | Token::Word(n) => n,
            other => return Err(self.error(format!("expected a table name, found {}", describe(&other)))),
        };
        let table = if *self.peek_token()? == Token::Dot {
            self.next_token()?;
            self.name()?
        } else {
            table
        };

        if !(self.wanted)(&table) {
            self.skip_to_semicolon()?;
            return Ok(Statement::Skipped { keyword: "INSERT".to_string(), table: Some(table) });
        }

        let listed = if *self.peek_token()? == Token::LParen {
            self.next_token()?;
            let mut names = vec![self.name()?];
            loop {
                match self.next_token()? {
                    Token::Comma => names.push(self.name()?),
                    Token::RParen => break,
                    other => {
                        return Err(self.error(format!("expected ',' or ')', found {}", describe(&other))));
                    }
                }
            }
            Some(names)
        } else {
            None
        };

        match self.next_token()? {
            Token::Word(w) if w.eq_ignore_ascii_case("VALUES") || w.eq_ignore_ascii_case("VALUE") => {}
            other => return Err(self.error(format!("expected VALUES, found {}", describe(&other)))),
        }

        let columns =
            match listed {
                Some(names) => names,
                None => self.columns.get(&table).cloned().ok_or_else(|| {
                    self.error(format!("table {table} has no column list and no CREATE TABLE before it"))
                })?,
            };

        let mut rows = Vec::new();
        loop {
            self.expect(Token::LParen)?;
            let mut row = Vec::with_capacity(columns.len());
            loop {
                row.push(self.value()?);
                match self.next_token()? {
                    Token::Comma => continue,
                    Token::RParen => break,
                    other => {
                        return Err(self.error(format!("expected ',' or ')', found {}", describe(&other))));
                    }
                }
            }
            if row.len() != columns.len() {
                return Err(self.error(format!(
                    "row of {table} has {} values for {} columns",
                    row.len(),
                    columns.len()
                )));
            }
            rows.push(row);
            match self.next_token()? {
                Token::Comma => continue,
                Token::Semi => break,
                other => return Err(self.error(format!("expected ',' or ';', found {}", describe(&other)))),
            }
        }
        Ok(Statement::Insert { table, columns, rows })
    }

    fn value(&mut self) -> Result<Value> {
        match self.next_token()? {
            Token::Text(s) => Ok(Value::Text(s)),
            Token::Int(n) => Ok(Value::Int(n)),
            Token::Real(r) => Ok(Value::Real(r)),
            Token::Word(w) if w.eq_ignore_ascii_case("NULL") => Ok(Value::Null),
            Token::Word(w) if w.eq_ignore_ascii_case("TRUE") => Ok(Value::Int(1)),
            Token::Word(w) if w.eq_ignore_ascii_case("FALSE") => Ok(Value::Int(0)),
            // A character set introducer such as `_utf8mb4'text'`: the string after it is the value.
            Token::Word(w) if w.starts_with('_') => self.value(),
            other => Err(self.error(format!("unsupported value {}", describe(&other)))),
        }
    }

    /// `column = value` pairs of an `UPDATE` (the list) or of its `WHERE` (joined by `AND`).
    fn assignment(&mut self) -> Result<(String, Value)> {
        let column = self.name()?;
        self.expect(Token::Eq)?;
        let value = self.value()?;
        Ok((column, value))
    }

    fn update(&mut self) -> Result<Statement> {
        let table = self.table_name()?;
        self.expect_word("SET")?;
        let mut set = vec![self.assignment()?];
        let mut filter = Vec::new();
        loop {
            match self.next_token()? {
                Token::Comma => set.push(self.assignment()?),
                Token::Semi => break,
                Token::Word(w) if w.eq_ignore_ascii_case("WHERE") => {
                    filter = self.where_clause()?;
                    self.expect_semicolon()?;
                    break;
                }
                other => {
                    return Err(self.error(format!("unsupported UPDATE clause at {}", describe(&other))));
                }
            }
        }
        Ok(Statement::Update { table, set, filter })
    }

    /// Equalities joined by `AND`, optionally in parentheses. The closing semicolon is left to the caller.
    fn where_clause(&mut self) -> Result<Vec<(String, Value)>> {
        let parenthesised = *self.peek_token()? == Token::LParen;
        if parenthesised {
            self.next_token()?;
        }
        let mut filter = Vec::new();
        loop {
            let column = self.name()?;
            if self.next_token()? != Token::Eq {
                return Err(self.error("unsupported WHERE clause: only column = value conditions"));
            }
            filter.push((column, self.value()?));
            match self.next_token()? {
                Token::Word(w) if w.eq_ignore_ascii_case("AND") => continue,
                Token::RParen if parenthesised => {
                    break;
                }
                Token::Semi if !parenthesised => {
                    self.pending = Some(Token::Semi);
                    break;
                }
                other => {
                    return Err(self.error(format!("unsupported WHERE clause at {}", describe(&other))));
                }
            }
        }
        Ok(filter)
    }

    fn create(&mut self) -> Result<Statement> {
        match self.next_token()? {
            Token::Word(w) if w.eq_ignore_ascii_case("TABLE") => {}
            _ => {
                self.skip_to_semicolon()?;
                return Ok(Statement::Skipped { keyword: "CREATE".to_string(), table: None });
            }
        }
        if let Token::Word(w) = self.peek_token()? {
            if w.eq_ignore_ascii_case("IF") {
                self.next_token()?;
                self.expect_word("NOT")?;
                self.expect_word("EXISTS")?;
            }
        }
        let table = self.table_name()?;
        self.expect(Token::LParen)?;

        let mut columns = Vec::new();
        let mut depth = 1usize;
        let mut item_start = true;
        while depth > 0 {
            let token = self.next_token()?;
            match token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                Token::Comma if depth == 1 => item_start = true,
                Token::End => return Err(self.error(format!("CREATE TABLE {table} ends early"))),
                Token::Ident(name) if depth == 1 && item_start => {
                    columns.push(name);
                    item_start = false;
                }
                Token::Word(word) if depth == 1 && item_start => {
                    if !CONSTRAINT_WORDS.contains(&word.to_ascii_uppercase().as_str()) {
                        columns.push(word);
                    }
                    item_start = false;
                }
                _ => {
                    if depth == 1 {
                        item_start = false;
                    }
                }
            }
        }
        self.skip_to_semicolon()?;
        if !columns.is_empty() {
            self.columns.insert(table.clone(), columns.clone());
        }
        Ok(Statement::Create { table, columns })
    }

    fn drop_table(&mut self) -> Result<Statement> {
        match self.next_token()? {
            Token::Word(w) if w.eq_ignore_ascii_case("TABLE") => {}
            _ => {
                self.skip_to_semicolon()?;
                return Ok(Statement::Skipped { keyword: "DROP".to_string(), table: None });
            }
        }
        if let Token::Word(w) = self.peek_token()? {
            if w.eq_ignore_ascii_case("IF") {
                self.next_token()?;
                self.expect_word("EXISTS")?;
            }
        }
        let table = self.table_name()?;
        self.expect_semicolon()?;
        Ok(Statement::Drop { table })
    }
}

fn describe(token: &Token) -> String {
    match token {
        Token::Word(w) => format!("'{w}'"),
        Token::Ident(n) => format!("`{n}`"),
        Token::Text(_) => "a string".to_string(),
        Token::Int(n) => n.to_string(),
        Token::Real(r) => r.to_string(),
        Token::LParen => "'('".to_string(),
        Token::RParen => "')'".to_string(),
        Token::Comma => "','".to_string(),
        Token::Semi => "';'".to_string(),
        Token::Eq => "'='".to_string(),
        Token::Dot => "'.'".to_string(),
        Token::Other(c) => format!("'{c}'"),
        Token::End => "the end of the input".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(sql: &str) -> Result<Vec<Statement>> {
        let mut reader = Reader::new(sql.as_bytes());
        let mut out = Vec::new();
        while let Some(s) = reader.next_statement()? {
            out.push(s);
        }
        Ok(out)
    }

    fn rows_of(sql: &str) -> Vec<Vec<Value>> {
        let inserts: Vec<Vec<Vec<Value>>> = read_all(sql)
            .unwrap()
            .into_iter()
            .filter_map(|s| match s {
                Statement::Insert { rows, .. } => Some(rows),
                _ => None,
            })
            .collect();
        inserts.into_iter().flatten().collect()
    }

    fn text(s: &str) -> Value {
        Value::Text(s.to_string())
    }

    /// A `CREATE TABLE` for `table` with `width` columns, so that inserts without a column list can be read.
    fn define(table: &str, width: usize) -> String {
        let cols: Vec<String> = (1..=width).map(|i| format!("`c{i}` int")).collect();
        format!("CREATE TABLE `{table}` ({});\n", cols.join(", "))
    }

    #[test]
    fn quoted_strings_resolve_doubled_quotes_and_backslash_escapes() {
        let sql =
            define("t", 5) + r"INSERT INTO `t` VALUES ('it''s', 'a\'b', 'back\\slash', 'line\nbreak', 'tab\tend');";
        let rows = rows_of(&sql);
        assert_eq!(
            rows,
            vec![vec![text("it's"), text("a'b"), text(r"back\slash"), text("line\nbreak"), text("tab\tend"),]]
        );
    }

    #[test]
    fn semicolons_commas_and_comment_marks_inside_strings_are_data() {
        let sql =
            define("t", 4) + "INSERT INTO `t` VALUES ('a;b,c', '-- not a comment', '/* nor this */', '# nor this');";
        let rows = rows_of(&sql);
        assert_eq!(
            rows,
            vec![vec![text("a;b,c"), text("-- not a comment"), text("/* nor this */"), text("# nor this"),]]
        );
    }

    #[test]
    fn null_integers_negative_numbers_and_reals() {
        let sql = define("t", 7) + "INSERT INTO `t` VALUES (NULL, -1, 0, 1.5, -2.5e3, 7e-1, 12);";
        let rows = rows_of(&sql);
        assert_eq!(
            rows,
            vec![vec![
                Value::Null,
                Value::Int(-1),
                Value::Int(0),
                Value::Real(1.5),
                Value::Real(-2500.0),
                Value::Real(0.7),
                Value::Int(12),
            ]]
        );
    }

    #[test]
    fn multi_row_values_across_lines() {
        let sql = define("t", 2) + "INSERT INTO `t` VALUES (1,'a'),\n(2,NULL),\r\n(3,'x;y');";
        let rows = rows_of(&sql);
        assert_eq!(
            rows,
            vec![vec![Value::Int(1), text("a")], vec![Value::Int(2), Value::Null], vec![Value::Int(3), text("x;y")],]
        );
    }

    #[test]
    fn insert_with_column_list_names_the_columns() {
        let stmts = read_all("INSERT INTO `t` (`b`, `a`) VALUES (1, 2);").unwrap();
        assert_eq!(
            stmts,
            vec![Statement::Insert {
                table: "t".into(),
                columns: vec!["b".into(), "a".into()],
                rows: vec![vec![Value::Int(1), Value::Int(2)]],
            }]
        );
    }

    #[test]
    fn insert_without_column_list_uses_create_table_order() {
        let sql = "CREATE TABLE `t` (`id` int(11) NOT NULL, `name` varchar(9) NOT NULL, PRIMARY KEY (`id`), UNIQUE INDEX `id`(`id`) USING BTREE) ENGINE = MyISAM;\nINSERT INTO `t` VALUES (5, 'five');";
        let stmts = read_all(sql).unwrap();
        assert_eq!(stmts[0], Statement::Create { table: "t".into(), columns: vec!["id".into(), "name".into()] });
        assert_eq!(
            stmts[1],
            Statement::Insert {
                table: "t".into(),
                columns: vec!["id".into(), "name".into()],
                rows: vec![vec![Value::Int(5), text("five")]],
            }
        );
    }

    #[test]
    fn insert_without_definition_is_an_error() {
        let err = read_all("INSERT INTO `nowhere` VALUES (1);").unwrap_err();
        assert!(err.message.contains("no column list"), "{err}");
    }

    #[test]
    fn row_with_wrong_number_of_values_is_an_error() {
        let err = read_all("INSERT INTO `t` (`a`, `b`) VALUES (1, 2),\n(3);").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.message.contains("1 values for 2 columns"), "{err}");
    }

    #[test]
    fn comments_and_session_statements_are_skipped() {
        let sql = define("t", 1)
            + "-- header; still a comment\n/*!40101 SET NAMES utf8 */;\n# hash; comment\nLOCK TABLES `t` WRITE;\nINSERT INTO `t` VALUES (1);\nUNLOCK TABLES;";
        let stmts = read_all(&sql).unwrap();
        assert_eq!(stmts.len(), 4);
        assert!(matches!(stmts[0], Statement::Create { .. }));
        assert_eq!(stmts[1], Statement::Skipped { keyword: "LOCK".into(), table: None });
        assert!(matches!(stmts[2], Statement::Insert { .. }));
        assert_eq!(stmts[3], Statement::Skipped { keyword: "UNLOCK".into(), table: None });
    }

    #[test]
    fn update_with_filter_in_parentheses() {
        let stmts =
            read_all("UPDATE `monsters` SET `id`='9001', `gfxID`='9009', `align`=-1 WHERE (`id`='9001');").unwrap();
        assert_eq!(
            stmts,
            vec![Statement::Update {
                table: "monsters".into(),
                set: vec![
                    ("id".into(), text("9001")),
                    ("gfxID".into(), text("9009")),
                    ("align".into(), Value::Int(-1)),
                ],
                filter: vec![("id".into(), text("9001"))],
            }]
        );
    }

    #[test]
    fn update_with_and_in_filter_and_without_filter() {
        let stmts = read_all("UPDATE `a` SET `x`=1 WHERE `p`=2 AND `q`='z';UPDATE `b` SET `y`=NULL;").unwrap();
        assert_eq!(
            stmts[0],
            Statement::Update {
                table: "a".into(),
                set: vec![("x".into(), Value::Int(1))],
                filter: vec![("p".into(), Value::Int(2)), ("q".into(), text("z"))],
            }
        );
        assert_eq!(
            stmts[1],
            Statement::Update { table: "b".into(), set: vec![("y".into(), Value::Null)], filter: vec![] }
        );
    }

    #[test]
    fn unsupported_update_form_is_an_error_with_its_line() {
        let err = read_all("UPDATE `t` SET `x`=1\nWHERE `id`>2;").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.message.contains("unsupported WHERE clause"), "{err}");
    }

    #[test]
    fn drop_table_is_read_and_other_drops_are_skipped() {
        let stmts = read_all("DROP TABLE IF EXISTS `experience`;\nDROP DATABASE `x`;").unwrap();
        assert_eq!(stmts[0], Statement::Drop { table: "experience".into() });
        assert_eq!(stmts[1], Statement::Skipped { keyword: "DROP".into(), table: None });
    }

    #[test]
    fn create_table_ignores_constraints_and_commas_in_comments() {
        let sql = "CREATE TABLE `m` (\n  `id` int(11) NOT NULL,\n  `stats` text NOT NULL COMMENT 'For,Sag,Int,Cha,Agi',\n  `k` decimal(10,2) DEFAULT 0,\n  PRIMARY KEY (`id`) USING BTREE,\n  KEY `k`(`k`)\n) ENGINE = MyISAM;";
        let stmts = read_all(sql).unwrap();
        assert_eq!(
            stmts,
            vec![Statement::Create { table: "m".into(), columns: vec!["id".into(), "stats".into(), "k".into()] }]
        );
    }

    #[test]
    fn database_prefixed_names_drop_the_prefix() {
        let rows = read_all("INSERT INTO `game`.`t` (`a`) VALUES (1);").unwrap();
        assert!(matches!(&rows[0], Statement::Insert { table, .. } if table == "t"));
    }

    #[test]
    fn charset_introducer_before_a_string_is_accepted() {
        let sql = define("t", 1) + "INSERT INTO `t` VALUES (_utf8mb4'olá');";
        let rows = rows_of(&sql);
        assert_eq!(rows, vec![vec![text("olá")]]);
    }

    #[test]
    fn utf8_text_is_kept_intact() {
        let sql = define("t", 2) + "INSERT INTO `t` VALUES ('Teste d''Élite', 'Ferreiro platinado ');";
        let rows = rows_of(&sql);
        assert_eq!(rows, vec![vec![text("Teste d'Élite"), text("Ferreiro platinado ")]]);
    }

    #[test]
    fn unterminated_string_reports_the_line_where_it_starts_failing() {
        let err = read_all(&(define("t", 2) + "INSERT INTO `t` VALUES (1,\n'open")).unwrap_err();
        assert!(err.message.contains("unterminated string"), "{err}");
        assert_eq!(err.line, 3, "the definition ends its line, so the insert starts on line 2");
    }

    #[test]
    fn statement_without_semicolon_at_the_end_is_an_error() {
        let err = read_all(&(define("t", 1) + "INSERT INTO `t` VALUES (1)")).unwrap_err();
        assert!(err.message.contains("expected ',' or ';'"), "{err}");
    }

    #[test]
    fn filter_skips_rows_of_unwanted_tables_without_reading_them() {
        let sql = define("keep", 1)
            + "INSERT INTO `keep` VALUES (1);\nINSERT INTO `skip` VALUES ('it;s', 'a\\'b', 'not parsed ((');\nINSERT INTO `keep` VALUES (2);";
        let mut reader = Reader::with_columns(sql.as_bytes(), Columns::new(), |t| t == "keep");
        let mut kept = 0;
        let mut skipped = Vec::new();
        while let Some(s) = reader.next_statement().unwrap() {
            match s {
                Statement::Insert { rows, .. } => kept += rows.len(),
                Statement::Skipped { table, .. } => skipped.push(table),
                Statement::Create { .. } => {}
                other => panic!("unexpected {other:?}"),
            }
        }
        assert_eq!(kept, 2);
        assert_eq!(skipped, vec![Some("skip".to_string())]);
    }

    #[test]
    fn reads_correctly_when_the_input_arrives_one_byte_at_a_time() {
        let sql = "CREATE TABLE `t` (`a` int, `b` text);\nINSERT INTO `t` VALUES (1, 'x;\\'y'),(2,'z''');\nUPDATE `t` SET `b`='q' WHERE (`a`=2);";
        let input = std::io::BufReader::with_capacity(1, sql.as_bytes());
        let mut reader = Reader::new(input);
        let mut count = 0;
        while reader.next_statement().unwrap().is_some() {
            count += 1;
        }
        assert_eq!(count, 3);
        let whole: Vec<_> = read_all(sql).unwrap();
        assert_eq!(whole.len(), 3);
    }

    #[test]
    fn column_definitions_carry_over_to_the_next_file() {
        let mut first = Reader::new("CREATE TABLE `t` (`a` int, `b` int);".as_bytes());
        while first.next_statement().unwrap().is_some() {}
        let columns = first.into_columns();
        let mut second = Reader::with_columns("INSERT INTO `t` VALUES (1, 2);".as_bytes(), columns, |_| true);
        match second.next_statement().unwrap().unwrap() {
            Statement::Insert { columns, .. } => assert_eq!(columns, vec!["a".to_string(), "b".to_string()]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn value_helpers_convert_integers_and_numeric_text() {
        assert_eq!(Value::Int(4).as_int(), Some(4));
        assert_eq!(text(" 17 ").as_int(), Some(17));
        assert_eq!(text("1d5").as_int(), None);
        assert_eq!(Value::Null.as_int(), None);
        assert_eq!(Value::Null.to_text(), None);
        assert_eq!(Value::Int(-3).to_text().as_deref(), Some("-3"));
    }
}
