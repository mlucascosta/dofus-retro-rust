use std::collections::BTreeMap;
use std::fmt;

/// Value produced by the code of a data file.
#[derive(Debug, Clone, PartialEq)]
pub enum AvmValue {
    Undefined,
    Null,
    Bool(bool),
    Int(i32),
    Number(f64),
    Text(String),
    List(Vec<AvmValue>),
    /// Object with text keys (numbers become text, as in the source language).
    Object(BTreeMap<String, AvmValue>),
}

impl AvmValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            AvmValue::Text(s) => Some(s),
            _ => None,
        }
    }

    /// Integer, accepting a number without fraction and numeric text.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            AvmValue::Int(i) => Some(i64::from(*i)),
            AvmValue::Number(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => Some(*n as i64),
            AvmValue::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            AvmValue::Bool(b) => Some(*b),
            AvmValue::Int(i) => Some(*i != 0),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, AvmValue>> {
        match self {
            AvmValue::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[AvmValue]> {
        match self {
            AvmValue::List(l) => Some(l),
            _ => None,
        }
    }

    /// Field of an object (or `None` if it is not an object or lacks the field).
    pub fn field(&self, key: &str) -> Option<&AvmValue> {
        self.as_object().and_then(|o| o.get(key))
    }

    /// Text used as object key (rule of the source language).
    pub fn as_key(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for AvmValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AvmValue::Undefined => f.write_str("undefined"),
            AvmValue::Null => f.write_str("null"),
            AvmValue::Bool(b) => write!(f, "{b}"),
            AvmValue::Int(i) => write!(f, "{i}"),
            AvmValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
            AvmValue::Number(n) => write!(f, "{n}"),
            AvmValue::Text(s) => f.write_str(s),
            AvmValue::List(l) => {
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{v}")?;
                }
                Ok(())
            }
            AvmValue::Object(_) => f.write_str("[object Object]"),
        }
    }
}
