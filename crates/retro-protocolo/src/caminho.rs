//! Alfabeto de 64 símbolos, códigos de célula e direção, e caminhos de movimento.
//!
//! Célula: dois símbolos, o primeiro é célula / 64 e o segundo célula mod 64.
//! Direção: um símbolo, de `a` (0) a `h` (7).
//! Caminho: sequência de passos, cada um com direção + célula (3 símbolos).

use crate::erro::ErroDeProtocolo;
use crate::ids::IdCelula;
use std::fmt;

pub const ALFABETO: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";

pub fn indice_no_alfabeto(c: char) -> Option<usize> {
    match c {
        'a'..='z' => Some(c as usize - 'a' as usize),
        'A'..='Z' => Some(c as usize - 'A' as usize + 26),
        '0'..='9' => Some(c as usize - '0' as usize + 52),
        '-' => Some(62),
        '_' => Some(63),
        _ => None,
    }
}

pub fn codificar_celula(c: IdCelula) -> String {
    let n = c.0 as usize % 4096;
    let mut s = String::with_capacity(2);
    s.push(ALFABETO[n / 64] as char);
    s.push(ALFABETO[n % 64] as char);
    s
}

pub fn decodificar_celula(s: &str) -> Result<IdCelula, ErroDeProtocolo> {
    let mut it = s.chars();
    match (it.next(), it.next(), it.next()) {
        (Some(a), Some(b), None) => {
            let a = indice_no_alfabeto(a).ok_or(ErroDeProtocolo::ForaDoAlfabeto(a))?;
            let b = indice_no_alfabeto(b).ok_or(ErroDeProtocolo::ForaDoAlfabeto(b))?;
            Ok(IdCelula((a * 64 + b) as u16))
        }
        _ => Err(ErroDeProtocolo::malformada(s, "célula precisa de dois símbolos")),
    }
}

/// Uma das 8 direções; no mapa em losango, as pares são diagonais da grade de tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Direcao(u8);

impl Direcao {
    pub fn new(n: u8) -> Option<Self> {
        (n < 8).then_some(Direcao(n))
    }
    pub fn numero(self) -> u8 {
        self.0
    }
    pub fn simbolo(self) -> char {
        ALFABETO[self.0 as usize] as char
    }
    pub fn de_simbolo(c: char) -> Result<Self, ErroDeProtocolo> {
        match indice_no_alfabeto(c) {
            Some(n) if n < 8 => Ok(Direcao(n as u8)),
            _ => Err(ErroDeProtocolo::ForaDoAlfabeto(c)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Passo {
    pub direcao: Direcao,
    pub celula: IdCelula,
}

/// Caminho de movimento. No pedido do cliente, os passos levam até o destino; no aviso do servidor, o primeiro
/// passo é a célula de partida.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Caminho(pub Vec<Passo>);

impl Caminho {
    pub fn ler(s: &str) -> Result<Self, ErroDeProtocolo> {
        let simbolos: Vec<char> = s.chars().collect();
        if simbolos.is_empty() || simbolos.len() % 3 != 0 {
            return Err(ErroDeProtocolo::malformada(s, "caminho precisa de grupos de 3 símbolos"));
        }
        simbolos
            .chunks(3)
            .map(|p| {
                Ok(Passo {
                    direcao: Direcao::de_simbolo(p[0])?,
                    celula: decodificar_celula(&p[1..].iter().collect::<String>())?,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Caminho)
    }

    pub fn destino(&self) -> Option<IdCelula> {
        self.0.last().map(|p| p.celula)
    }
}

impl fmt::Display for Caminho {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.0 {
            write!(f, "{}{}", p.direcao.simbolo(), codificar_celula(p.celula))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn celulas_ida_e_volta() {
        for n in [0u16, 1, 63, 64, 300, 478, 4095] {
            assert_eq!(decodificar_celula(&codificar_celula(IdCelula(n))).unwrap(), IdCelula(n));
        }
        assert_eq!(codificar_celula(IdCelula(300)), "eS");
    }

    #[test]
    fn caminho_ida_e_volta() {
        let c = Caminho::ler("aeMbeNdfa").unwrap();
        assert_eq!(c.0.len(), 3);
        assert_eq!(c.0[1].direcao.numero(), 1);
        assert_eq!(c.destino(), Some(IdCelula(5 * 64)));
        assert_eq!(c.to_string(), "aeMbeNdfa");
        assert!(Caminho::ler("aeMb").is_err());
        assert!(Caminho::ler("ieMb").is_err());
    }
}
