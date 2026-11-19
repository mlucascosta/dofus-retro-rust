use std::collections::BTreeMap;
use std::fmt;

/// Valor produzido pelo código de um arquivo de dados.
#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Indefinido,
    Nulo,
    Booleano(bool),
    Inteiro(i32),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    /// Objeto com chaves em texto (números viram texto, como na linguagem de origem).
    Objeto(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }

    /// Inteiro, aceitando número sem parte fracionária e texto numérico.
    pub fn como_inteiro(&self) -> Option<i64> {
        match self {
            Valor::Inteiro(i) => Some(i64::from(*i)),
            Valor::Numero(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => Some(*n as i64),
            Valor::Texto(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn como_booleano(&self) -> Option<bool> {
        match self {
            Valor::Booleano(b) => Some(*b),
            Valor::Inteiro(i) => Some(*i != 0),
            _ => None,
        }
    }

    pub fn como_objeto(&self) -> Option<&BTreeMap<String, Valor>> {
        match self {
            Valor::Objeto(o) => Some(o),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> Option<&[Valor]> {
        match self {
            Valor::Lista(l) => Some(l),
            _ => None,
        }
    }

    /// Campo de um objeto (ou `None` se não é objeto ou não tem o campo).
    pub fn campo(&self, chave: &str) -> Option<&Valor> {
        self.como_objeto().and_then(|o| o.get(chave))
    }

    /// Texto usado como chave de objeto (regra da linguagem de origem).
    pub fn como_chave(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Valor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Valor::Indefinido => f.write_str("undefined"),
            Valor::Nulo => f.write_str("null"),
            Valor::Booleano(b) => write!(f, "{b}"),
            Valor::Inteiro(i) => write!(f, "{i}"),
            Valor::Numero(n) if n.fract() == 0.0 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
            Valor::Numero(n) => write!(f, "{n}"),
            Valor::Texto(s) => f.write_str(s),
            Valor::Lista(l) => {
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{v}")?;
                }
                Ok(())
            }
            Valor::Objeto(_) => f.write_str("[object Object]"),
        }
    }
}
